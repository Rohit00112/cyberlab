//! Inputs for learning paths, announcements and user administration.
use crate::validate::{Validate, Violations, optional};
use serde::Deserialize;
use utoipa::ToSchema;
use uuid::Uuid;

#[derive(Debug, Deserialize, ToSchema)]
pub struct LearningPathCreate {
    #[schema(min_length = 2, max_length = 120)]
    pub slug: String,
    #[schema(min_length = 1, max_length = 200)]
    pub title: String,
    pub description: Option<String>,
    #[serde(default)]
    pub is_published: bool,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct LearningPathStepCreate {
    pub challenge_id: Uuid,
    pub step_order: i32,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct AnnouncementCreate {
    #[schema(min_length = 1, max_length = 200)]
    pub title: String,
    #[schema(min_length = 1, max_length = 5000)]
    pub body: String,
    #[serde(default = "everyone")]
    #[schema(max_length = 120)]
    pub target: String,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct AdminUserUpdate {
    pub is_active: Option<bool>,
    pub roles: Option<Vec<String>>,
}

fn everyone() -> String {
    "all".into()
}

impl Validate for LearningPathCreate {
    fn validate(&self, v: &mut Violations) {
        v.length("slug", &self.slug, 2..=120);
        v.length("title", &self.title, 1..=200);
    }
}
impl Validate for LearningPathStepCreate {}
impl Validate for AnnouncementCreate {
    fn validate(&self, v: &mut Violations) {
        v.length("title", &self.title, 1..=200);
        v.length("body", &self.body, 1..=5000);
        v.length("target", &self.target, 0..=120);
    }
}
impl Validate for AdminUserUpdate {
    fn validate(&self, v: &mut Violations) {
        optional(&self.roles, |roles| {
            if roles.len() > 50 || roles.iter().any(|role| role.is_empty() || role.len() > 64) {
                v.add("roles", "value_error", "Roles must be short, non-empty names");
            }
        });
    }
}

/// `completed` for solved steps, `unlocked` for the first unsolved one, `locked` after it.
pub fn step_states(solved: &[bool]) -> Vec<&'static str> {
    let next = solved.iter().position(|done| !done);
    solved
        .iter()
        .enumerate()
        .map(|(i, done)| match done {
            true => "completed",
            false if Some(i) == next => "unlocked",
            false => "locked",
        })
        .collect()
}

#[cfg(test)]
mod tests {
    #[test]
    fn only_the_first_open_step_is_unlocked() {
        assert_eq!(super::step_states(&[true, false, true, false]), ["completed", "unlocked", "completed", "locked"]);
        assert!(super::step_states(&[]).is_empty());
    }
}
