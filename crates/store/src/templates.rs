//! Machine templates and their frozen versions.
use crate::audit::Actor;
use crate::db::{Changes, Db, Js, Sql, record, violation};
use chrono::{DateTime, Utc};
use cyberlab_domain::templates::{
    self as rules, MachineTemplateApprovalIn, MachineTemplateCreate, MachineTemplateUpdate,
    MachineTemplateValidationResult, MachineTemplateVersionCreate, Specification,
};
use cyberlab_domain::{Error, Result};
use serde_json::{Map, Value, json};
use tokio_postgres::types::Json;
use uuid::Uuid;

type Object = Map<String, Value>;

record! {
    pub struct MachineTemplateOut {
        pub id: Uuid,
        pub slug: String,
        pub title: String,
        pub description: String,
        pub category: String,
        pub difficulty: String,
        pub os_type: String,
        pub architecture: String,
        pub base_image: String,
        #[schema(value_type = Option<Vec<Object>>)]
        pub services: Js<Option<Vec<Object>>>,
        #[schema(value_type = Option<Vec<Object>>)]
        pub challenge_modules: Js<Option<Vec<Object>>>,
        #[schema(value_type = Option<Object>)]
        pub resource_spec: Js<Option<Object>>,
        #[schema(value_type = Option<Object>)]
        pub network_policy: Js<Option<Object>>,
        pub exposure_policy: String,
        #[schema(value_type = Option<Vec<Object>>)]
        pub flag_definitions: Js<Option<Vec<Object>>>,
        #[schema(value_type = Option<Vec<Object>>)]
        pub hint_config: Js<Option<Vec<Object>>>,
        pub max_lease_minutes: i32,
        pub estimated_minutes: Option<i32>,
        #[schema(value_type = Option<Vec<String>>)]
        pub tags: Js<Option<Vec<String>>>,
        #[schema(value_type = Option<Vec<String>>)]
        pub prerequisites: Js<Option<Vec<String>>>,
        pub status: String,
        pub author_id: Option<Uuid>,
        pub created_at: DateTime<Utc>,
        pub updated_at: DateTime<Utc>,
        pub version_count: i64,
        pub latest_version: Option<i32>,
    }
    pub struct MachineTemplateVersionOut {
        pub id: Uuid,
        pub template_id: Uuid,
        pub version: i32,
        #[schema(value_type = Object)]
        pub config_snapshot: Js<Object>,
        pub image_ref: Option<String>,
        pub image_hash: Option<String>,
        pub build_log: Option<String>,
        pub status: String,
        #[schema(value_type = Option<Object>)]
        pub validation_result: Js<Option<Object>>,
        pub validated_at: Option<DateTime<Utc>>,
        pub published_at: Option<DateTime<Utc>>,
        pub created_by: Option<Uuid>,
        pub created_at: DateTime<Utc>,
    }
}

impl MachineTemplateOut {
    /// What anyone may read about a published template: not how its flags and hints are defined.
    pub fn without_answers(mut self) -> Self {
        self.flag_definitions = Js(None);
        self.hint_config = Js(None);
        self
    }
}

/// The resource limits of this installation, used for warnings.
#[derive(Debug, Clone, Copy)]
pub struct Limits {
    pub cpu: f64,
    pub memory_mb: i64,
}

const SELECT: &str = "
    SELECT t.*, (SELECT count(*) FROM machine_template_versions v WHERE v.template_id = t.id) AS version_count,
           (SELECT max(version) FROM machine_template_versions v WHERE v.template_id = t.id) AS latest_version
    FROM machine_templates t";

pub async fn list(
    db: &Db,
    status: Option<&str>,
    category: Option<&str>,
    limit: i64,
    offset: i64,
) -> Result<(Vec<MachineTemplateOut>, i64)> {
    const FILTER: &str = "WHERE ($1::text IS NULL OR status = $1) AND ($2::text IS NULL OR category = $2)";
    let (status, category) = (status.filter(|s| !s.is_empty()), category.filter(|c| !c.is_empty()));
    let client = db.get().await?;
    let total =
        client.scalar(&format!("SELECT count(*) FROM machine_templates {FILTER}"), &[&status, &category]).await?;
    let items = client
        .rows(
            &format!("{SELECT} {FILTER} ORDER BY t.updated_at DESC, t.id LIMIT $3 OFFSET $4"),
            &[&status, &category, &limit, &offset],
        )
        .await?;
    Ok((items, total))
}

/// Finds a template by ID or slug.
async fn find(client: &impl Sql, key: &str, lock: bool) -> Result<MachineTemplateOut> {
    let id = Uuid::parse_str(key).ok();
    let lock = if lock { "FOR UPDATE OF t" } else { "" };
    client
        .opt(
            &format!("{SELECT} WHERE CASE WHEN $1::uuid IS NULL THEN t.slug = $2 ELSE t.id = $1 END {lock}"),
            &[&id, &key],
        )
        .await?
        .ok_or_else(|| Error::not_found("Machine template not found"))
}

pub async fn get(db: &Db, key: &str) -> Result<MachineTemplateOut> {
    find(&db.get().await?, key, false).await
}

pub async fn create(db: &Db, actor: &Actor, data: MachineTemplateCreate) -> Result<MachineTemplateOut> {
    let mut client = db.get().await?;
    let tx = client.transaction().await?;
    tx.run(
        "INSERT INTO machine_templates (id, slug, title, description, category, difficulty, os_type, architecture,
             base_image, services, challenge_modules, resource_spec, network_policy, exposure_policy, flag_definitions,
             hint_config, max_lease_minutes, estimated_minutes, tags, prerequisites, status, author_id)
         VALUES (gen_random_uuid(), $1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14, $15, $16, $17, $18,
             $19, 'draft', $20)",
        &[
            &data.slug,
            &data.title,
            &data.description,
            &data.category,
            &data.difficulty,
            &data.os_type,
            &data.architecture,
            &data.base_image,
            &data.services.map(Json),
            &data.challenge_modules.map(Json),
            &data.resource_spec.map(Json),
            &data.network_policy.map(Json),
            &data.exposure_policy,
            &data.flag_definitions.map(Json),
            &data.hint_config.map(Json),
            &data.max_lease_minutes,
            &data.estimated_minutes,
            &data.tags.map(Json),
            &data.prerequisites.map(Json),
            &actor.id,
        ],
    )
    .await
    .map_err(|e| violation(e, Error::conflict(format!("Template with slug '{}' already exists", data.slug))))?;
    actor.audit(&tx, "template.create", &data.slug, None).await?;
    let created = tx.one(&format!("{SELECT} WHERE t.slug = $1"), &[&data.slug]).await?;
    tx.commit().await?;
    Ok(created)
}

pub async fn update(db: &Db, actor: &Actor, key: &str, data: MachineTemplateUpdate) -> Result<MachineTemplateOut> {
    let mut client = db.get().await?;
    let tx = client.transaction().await?;
    let before = find(&tx, key, true).await?;
    if data.status.as_ref().is_some_and(|status| *status != before.status) {
        return Err(Error::bad_request("Use the review workflow to change the status"));
    }
    let json = |value: Option<Option<Vec<Object>>>| value.map(|v| v.map(Json));
    let object = |value: Option<Option<Object>>| value.map(|v| v.map(Json));
    let names = |value: Option<Option<Vec<String>>>| value.map(|v| v.map(Json));
    let mut changes = Changes::default();
    changes
        .set("title", data.title)
        .set("description", data.description)
        .set("category", data.category)
        .set("difficulty", data.difficulty)
        .set("os_type", data.os_type)
        .set("architecture", data.architecture)
        .set("base_image", data.base_image)
        .set("services", json(data.services))
        .set("challenge_modules", json(data.challenge_modules))
        .set("resource_spec", object(data.resource_spec))
        .set("network_policy", object(data.network_policy))
        .set("exposure_policy", data.exposure_policy)
        .set("flag_definitions", json(data.flag_definitions))
        .set("hint_config", json(data.hint_config))
        .set("max_lease_minutes", data.max_lease_minutes)
        .set("estimated_minutes", data.estimated_minutes)
        .set("tags", names(data.tags))
        .set("prerequisites", names(data.prerequisites));
    changes.apply(&tx, "machine_templates", before.id, "updated_at = now()").await?;
    actor.audit(&tx, "template.update", &before.slug, None).await?;
    let updated = find(&tx, key, false).await?;
    tx.commit().await?;
    Ok(updated)
}

pub async fn delete(db: &Db, actor: &Actor, key: &str) -> Result<()> {
    let mut client = db.get().await?;
    let tx = client.transaction().await?;
    let template = find(&tx, key, true).await?;
    tx.run("DELETE FROM machine_templates WHERE id = $1", &[&template.id])
        .await
        .map_err(|e| violation(e, Error::conflict("This template is still in use.")))?;
    actor.audit(&tx, "template.delete", &template.slug, None).await?;
    tx.commit().await?;
    Ok(())
}

fn check(template: &MachineTemplateOut, limits: Limits) -> MachineTemplateValidationResult {
    let spec = Specification {
        os_type: &template.os_type,
        architecture: &template.architecture,
        base_image: &template.base_image,
        exposure_policy: &template.exposure_policy,
        resource_spec: template.resource_spec.0.as_ref(),
    };
    rules::check(&spec, limits.cpu, limits.memory_mb)
}

pub async fn validate(db: &Db, key: &str, limits: Limits) -> Result<MachineTemplateValidationResult> {
    Ok(check(&get(db, key).await?, limits))
}

pub async fn workflow(
    db: &Db,
    actor: &Actor,
    key: &str,
    data: &MachineTemplateApprovalIn,
    limits: Limits,
) -> Result<MachineTemplateOut> {
    let mut client = db.get().await?;
    let tx = client.transaction().await?;
    let before = find(&tx, key, true).await?;
    let status = rules::workflow(&before.status, &data.action)?;
    if status == "published" {
        let result = check(&before, limits);
        if !result.is_valid {
            let errors = result.errors.join("; ");
            return Err(Error::invalid(format!("Cannot publish template with validation errors: {errors}")));
        }
    }
    tx.run("UPDATE machine_templates SET status = $2, updated_at = now() WHERE id = $1", &[&before.id, &status])
        .await?;
    let notes = data.review_notes.as_ref().map(|notes| json!({"review_notes": notes}));
    actor.audit(&tx, &format!("template.workflow.{}", data.action), &before.slug, notes).await?;
    let changed = find(&tx, key, false).await?;
    tx.commit().await?;
    Ok(changed)
}

/// Freezes the current definition, so later edits do not change labs that use this version.
pub async fn create_version(
    db: &Db,
    actor: &Actor,
    key: &str,
    data: MachineTemplateVersionCreate,
    limits: Limits,
) -> Result<MachineTemplateVersionOut> {
    let mut client = db.get().await?;
    let tx = client.transaction().await?;
    // The lock makes version numbers consecutive.
    let template = find(&tx, key, true).await?;
    let result = check(&template, limits);
    let image = data.image_ref.filter(|image| !image.is_empty()).unwrap_or_else(|| template.base_image.clone());
    let mut snapshot = Object::new();
    if let Value::Object(whole) = json!({
        "slug": template.slug, "title": template.title, "base_image": image, "os_type": template.os_type,
        "architecture": template.architecture, "services": template.services,
        "challenge_modules": template.challenge_modules, "resource_spec": template.resource_spec,
        "network_policy": template.network_policy, "exposure_policy": template.exposure_policy,
        "flag_definitions": template.flag_definitions, "hint_config": template.hint_config,
    }) {
        snapshot = whole;
    }
    snapshot.extend(data.config_overrides.unwrap_or_default());
    let status = if result.is_valid { "validated" } else { "building" };
    let created: MachineTemplateVersionOut = tx
        .one(
            "INSERT INTO machine_template_versions (id, template_id, version, config_snapshot, image_ref, status,
                 validation_result, validated_at, created_by)
             VALUES (gen_random_uuid(), $1,
                 (SELECT coalesce(max(version), 0) + 1 FROM machine_template_versions WHERE template_id = $1),
                 $2, $3, $4, $5, CASE WHEN $6 THEN now() END, $7) RETURNING *",
            &[&template.id, &Json(snapshot), &image, &status, &Json(&result), &result.is_valid, &actor.id],
        )
        .await?;
    let target = format!("{}:v{}", template.slug, created.version);
    actor.audit(&tx, "template.version.create", &target, None).await?;
    tx.commit().await?;
    Ok(created)
}

pub async fn versions(db: &Db, key: &str) -> Result<Vec<MachineTemplateVersionOut>> {
    let client = db.get().await?;
    let template = find(&client, key, false).await?;
    Ok(client
        .rows("SELECT * FROM machine_template_versions WHERE template_id = $1 ORDER BY version DESC", &[&template.id])
        .await?)
}
