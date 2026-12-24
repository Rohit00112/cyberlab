//! Flags are compared and stored only as SHA-256 digests.
use crate::text::random_hex;
use sha2::{Digest, Sha256};
use subtle::ConstantTimeEq;

const TAR_BLOCK: usize = 512;
const MAX_FLAG_BYTES: usize = 4096;
const MAX_TAR_BYTES: usize = 16 * 1024;
const MAX_TAR_DIRS: usize = 16;

pub fn hash(flag: &str) -> String {
    hex::encode(Sha256::digest(flag.trim().as_bytes()))
}

pub fn matches(candidate: &str, expected_hash: &str) -> bool {
    hash(candidate).as_bytes().ct_eq(expected_hash.as_bytes()).into()
}

/// A flag for one lab session, for example `IIC{lab-5f3a…}`.
pub fn for_lab() -> String {
    format!("IIC{{lab-{}}}", random_hex(8))
}

/// The flag file is written as root, so its path is limited to plain absolute paths.
pub fn valid_path(path: &str) -> bool {
    path.starts_with('/')
        && path.len() > 1
        && path.len() <= 255
        && !path.ends_with('/')
        && !path.split('/').any(|part| part == ".." || part == ".")
        && !path.chars().any(char::is_control)
}

fn split_ustar_path(path: &str) -> std::result::Result<(&str, &str), &'static str> {
    if path.len() <= 100 {
        return Ok((path, ""));
    }
    let bytes = path.as_bytes();
    let max_prefix = bytes.len().min(156);
    for pos in (1..max_prefix).rev() {
        if bytes[pos] == b'/' {
            let prefix = &path[..pos];
            let name = &path[pos + 1..];
            if prefix.len() <= 155 && !name.is_empty() && name.len() <= 100 {
                return Ok((name, prefix));
            }
        }
    }
    Err("flag path too long for tar header")
}

fn tar_header(
    path: &str,
    mode: &[u8; 8],
    size: usize,
    typeflag: u8,
) -> std::result::Result<[u8; TAR_BLOCK], &'static str> {
    let (name, prefix) = split_ustar_path(path)?;
    let mut header = [0u8; TAR_BLOCK];
    header[..name.len()].copy_from_slice(name.as_bytes());
    header[100..108].copy_from_slice(mode);
    header[108..116].copy_from_slice(b"0000000\0");
    header[116..124].copy_from_slice(b"0000000\0");
    header[124..136].copy_from_slice(format!("{size:011o}\0").as_bytes());
    header[136..148].copy_from_slice(b"00000000000\0");
    header[148..156].copy_from_slice(b"        ");
    header[156] = typeflag;
    header[257..263].copy_from_slice(b"ustar\0");
    header[263..265].copy_from_slice(b"00");
    header[345..345 + prefix.len()].copy_from_slice(prefix.as_bytes());
    let checksum: u32 = header.iter().map(|&b| u32::from(b)).sum();
    header[148..156].copy_from_slice(format!("{checksum:06o}\0 ").as_bytes());
    Ok(header)
}

/// Builds a POSIX ustar archive holding a single flag file (and any parent directories).
pub fn tar_archive(path: &str, flag: &str) -> std::result::Result<Vec<u8>, &'static str> {
    if !valid_path(path) {
        return Err("invalid flag path");
    }
    let rel = path.strip_prefix('/').ok_or("flag path must be absolute")?;
    let parts: Vec<&str> = rel.split('/').collect();
    if parts.iter().any(|part| part.is_empty()) {
        return Err("invalid flag path");
    }
    if parts.len() - 1 > MAX_TAR_DIRS {
        return Err("flag path has too many directories");
    }
    let content = format!("{flag}\n");
    let content = content.as_bytes();
    if content.len() > MAX_FLAG_BYTES {
        return Err("flag is too large");
    }
    let mut tar = Vec::with_capacity((parts.len() + 3) * TAR_BLOCK);
    let mut current = String::new();
    for dir in &parts[..parts.len() - 1] {
        current.push_str(dir);
        current.push('/');
        tar.extend_from_slice(&tar_header(&current, b"0000755\0", 0, b'5')?);
    }
    tar.extend_from_slice(&tar_header(rel, b"0000644\0", content.len(), b'0')?);
    tar.extend_from_slice(content);
    let rem = content.len() % TAR_BLOCK;
    if rem != 0 {
        tar.resize(tar.len() + (TAR_BLOCK - rem), 0);
    }
    tar.resize(tar.len() + TAR_BLOCK * 2, 0);
    if tar.len() > MAX_TAR_BYTES {
        return Err("flag archive exceeds size limit");
    }
    Ok(tar)
}

fn c_str(field: &[u8]) -> std::result::Result<&str, &'static str> {
    let end = field.iter().position(|&b| b == 0).unwrap_or(field.len());
    std::str::from_utf8(&field[..end]).map_err(|_| "tar header contains invalid UTF-8")
}

fn parse_octal(field: &[u8]) -> std::result::Result<usize, &'static str> {
    let text = c_str(field)?.trim_matches(|c| c == ' ' || c == '\0');
    if text.is_empty() {
        return Err("tar header has empty octal field");
    }
    usize::from_str_radix(text, 8).map_err(|_| "tar header has invalid octal field")
}

fn valid_tar_path(path: &str, is_dir: bool) -> bool {
    let path = if is_dir { path.strip_suffix('/').unwrap_or(path) } else { path };
    !path.is_empty()
        && !path.starts_with('/')
        && !path.ends_with('/')
        && !path.chars().any(char::is_control)
        && path.split('/').all(|part| !part.is_empty() && part != "." && part != "..")
}

/// Checks that `tar` is a small ustar archive containing one safe regular flag file and optional directories.
pub fn verify_flag_tar(tar: &[u8]) -> std::result::Result<(), &'static str> {
    if tar.is_empty() || tar.len() > MAX_TAR_BYTES || !tar.len().is_multiple_of(TAR_BLOCK) || tar.len() < TAR_BLOCK * 3
    {
        return Err("invalid tar archive size");
    }
    let mut offset = 0;
    let mut files = 0usize;
    let mut dirs = 0usize;
    let mut saw_eof = false;
    while offset < tar.len() {
        let block = &tar[offset..offset + TAR_BLOCK];
        if block.iter().all(|&b| b == 0) {
            if tar.len() - offset < TAR_BLOCK * 2 || !tar[offset..].iter().all(|&b| b == 0) {
                return Err("invalid tar EOF padding");
            }
            saw_eof = true;
            break;
        }
        if &block[257..263] != b"ustar\0" || &block[263..265] != b"00" {
            return Err("tar archive must use POSIX ustar format");
        }
        let stored = parse_octal(&block[148..156])?;
        let computed: usize = block
            .iter()
            .enumerate()
            .map(|(i, &b)| if (148..156).contains(&i) { usize::from(b' ') } else { usize::from(b) })
            .sum();
        if stored != computed {
            return Err("tar header checksum mismatch");
        }
        let name = c_str(&block[..100])?;
        let prefix = c_str(&block[345..500])?;
        let combined = if prefix.is_empty() { name.to_owned() } else { format!("{prefix}/{name}") };
        let mode = parse_octal(&block[100..108])?;
        let size = parse_octal(&block[124..136])?;
        offset += TAR_BLOCK;
        match block[156] {
            b'5' => {
                if mode != 0o755 || size != 0 || dirs >= MAX_TAR_DIRS || !valid_tar_path(&combined, true) {
                    return Err("invalid tar directory entry");
                }
                dirs += 1;
            }
            b'0' => {
                if mode != 0o644 || size > MAX_FLAG_BYTES || files > 0 || !valid_tar_path(&combined, false) {
                    return Err("invalid tar file entry");
                }
                let padded = size.div_ceil(TAR_BLOCK) * TAR_BLOCK;
                if tar.len() - offset < padded {
                    return Err("truncated tar file entry");
                }
                offset += padded;
                files += 1;
            }
            _ => return Err("unsupported tar entry type"),
        }
    }
    if !saw_eof || files != 1 {
        return Err("tar archive must contain exactly one flag file");
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn surrounding_space_is_ignored() {
        let expected = hash("IIC{a}");
        assert_eq!(expected.len(), 64);
        assert!(matches("  IIC{a}\n", &expected));
        assert!(!matches("IIC{b}", &expected));
        assert!(!matches("IIC{a}", ""));
    }

    #[test]
    fn lab_flags_are_unique_and_safe_to_write() {
        assert_ne!(for_lab(), for_lab());
        assert_eq!(for_lab().len(), 25);
        assert!(valid_path("/root/flag.txt"));
        for bad in ["flag", "/", "/a/../b", "/a\nb", "/dir/"] {
            assert!(!valid_path(bad), "{bad:?}");
        }
    }

    #[test]
    fn flag_tar_round_trips_and_rejects_unsafe_archives() {
        let simple = tar_archive("/flag.txt", "IIC{it's \"quoted\" $HOME}").unwrap_or_else(|e| panic!("{e}"));
        assert!(verify_flag_tar(&simple).is_ok());

        let nested = tar_archive("/opt/ctf/user/flag.txt", "IIC{nested}").unwrap_or_else(|e| panic!("{e}"));
        assert!(verify_flag_tar(&nested).is_ok());

        assert!(tar_archive("/a//b/flag.txt", "IIC{bad}").is_err());
        assert!(tar_archive("../flag.txt", "IIC{bad}").is_err());

        let mut bad_checksum = simple.clone();
        bad_checksum[0] = b'x';
        assert!(verify_flag_tar(&bad_checksum).is_err());

        let resign = |buf: &mut [u8]| {
            buf[148..156].copy_from_slice(b"        ");
            let sum: u32 = buf[..TAR_BLOCK].iter().map(|&b| u32::from(b)).sum();
            buf[148..156].copy_from_slice(format!("{sum:06o}\0 ").as_bytes());
        };

        let mut symlink = simple.clone();
        symlink[156] = b'2';
        resign(&mut symlink);
        assert!(verify_flag_tar(&symlink).is_err());

        let mut setuid = simple.clone();
        setuid[100..108].copy_from_slice(b"0004644\0");
        resign(&mut setuid);
        assert!(verify_flag_tar(&setuid).is_err());

        let mut traversal = simple.clone();
        traversal[..11].copy_from_slice(b"../evil.txt");
        resign(&mut traversal);
        assert!(verify_flag_tar(&traversal).is_err());

        let mut absolute = simple.clone();
        absolute[..10].copy_from_slice(b"/flag.txt\0");
        resign(&mut absolute);
        assert!(verify_flag_tar(&absolute).is_err());

        let zero_files = vec![0u8; TAR_BLOCK * 3];
        assert!(verify_flag_tar(&zero_files).is_err());

        let mut two_files = Vec::new();
        two_files.extend_from_slice(&simple[..TAR_BLOCK * 2]);
        two_files.extend_from_slice(&simple);
        assert!(verify_flag_tar(&two_files).is_err());
    }
}
