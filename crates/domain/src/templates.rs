//! Machine templates: inputs, checks and the review workflow.
use crate::error::{Error, Result};
use crate::validate::{Validate, Violations, nullable, optional};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use std::collections::BTreeMap;
use utoipa::ToSchema;

pub const OS_TYPES: [&str; 4] = ["linux", "windows", "freebsd", "custom"];
pub const ARCHITECTURES: [&str; 2] = ["x86_64", "arm64"];
pub const EXPOSURE_POLICIES: [&str; 3] = ["vpn_only", "internal", "restricted_public"];

type Object = Map<String, Value>;

#[derive(Debug, Deserialize, ToSchema)]
pub struct MachineTemplateCreate {
    #[schema(min_length = 2, max_length = 120)]
    pub slug: String,
    #[schema(min_length = 2, max_length = 200)]
    pub title: String,
    #[serde(default)]
    pub description: String,
    #[serde(default = "general")]
    pub category: String,
    #[serde(default = "intermediate")]
    pub difficulty: String,
    #[serde(default = "linux")]
    pub os_type: String,
    #[serde(default = "x86_64")]
    pub architecture: String,
    #[schema(min_length = 1, max_length = 512)]
    pub base_image: String,
    #[schema(value_type = Option<Vec<Object>>)]
    pub services: Option<Vec<Object>>,
    #[schema(value_type = Option<Vec<Object>>)]
    pub challenge_modules: Option<Vec<Object>>,
    /// `cpu`, `memory_mb` and `disk_gb`.
    #[schema(value_type = Option<Object>)]
    pub resource_spec: Option<Object>,
    #[schema(value_type = Option<Object>)]
    pub network_policy: Option<Object>,
    #[serde(default = "vpn_only")]
    pub exposure_policy: String,
    #[schema(value_type = Option<Vec<Object>>)]
    pub flag_definitions: Option<Vec<Object>>,
    #[schema(value_type = Option<Vec<Object>>)]
    pub hint_config: Option<Vec<Object>>,
    #[serde(default = "two_hours")]
    pub max_lease_minutes: i32,
    pub estimated_minutes: Option<i32>,
    pub tags: Option<Vec<String>>,
    pub prerequisites: Option<Vec<String>>,
}

/// Absent fields stay unchanged. Status changes only through the workflow.
#[derive(Debug, Deserialize, ToSchema)]
pub struct MachineTemplateUpdate {
    pub title: Option<String>,
    pub description: Option<String>,
    pub category: Option<String>,
    pub difficulty: Option<String>,
    pub os_type: Option<String>,
    pub architecture: Option<String>,
    pub base_image: Option<String>,
    #[serde(default, deserialize_with = "nullable")]
    #[schema(value_type = Option<Vec<Object>>)]
    pub services: Option<Option<Vec<Object>>>,
    #[serde(default, deserialize_with = "nullable")]
    #[schema(value_type = Option<Vec<Object>>)]
    pub challenge_modules: Option<Option<Vec<Object>>>,
    #[serde(default, deserialize_with = "nullable")]
    #[schema(value_type = Option<Object>)]
    pub resource_spec: Option<Option<Object>>,
    #[serde(default, deserialize_with = "nullable")]
    #[schema(value_type = Option<Object>)]
    pub network_policy: Option<Option<Object>>,
    pub exposure_policy: Option<String>,
    #[serde(default, deserialize_with = "nullable")]
    #[schema(value_type = Option<Vec<Object>>)]
    pub flag_definitions: Option<Option<Vec<Object>>>,
    #[serde(default, deserialize_with = "nullable")]
    #[schema(value_type = Option<Vec<Object>>)]
    pub hint_config: Option<Option<Vec<Object>>>,
    pub max_lease_minutes: Option<i32>,
    #[serde(default, deserialize_with = "nullable")]
    pub estimated_minutes: Option<Option<i32>>,
    #[serde(default, deserialize_with = "nullable")]
    pub tags: Option<Option<Vec<String>>>,
    #[serde(default, deserialize_with = "nullable")]
    pub prerequisites: Option<Option<Vec<String>>>,
    pub status: Option<String>,
}

#[derive(Debug, Default, Deserialize, ToSchema)]
pub struct MachineTemplateVersionCreate {
    #[schema(max_length = 512)]
    pub image_ref: Option<String>,
    #[schema(value_type = Option<Object>)]
    pub config_overrides: Option<Object>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct MachineTemplateApprovalIn {
    /// `submit_review`, `approve`, `publish`, `archive` or `draft`.
    pub action: String,
    pub review_notes: Option<String>,
}

fn general() -> String {
    "general".into()
}
fn intermediate() -> String {
    "intermediate".into()
}
fn linux() -> String {
    "linux".into()
}
fn x86_64() -> String {
    "x86_64".into()
}
fn vpn_only() -> String {
    "vpn_only".into()
}
fn two_hours() -> i32 {
    120
}

impl Validate for MachineTemplateCreate {
    fn validate(&self, v: &mut Violations) {
        v.length("slug", &self.slug, 2..=120);
        v.length("title", &self.title, 2..=200);
        v.length("base_image", &self.base_image, 1..=512);
        v.length("category", &self.category, 0..=64);
        v.length("difficulty", &self.difficulty, 0..=16);
        v.length("os_type", &self.os_type, 0..=32);
        v.length("architecture", &self.architecture, 0..=16);
        v.length("exposure_policy", &self.exposure_policy, 0..=16);
        v.number("max_lease_minutes", &self.max_lease_minutes, 1..=525_600);
    }
}
impl Validate for MachineTemplateUpdate {
    fn validate(&self, v: &mut Violations) {
        optional(&self.title, |x| v.length("title", x, 2..=200));
        optional(&self.base_image, |x| v.length("base_image", x, 1..=512));
        optional(&self.category, |x| v.length("category", x, 0..=64));
        optional(&self.difficulty, |x| v.length("difficulty", x, 0..=16));
        optional(&self.os_type, |x| v.length("os_type", x, 0..=32));
        optional(&self.architecture, |x| v.length("architecture", x, 0..=16));
        optional(&self.exposure_policy, |x| v.length("exposure_policy", x, 0..=16));
        optional(&self.max_lease_minutes.map(Box::new), |x| v.number("max_lease_minutes", x, 1..=525_600));
    }
}
impl Validate for MachineTemplateVersionCreate {
    fn validate(&self, v: &mut Violations) {
        optional(&self.image_ref, |x| v.length("image_ref", x, 0..=512));
    }
}
impl Validate for MachineTemplateApprovalIn {}

#[derive(Debug, Clone, PartialEq, Serialize, ToSchema)]
pub struct MachineTemplateValidationResult {
    pub is_valid: bool,
    pub errors: Vec<String>,
    pub warnings: Vec<String>,
    pub checks: BTreeMap<&'static str, bool>,
}

/// The parts of a template that decide whether it can run here.
pub struct Specification<'a> {
    pub os_type: &'a str,
    pub architecture: &'a str,
    pub base_image: &'a str,
    pub exposure_policy: &'a str,
    pub resource_spec: Option<&'a Object>,
}

pub fn check(spec: &Specification<'_>, cpu_limit: f64, memory_limit_mb: i64) -> MachineTemplateValidationResult {
    let number = |key: &str, default: f64| {
        spec.resource_spec.and_then(|r| r.get(key)).and_then(Value::as_f64).unwrap_or(default)
    };
    let (cpu, memory) = (number("cpu", 1.0), number("memory_mb", 512.0));
    let checks = BTreeMap::from([
        ("os_supported", OS_TYPES.contains(&spec.os_type)),
        ("arch_supported", ARCHITECTURES.contains(&spec.architecture)),
        ("base_image_specified", !spec.base_image.trim().is_empty()),
        (
            "resources_within_bounds",
            cpu <= (cpu_limit * 4.0).max(4.0) && memory <= (memory_limit_mb as f64 * 4.0).max(4096.0),
        ),
        ("exposure_policy_valid", EXPOSURE_POLICIES.contains(&spec.exposure_policy)),
    ]);
    let (mut errors, mut warnings) = (Vec::new(), Vec::new());
    if !checks["os_supported"] {
        errors.push(format!("Invalid os_type '{}'. Supported: {}", spec.os_type, OS_TYPES.join(", ")));
    }
    if !checks["arch_supported"] {
        errors.push(format!("Invalid architecture '{}'. Supported: {}", spec.architecture, ARCHITECTURES.join(", ")));
    }
    if !checks["base_image_specified"] {
        errors.push("base_image must not be empty".into());
    }
    if !checks["resources_within_bounds"] {
        warnings.push(format!("Resource spec ({cpu} CPU, {memory}MB RAM) is high; verify hypervisor headroom"));
    }
    if !checks["exposure_policy_valid"] {
        errors.push(format!("Unknown exposure policy '{}'", spec.exposure_policy));
    }
    MachineTemplateValidationResult { is_valid: errors.is_empty(), errors, warnings, checks }
}

/// The status after `action`, or the reason why it is not allowed.
pub fn workflow(current: &str, action: &str) -> Result<&'static str> {
    let (target, sources): (_, &[&str]) = match action {
        "submit_review" | "review" => ("review", &["draft"]),
        "approve" | "approved" => ("approved", &["review"]),
        "publish" | "published" => ("published", &["approved"]),
        "archive" | "archived" => ("archived", &["draft", "review", "approved", "published"]),
        "draft" => ("draft", &["review", "approved", "archived"]),
        _ => return Err(Error::bad_request("Unknown template action")),
    };
    if sources.contains(&current) {
        return Ok(target);
    }
    Err(Error::bad_request(format!(
        "Cannot transition template from '{current}' to '{target}'. Allowed from: {}",
        sources.join(", ")
    )))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_template_is_published_only_after_review() {
        assert!(workflow("draft", "publish").is_err());
        assert_eq!(workflow("draft", "submit_review").ok(), Some("review"));
        assert_eq!(workflow("review", "approve").ok(), Some("approved"));
        assert_eq!(workflow("approved", "publish").ok(), Some("published"));
        assert_eq!(workflow("archived", "draft").ok(), Some("draft"));
        assert!(workflow("published", "draft").is_err());
        assert!(workflow("draft", "explode").is_err());
    }

    #[test]
    fn problems_are_listed_and_large_machines_only_warn() {
        let resources = serde_json::json!({"cpu": 64, "memory_mb": 1024});
        let mut spec = Specification {
            os_type: "linux",
            architecture: "x86_64",
            base_image: "alpine:3.20",
            exposure_policy: "vpn_only",
            resource_spec: resources.as_object(),
        };
        let result = check(&spec, 1.0, 512);
        assert!(result.is_valid && result.warnings.len() == 1 && !result.checks["resources_within_bounds"]);
        (spec.os_type, spec.architecture, spec.base_image, spec.exposure_policy) = ("beos", "vax", " ", "public");
        assert_eq!(check(&spec, 1.0, 512).errors.len(), 4);
    }
}
