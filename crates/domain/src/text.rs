//! Text helpers shared by several areas.

/// Lower-case letters and digits joined by single hyphens; `fallback` when nothing is left.
pub fn slugify(value: &str, fallback: &str) -> String {
    let mut slug = String::with_capacity(value.len());
    for c in value.to_lowercase().chars() {
        if c.is_ascii_alphanumeric() {
            slug.push(c);
        } else if !slug.is_empty() && !slug.ends_with('-') {
            slug.push('-');
        }
    }
    let slug = slug.trim_end_matches('-');
    if slug.is_empty() { fallback.to_owned() } else { slug.to_owned() }
}

/// The form used for slugs that an administrator types.
pub fn typed_slug(value: &str) -> String {
    value.trim().to_lowercase().replace(' ', "-")
}

/// `base`, shortened so that `-` and a six-character suffix still fit in `max`.
pub fn with_suffix(base: &str, max: usize) -> String {
    let short: String = base.chars().take(max - 7).collect();
    format!("{}-{}", short.trim_end_matches('-'), random_hex(3))
}

pub fn random_hex(bytes: usize) -> String {
    let mut buffer = vec![0u8; bytes];
    rand::RngCore::fill_bytes(&mut rand::rng(), &mut buffer);
    hex::encode(buffer)
}

/// Quotes one word for `/bin/sh`.
pub fn shell_quote(value: &str) -> String {
    let safe = |c: char| c.is_ascii_alphanumeric() || "@%+=:,./-_".contains(c);
    if !value.is_empty() && value.chars().all(safe) {
        value.to_owned()
    } else {
        format!("'{}'", value.replace('\'', "'\"'\"'"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slugs() {
        assert_eq!(slugify("  SQL Injection: Part 2! ", "x"), "sql-injection-part-2");
        assert_eq!(slugify("???", "challenge"), "challenge");
        let long = with_suffix(&"a".repeat(200), 120);
        assert_eq!(long.len(), 120);
    }

    #[test]
    fn shell_words_cannot_break_out() {
        assert_eq!(shell_quote("/flag.txt"), "/flag.txt");
        assert_eq!(shell_quote("a'; rm -rf /"), "'a'\"'\"'; rm -rf /'");
    }
}
