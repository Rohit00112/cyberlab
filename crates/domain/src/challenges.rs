//! Challenge inputs and their allowed values.
use crate::validate::{Validate, Violations, nullable, optional};
use serde::Deserialize;
use serde_json::{Map, Value};
use utoipa::ToSchema;
use uuid::Uuid;

pub const CATEGORIES: [&str; 10] = [
    "Linux",
    "Networking",
    "Web Security",
    "Cryptography",
    "Digital Forensics",
    "OSINT",
    "System Security",
    "Blue Team",
    "Secure Coding",
    "Cloud Security",
];
pub const DIFFICULTIES: [&str; 3] = ["beginner", "intermediate", "advanced"];
pub const STATUSES: [&str; 3] = ["draft", "published", "archived"];

/// Whether challenges with this `environment_type` launch a disposable lab machine.
pub fn has_lab(environment_type: &str) -> bool {
    !matches!(environment_type.trim(), "" | "none" | "static")
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct ChallengeCreate {
    #[schema(min_length = 1, max_length = 200)]
    pub title: String,
    #[schema(min_length = 1)]
    pub description: String,
    pub instructions: Option<String>,
    pub category: String,
    pub difficulty: String,
    #[serde(default)]
    #[schema(minimum = 0)]
    pub points: i32,
    #[schema(minimum = 1)]
    pub estimated_minutes: Option<i32>,
    #[serde(default)]
    pub skills: Vec<String>,
    #[serde(default)]
    pub prerequisites: Vec<String>,
    #[serde(default)]
    pub hints: Vec<String>,
    #[serde(default)]
    #[schema(minimum = 0)]
    pub hint_penalty: i32,
    /// Only its SHA-256 digest is stored.
    pub flag: Option<String>,
    #[schema(max_length = 120)]
    pub flag_format: Option<String>,
    #[serde(default = "no_environment")]
    #[schema(max_length = 32)]
    pub environment_type: String,
    #[serde(default)]
    pub template_version_id: Option<Uuid>,
    #[schema(value_type = Option<Object>)]
    pub lab_config: Option<Map<String, Value>>,
    #[serde(default)]
    pub allow_reset: bool,
    #[serde(default = "draft")]
    pub status: String,
}

/// Absent fields stay unchanged. Status changes only through the publish action.
#[derive(Debug, Default, Deserialize, ToSchema)]
pub struct ChallengeUpdate {
    #[schema(min_length = 1, max_length = 200)]
    pub title: Option<String>,
    #[schema(min_length = 1)]
    pub description: Option<String>,
    #[serde(default, deserialize_with = "nullable")]
    pub instructions: Option<Option<String>>,
    pub category: Option<String>,
    pub difficulty: Option<String>,
    #[schema(minimum = 0)]
    pub points: Option<i32>,
    #[serde(default, deserialize_with = "nullable")]
    pub estimated_minutes: Option<Option<i32>>,
    pub skills: Option<Vec<String>>,
    pub prerequisites: Option<Vec<String>>,
    pub hints: Option<Vec<String>>,
    #[schema(minimum = 0)]
    pub hint_penalty: Option<i32>,
    #[serde(default, deserialize_with = "nullable")]
    pub flag: Option<Option<String>>,
    #[serde(default, deserialize_with = "nullable")]
    pub flag_format: Option<Option<String>>,
    #[schema(max_length = 32)]
    pub environment_type: Option<String>,
    #[serde(default, deserialize_with = "nullable")]
    pub template_version_id: Option<Option<Uuid>>,
    #[serde(default, deserialize_with = "nullable")]
    #[schema(value_type = Option<Object>)]
    pub lab_config: Option<Option<Map<String, Value>>>,
    pub allow_reset: Option<bool>,
    pub status: Option<String>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct FlagSubmit {
    #[schema(min_length = 1, max_length = 500)]
    pub flag: String,
    /// Checks the flag against this running lab instead of the challenge.
    pub lab_id: Option<Uuid>,
}

#[derive(Debug, Default, Deserialize, ToSchema)]
pub struct ChallengeResetIn {
    /// Resets only this learner when set, or every learner on the challenge when omitted.
    pub user_id: Option<Uuid>,
}

impl Validate for ChallengeResetIn {}

fn no_environment() -> String {
    "none".into()
}
fn draft() -> String {
    "draft".into()
}

fn topics(v: &mut Violations, field: &str, values: &[String]) {
    if values.len() > 500 || values.iter().any(|value| value.len() > 2000) {
        v.add(field, "too_long", "Too many or too long entries");
    }
}

fn lab_config(v: &mut Violations, config: &Map<String, Value>) {
    if config.get("flag_path").is_some_and(|p| !p.is_null() && !p.as_str().is_some_and(crate::flags::valid_path)) {
        v.add("lab_config", "value_error", "flag_path must be a plain absolute path");
    }
    if config.get("image").is_some_and(|i| !i.is_null() && !i.as_str().is_some_and(|i| !i.trim().is_empty())) {
        v.add("lab_config", "value_error", "image must be text");
    }
    for key in ["expiry_minutes", "max_instances"] {
        if config.get(key).is_some_and(|n| !n.is_null() && !n.as_i64().is_some_and(|n| n >= 1)) {
            v.add("lab_config", "value_error", format!("{key} must be a whole number of at least 1"));
        }
    }
}

impl Validate for ChallengeCreate {
    fn validate(&self, v: &mut Violations) {
        v.length("title", &self.title, 1..=200);
        v.length("description", &self.description, 1..=100_000);
        v.one_of("category", &self.category, &CATEGORIES);
        v.one_of("difficulty", &self.difficulty, &DIFFICULTIES);
        v.one_of("status", &self.status, &STATUSES);
        v.number("points", &self.points, 0..=1_000_000);
        optional(&self.estimated_minutes.map(Box::new), |x| v.number("estimated_minutes", x, 1..=100_000));
        v.number("hint_penalty", &self.hint_penalty, 0..=1_000_000);
        optional(&self.flag_format, |x| v.length("flag_format", x, 0..=120));
        v.length("environment_type", &self.environment_type, 1..=32);
        for (field, values) in
            [("skills", &self.skills), ("prerequisites", &self.prerequisites), ("hints", &self.hints)]
        {
            topics(v, field, values);
        }
        if let Some(config) = &self.lab_config {
            lab_config(v, config);
        }
    }
}

impl Validate for ChallengeUpdate {
    fn validate(&self, v: &mut Violations) {
        optional(&self.title, |x| v.length("title", x, 1..=200));
        optional(&self.description, |x| v.length("description", x, 1..=100_000));
        optional(&self.category, |x| v.one_of("category", x, &CATEGORIES));
        optional(&self.difficulty, |x| v.one_of("difficulty", x, &DIFFICULTIES));
        optional(&self.status, |x| v.one_of("status", x, &STATUSES));
        optional(&self.points.map(Box::new), |x| v.number("points", x, 0..=1_000_000));
        optional(&self.estimated_minutes.flatten().map(Box::new), |x| v.number("estimated_minutes", x, 1..=100_000));
        optional(&self.hint_penalty.map(Box::new), |x| v.number("hint_penalty", x, 0..=1_000_000));
        optional(&self.flag_format.clone().flatten(), |x| v.length("flag_format", x, 0..=120));
        optional(&self.environment_type, |x| v.length("environment_type", x, 1..=32));
        for (field, values) in
            [("skills", &self.skills), ("prerequisites", &self.prerequisites), ("hints", &self.hints)]
        {
            optional(values, |x| topics(v, field, x));
        }
        if let Some(Some(config)) = &self.lab_config {
            lab_config(v, config);
        }
    }
}

impl Validate for FlagSubmit {
    fn validate(&self, v: &mut Violations) {
        v.length("flag", &self.flag, 1..=500);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_lab_environments_launch_machines() {
        assert!(has_lab("docker"));
        assert!(has_lab("vm"));
        assert!(!has_lab(""));
        assert!(!has_lab("none"));
        assert!(!has_lab("static"));
    }
}
