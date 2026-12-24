//! Field checks for request bodies. All problems of one body are reported together.
use serde::{Deserialize, Deserializer};
use std::ops::RangeInclusive;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Violation {
    pub loc: Vec<String>,
    pub msg: String,
    pub kind: &'static str,
}

#[derive(Debug, Default)]
pub struct Violations(pub Vec<Violation>);

pub trait Validate {
    /// Adds one entry for each field that breaks a rule.
    fn validate(&self, _violations: &mut Violations) {}
}

impl Violations {
    pub fn add(&mut self, field: &str, kind: &'static str, msg: impl Into<String>) {
        self.0.push(Violation { loc: vec!["body".into(), field.into()], msg: msg.into(), kind });
    }

    pub fn length(&mut self, field: &str, value: &str, range: RangeInclusive<usize>) {
        let length = value.chars().count();
        if length < *range.start() {
            self.add(field, "string_too_short", format!("String should have at least {} characters", range.start()));
        } else if length > *range.end() {
            self.add(field, "string_too_long", format!("String should have at most {} characters", range.end()));
        }
    }

    pub fn number<T: PartialOrd + std::fmt::Display>(&mut self, field: &str, value: &T, range: RangeInclusive<T>) {
        if value < range.start() {
            self.add(field, "greater_than_equal", format!("Input should be at least {}", range.start()));
        } else if value > range.end() {
            self.add(field, "less_than_equal", format!("Input should be at most {}", range.end()));
        }
    }

    pub fn one_of(&mut self, field: &str, value: &str, allowed: &[&str]) {
        if !allowed.contains(&value) {
            self.add(field, "enum", format!("Input should be one of: {}", allowed.join(", ")));
        }
    }
}

/// `length`, for a field that may be absent or null.
pub fn optional<T: ?Sized, S: std::ops::Deref<Target = T>>(value: &Option<S>, check: impl FnOnce(&T)) {
    if let Some(value) = value {
        check(value);
    }
}

/// Distinguishes `null` (clear the value) from an absent field (leave it alone).
pub fn nullable<'de, T: Deserialize<'de>, D: Deserializer<'de>>(d: D) -> Result<Option<Option<T>>, D::Error> {
    Option::deserialize(d).map(Some)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lengths_count_characters_not_bytes() {
        let mut v = Violations::default();
        v.length("title", "नेपाल", 1..=5);
        assert!(v.0.is_empty());
        v.length("title", "", 1..=5);
        v.number("points", &-1, 0..=10);
        v.one_of("mode", "x", &["a", "b"]);
        assert_eq!(v.0.iter().map(|x| x.loc[1].as_str()).collect::<Vec<_>>(), ["title", "points", "mode"]);
    }

    #[test]
    fn null_and_absent_are_different() {
        #[derive(Deserialize)]
        struct Patch {
            #[serde(default, deserialize_with = "nullable")]
            note: Option<Option<String>>,
        }
        let parse = |s: &str| serde_json::from_str::<Patch>(s).map(|p| p.note).unwrap_or_default();
        assert_eq!(parse("{}"), None);
        assert_eq!(parse(r#"{"note":null}"#), Some(None));
        assert_eq!(parse(r#"{"note":"x"}"#), Some(Some("x".into())));
    }
}
