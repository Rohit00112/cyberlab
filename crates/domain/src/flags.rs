//! Flags are compared and stored only as SHA-256 digests.
use crate::text::{random_hex, shell_quote};
use sha2::{Digest, Sha256};
use subtle::ConstantTimeEq;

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

/// The command a container runs: write the flag, then stay alive.
pub fn container_command(path: &str, flag: &str) -> Vec<String> {
    let script = format!("printf '%s\\n' {} > {} && sleep infinity", shell_quote(flag), shell_quote(path));
    vec!["/bin/sh".into(), "-c".into(), script]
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
        assert_eq!(
            container_command("/flag file", "IIC{x}")[2],
            "printf '%s\\n' 'IIC{x}' > '/flag file' && sleep infinity"
        );
        assert!(valid_path("/root/flag.txt"));
        for bad in ["flag", "/", "/a/../b", "/a\nb", "/dir/"] {
            assert!(!valid_path(bad), "{bad:?}");
        }
    }
}
