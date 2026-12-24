//! Skill taxonomy inputs, competency scores and difficulty advice.
use crate::validate::{Validate, Violations, nullable, optional};
use serde::Deserialize;
use utoipa::ToSchema;
use uuid::Uuid;

/// Points weighted by difficulty that are worth half of the maximum score.
const HALF_LEVEL: f64 = 500.0;

pub fn weight(difficulty: &str) -> f64 {
    match difficulty {
        "intermediate" => 1.5,
        "advanced" => 2.25,
        _ => 1.0,
    }
}

/// Approaches 100, so that breadth counts and no single challenge fills a skill.
pub fn score(units: f64) -> i64 {
    crate::num::round(100.0 * (1.0 - 0.5_f64.powf(units / HALF_LEVEL))).min(100)
}

/// Competency gained by one solve, on a scale from 0 to 100.
pub fn gain(difficulty_score: f64) -> f64 {
    difficulty_score.max(0.5) * 10.0
}

pub fn verdict(students: i64, success_rate: f64, hint_usage: f64) -> &'static str {
    match () {
        () if students == 0 => "insufficient_data",
        () if success_rate > 0.8 => "too_easy",
        () if success_rate < 0.3 => "too_difficult",
        () if hint_usage > 0.6 && success_rate < 0.5 => "challenging",
        () => "appropriate",
    }
}

/// The key under which a free-text skill name is compared with the taxonomy.
pub fn normalize(name: &str) -> String {
    name.to_lowercase().replace('/', " ").split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Taxonomy slug for topic names that authors commonly write.
pub fn alias(normalized: &str) -> Option<&'static str> {
    Some(match normalized {
        "packet basics" | "tcp ip" | "email headers" | "spf dkim awareness" => "networking",
        "linux cli"
        | "filesystem"
        | "basic command usage"
        | "bash scripting"
        | "linux permissions"
        | "suid"
        | "enumeration" => "linux",
        "web enumeration" | "sql" | "auth bypass" => "web-security",
        "xor" | "pattern recognition" => "cryptography",
        "exif" | "metadata analysis" | "forensics tooling" => "digital-forensics",
        "phishing analysis" => "security-operations",
        "c" | "buffer handling" | "code review" => "secure-coding",
        _ => return None,
    })
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct SkillCreate {
    #[schema(min_length = 2, max_length = 80)]
    pub slug: String,
    #[schema(min_length = 1, max_length = 120)]
    pub name: String,
    pub description: Option<String>,
    pub parent_id: Option<Uuid>,
    #[schema(max_length = 32)]
    pub icon: Option<String>,
    #[serde(default = "yes")]
    pub is_active: bool,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct SkillUpdate {
    #[schema(min_length = 2, max_length = 80)]
    pub slug: Option<String>,
    #[schema(min_length = 1, max_length = 120)]
    pub name: Option<String>,
    #[serde(default, deserialize_with = "nullable")]
    pub description: Option<Option<String>>,
    #[serde(default, deserialize_with = "nullable")]
    pub parent_id: Option<Option<Uuid>>,
    #[serde(default, deserialize_with = "nullable")]
    pub icon: Option<Option<String>>,
    pub is_active: Option<bool>,
}

pub(crate) fn yes() -> bool {
    true
}

impl Validate for SkillCreate {
    fn validate(&self, v: &mut Violations) {
        v.length("slug", &self.slug, 2..=80);
        v.length("name", &self.name, 1..=120);
        optional(&self.icon, |x| v.length("icon", x, 0..=32));
    }
}

impl Validate for SkillUpdate {
    fn validate(&self, v: &mut Violations) {
        optional(&self.slug, |x| v.length("slug", x, 2..=80));
        optional(&self.name, |x| v.length("name", x, 1..=120));
        optional(&self.icon.clone().flatten(), |x| v.length("icon", x, 0..=32));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scores_grow_but_stay_below_the_cap() {
        assert_eq!(score(0.0), 0);
        assert_eq!(score(500.0), 50);
        assert_eq!(score(1000.0), 75);
        assert_eq!(score(1e9), 100);
        assert_eq!((gain(0.2), gain(0.9)), (5.0, 9.0));
    }

    #[test]
    fn names_reach_the_taxonomy() {
        assert_eq!(normalize("  TCP/IP "), "tcp ip");
        assert_eq!(alias(&normalize("SPF/DKIM awareness")), Some("networking"));
        assert_eq!(alias("unknown"), None);
    }

    #[test]
    fn verdicts() {
        assert_eq!(verdict(0, 0.0, 0.0), "insufficient_data");
        assert_eq!(verdict(5, 0.9, 0.0), "too_easy");
        assert_eq!(verdict(5, 0.2, 0.9), "too_difficult");
        assert_eq!(verdict(5, 0.4, 0.7), "challenging");
        assert_eq!(verdict(5, 0.6, 0.7), "appropriate");
    }
}
