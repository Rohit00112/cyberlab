//! Badge inputs and the rules that award them.
use crate::validate::{Validate, Violations, nullable, optional};
use serde::Deserialize;
use serde_json::{Map, Value};
use std::collections::HashMap;
use utoipa::ToSchema;
use uuid::Uuid;

#[derive(Debug, Deserialize, ToSchema)]
pub struct BadgeCreate {
    #[schema(min_length = 2, max_length = 64)]
    pub code: String,
    #[schema(min_length = 1, max_length = 120)]
    pub name: String,
    pub description: Option<String>,
    #[serde(default)]
    #[schema(value_type = Object)]
    pub criteria: Map<String, Value>,
    #[schema(max_length = 32)]
    pub icon: Option<String>,
    pub skill_id: Option<Uuid>,
    #[serde(default = "crate::skills::yes")]
    pub is_active: bool,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct BadgeUpdate {
    #[schema(min_length = 1, max_length = 120)]
    pub name: Option<String>,
    #[serde(default, deserialize_with = "nullable")]
    pub description: Option<Option<String>>,
    #[schema(value_type = Option<Object>)]
    pub criteria: Option<Map<String, Value>>,
    #[serde(default, deserialize_with = "nullable")]
    pub icon: Option<Option<String>>,
    #[serde(default, deserialize_with = "nullable")]
    pub skill_id: Option<Option<Uuid>>,
    pub is_active: Option<bool>,
}

impl Validate for BadgeCreate {
    fn validate(&self, v: &mut Violations) {
        v.length("code", &self.code, 2..=64);
        v.length("name", &self.name, 1..=120);
        optional(&self.icon, |x| v.length("icon", x, 0..=32));
    }
}

impl Validate for BadgeUpdate {
    fn validate(&self, v: &mut Violations) {
        optional(&self.name, |x| v.length("name", x, 1..=120));
        optional(&self.icon.clone().flatten(), |x| v.length("icon", x, 0..=32));
    }
}

/// What one student has achieved so far.
#[derive(Debug, Default)]
pub struct Progress {
    pub solved: i64,
    pub solved_by_category: HashMap<String, i64>,
    pub labs: i64,
    pub skill_scores: Vec<i64>,
    /// Slugs of competitions that started with this student registered.
    pub competitions: Vec<String>,
    /// Best rank reached in each finished competition: slug and rank from 1.
    pub finishes: Vec<(String, usize)>,
}

/// The evidence that earns the badge, or `None`.
pub fn evidence(code: &str, criteria: &Map<String, Value>, progress: &Progress) -> Option<Vec<String>> {
    let rule = criteria.get("code").and_then(Value::as_str).unwrap_or(code);
    let value = criteria.get("value").and_then(Value::as_i64).unwrap_or(0).max(1);
    let found = match rule {
        "first_solve" if progress.solved >= 1 => vec!["first solve".into()],
        "solver_n" if progress.solved >= value => vec![format!("{} challenges solved", progress.solved)],
        "category_champion" => {
            let category = criteria.get("category")?.as_str()?;
            let count = progress.solved_by_category.get(category).copied().unwrap_or(0);
            if count < value {
                return None;
            }
            vec![format!("{count} {category} challenges solved")]
        }
        "skill_score" => {
            let mut scores: Vec<_> = progress.skill_scores.iter().filter(|s| **s >= value).collect();
            scores.sort_unstable_by(|a, b| b.cmp(a));
            scores.iter().take(2).map(|score| format!("skill score {score}")).collect()
        }
        "lab_session" if progress.labs >= 1 => vec!["docker lab launched".into()],
        "ctf_participant" => progress.competitions.iter().map(|slug| format!("participated in {slug}")).collect(),
        "ctf_winner" => progress
            .finishes
            .iter()
            .filter(|(_, rank)| *rank as i64 <= value)
            .map(|(slug, _)| format!("top-{value} in {slug}"))
            .collect(),
        _ => vec![],
    };
    (!found.is_empty()).then_some(found)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn check(criteria: Value, progress: &Progress) -> Option<Vec<String>> {
        evidence("badge", criteria.as_object().unwrap_or(&Map::new()), progress)
    }

    #[test]
    fn each_rule_needs_its_evidence() {
        let empty = Progress::default();
        let busy = Progress {
            solved: 5,
            solved_by_category: HashMap::from([("Linux".into(), 3)]),
            labs: 1,
            skill_scores: vec![40, 90, 70, 80],
            competitions: vec!["spring".into()],
            finishes: vec![("spring".into(), 2), ("autumn".into(), 4)],
        };
        for (criteria, expected) in [
            (json!({"code": "first_solve"}), vec!["first solve"]),
            (json!({"code": "solver_n", "value": 5}), vec!["5 challenges solved"]),
            (json!({"code": "category_champion", "value": 3, "category": "Linux"}), vec!["3 Linux challenges solved"]),
            (json!({"code": "skill_score", "value": 70}), vec!["skill score 90", "skill score 80"]),
            (json!({"code": "lab_session"}), vec!["docker lab launched"]),
            (json!({"code": "ctf_participant"}), vec!["participated in spring"]),
            (json!({"code": "ctf_winner", "value": 3}), vec!["top-3 in spring"]),
        ] {
            assert_eq!(check(criteria.clone(), &empty), None, "{criteria}");
            assert_eq!(check(criteria, &busy), Some(expected.into_iter().map(String::from).collect()));
        }
        assert_eq!(check(json!({"code": "solver_n", "value": 6}), &busy), None);
        assert_eq!(check(json!({"code": "category_champion", "value": 1}), &busy), None);
        assert_eq!(check(json!({"code": "unknown"}), &busy), None);
    }
}
