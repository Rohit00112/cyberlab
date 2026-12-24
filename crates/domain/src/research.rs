//! Research inputs and pseudonyms.
use crate::validate::{Validate, Violations, optional};
use hmac::{Hmac, Mac};
use serde::Deserialize;
use serde_json::{Map, Value};
use sha2::Sha256;
use utoipa::ToSchema;

pub const DATASET_KINDS: [&str; 7] =
    ["submissions", "skill_profiles", "badges", "hints", "labs", "learning_progress", "engagements"];

#[derive(Debug, Deserialize, ToSchema)]
pub struct DatasetCreate {
    #[schema(min_length = 1, max_length = 120)]
    pub name: String,
    /// One kind, or `all`.
    pub kind: String,
    #[schema(max_length = 2000)]
    pub description: Option<String>,
    #[schema(minimum = 1, maximum = 365)]
    pub expires_in_days: Option<i64>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct ExperimentCreate {
    #[schema(min_length = 1, max_length = 120)]
    pub name: String,
    #[schema(min_length = 1, max_length = 120)]
    pub model_ref: String,
    #[schema(max_length = 2000)]
    pub description: Option<String>,
    #[schema(value_type = Option<Object>)]
    pub params: Option<Map<String, Value>>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct ExperimentUpdate {
    #[schema(max_length = 16)]
    pub status: Option<String>,
    #[schema(value_type = Option<Object>)]
    pub metrics: Option<Map<String, Value>>,
}

impl Validate for DatasetCreate {
    fn validate(&self, v: &mut Violations) {
        v.length("name", &self.name, 1..=120);
        if self.kind != "all" {
            v.one_of("kind", &self.kind, &DATASET_KINDS);
        }
        optional(&self.description, |x| v.length("description", x, 0..=2000));
        optional(&self.expires_in_days.map(Box::new), |x| v.number("expires_in_days", x, 1..=365));
    }
}
impl Validate for ExperimentCreate {
    fn validate(&self, v: &mut Violations) {
        v.length("name", &self.name, 1..=120);
        v.length("model_ref", &self.model_ref, 1..=120);
        optional(&self.description, |x| v.length("description", x, 0..=2000));
    }
}
impl Validate for ExperimentUpdate {
    fn validate(&self, v: &mut Violations) {
        optional(&self.status, |x| v.length("status", x, 0..=16));
    }
}

/// A stable identifier that cannot be traced back to the account without the application secret.
pub fn participant_id(secret: &str, subject: &str) -> String {
    // HMAC accepts keys of any length, so this branch cannot fail.
    let Ok(mut mac) = Hmac::<Sha256>::new_from_slice(secret.as_bytes()) else { return String::new() };
    mac.update(subject.as_bytes());
    let mut id = hex::encode(mac.finalize().into_bytes());
    id.truncate(16);
    id
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pseudonyms_are_stable_and_need_the_secret() {
        // Computed with Python: hmac.new(b"secret", b"subject", hashlib.sha256).hexdigest()[:16]
        assert_eq!(participant_id("secret", "subject"), "371d74831c47ce12");
        assert_ne!(participant_id("other", "subject"), participant_id("secret", "subject"));
    }
}
