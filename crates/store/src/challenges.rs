//! The challenge catalogue.
use crate::audit::Actor;
use crate::db::{Changes, Db, FromRow, Js, Sql, violation};
use chrono::{DateTime, Utc};
use cyberlab_domain::challenges::{ChallengeCreate, ChallengeUpdate};
use cyberlab_domain::{Error, Permission, Result, flags, skills as skill_rules, text};
use deadpool_postgres::GenericClient;
use serde::Serialize;
use serde_json::{Map, Value};
use std::collections::{BTreeSet, HashMap};
use tokio_postgres::Row;
use tokio_postgres::types::Json;
use utoipa::ToSchema;
use uuid::Uuid;

#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct AuthorOut {
    pub id: Uuid,
    pub display_name: Option<String>,
}

#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct ChallengeOut {
    pub id: Uuid,
    pub slug: String,
    pub title: String,
    pub description: String,
    pub instructions: Option<String>,
    pub category: String,
    pub difficulty: String,
    pub points: i32,
    pub estimated_minutes: Option<i32>,
    pub skills: Vec<String>,
    pub prerequisites: Vec<String>,
    /// Editors see every hint. Everyone else sees the hints they revealed.
    pub hints: Vec<String>,
    pub hints_count: usize,
    pub hints_revealed: usize,
    pub hint_penalty: i32,
    pub flag_format: Option<String>,
    pub environment_type: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub template_version_id: Option<Uuid>,
    #[schema(value_type = Option<Object>)]
    pub lab_config: Option<Map<String, Value>>,
    pub author: Option<AuthorOut>,
    pub allow_reset: bool,
    pub status: String,
    pub version: i32,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

impl FromRow for ChallengeOut {
    fn from_row(row: &Row) -> std::result::Result<Self, tokio_postgres::Error> {
        let list = |column: &str| row.try_get::<_, Js<Vec<String>>>(column).map(|list| list.0);
        let hints = list("hints")?;
        let revealed: i64 = row.try_get("revealed")?;
        let author_id: Option<Uuid> = row.try_get("author_id")?;
        Ok(Self {
            id: row.try_get("id")?,
            slug: row.try_get("slug")?,
            title: row.try_get("title")?,
            description: row.try_get("description")?,
            instructions: row.try_get("instructions")?,
            category: row.try_get("category")?,
            difficulty: row.try_get("difficulty")?,
            points: row.try_get("points")?,
            estimated_minutes: row.try_get("estimated_minutes")?,
            skills: list("skills")?,
            prerequisites: list("prerequisites")?,
            hints_count: hints.len(),
            hints_revealed: revealed as usize,
            hints,
            hint_penalty: row.try_get("hint_penalty")?,
            flag_format: row.try_get("flag_format")?,
            environment_type: row.try_get("environment_type")?,
            template_version_id: row.try_get("template_version_id")?,
            lab_config: row.try_get::<_, Js<Option<Map<String, Value>>>>("lab_config")?.0,
            author: match author_id {
                Some(id) => Some(AuthorOut { id, display_name: row.try_get("author_name")? }),
                None => None,
            },
            allow_reset: row.try_get("allow_reset")?,
            status: row.try_get("status")?,
            version: row.try_get("version")?,
            created_at: row.try_get("created_at")?,
            updated_at: row.try_get("updated_at")?,
        })
    }
}

impl ChallengeOut {
    /// Removes what this person may not see.
    fn visible_to(mut self, editor: bool) -> Self {
        if editor {
            self.hints_revealed = 0;
        } else {
            self.hints.truncate(self.hints_revealed);
        }
        self
    }
}

/// `$1` is the reader, whose revealed hints are counted.
const SELECT: &str = "
    SELECT c.id, c.slug, c.title, c.description, c.instructions, c.category, c.difficulty, c.points,
           c.estimated_minutes, c.skills, c.prerequisites, c.hints, c.hint_penalty, c.flag_format,
           c.environment_type, c.template_version_id, c.lab_config, c.author_id, u.display_name AS author_name,
           c.allow_reset, c.status, c.version, c.created_at, c.updated_at,
           (SELECT count(*) FROM hint_reveals h WHERE h.challenge_id = c.id AND h.user_id = $1) AS revealed
    FROM challenges c LEFT JOIN users u ON u.id = c.author_id";

pub fn is_editor(actor: &Actor) -> bool {
    actor.can(Permission::ChallengeEdit) || actor.can(Permission::ChallengeCreate)
}

#[derive(Debug, Default)]
pub struct Filter<'a> {
    pub category: Option<&'a str>,
    pub difficulty: Option<&'a str>,
    pub status: Option<&'a str>,
    pub limit: i64,
    pub offset: i64,
}

pub async fn list(db: &Db, actor: &Actor, filter: &Filter<'_>) -> Result<Vec<ChallengeOut>> {
    let editor = is_editor(actor);
    let given = |value: Option<&str>| value.filter(|v| !v.is_empty()).map(str::to_owned);
    let status = if editor { given(filter.status) } else { Some("published".to_owned()) };
    let rows: Vec<ChallengeOut> = db
        .get()
        .await?
        .rows(
            &format!(
                "{SELECT}
                 WHERE ($2::text IS NULL OR c.status = $2) AND ($3::text IS NULL OR c.category = $3)
                   AND ($4::text IS NULL OR c.difficulty = $4)
                 ORDER BY c.points DESC, c.created_at DESC, c.id LIMIT $5 OFFSET $6"
            ),
            &[&actor.id, &status, &given(filter.category), &given(filter.difficulty), &filter.limit, &filter.offset],
        )
        .await?;
    Ok(rows.into_iter().map(|challenge| challenge.visible_to(editor)).collect())
}

async fn find(client: &impl Sql, actor: &Actor, id: Uuid) -> Result<ChallengeOut> {
    let editor = is_editor(actor);
    let challenge: Option<ChallengeOut> = client.opt(&format!("{SELECT} WHERE c.id = $2"), &[&actor.id, &id]).await?;
    challenge
        .filter(|c| editor || c.status == "published")
        .map(|c| c.visible_to(editor))
        .ok_or_else(|| Error::not_found("Challenge not found"))
}

pub async fn get(db: &Db, actor: &Actor, id: Uuid) -> Result<ChallengeOut> {
    find(&db.get().await?, actor, id).await
}

/// Replaces the links between a challenge and the skill taxonomy.
pub(crate) async fn link_skills(tx: &impl Sql, challenge_id: Uuid, names: &[String]) -> Result<()> {
    tx.run("DELETE FROM challenge_skills WHERE challenge_id = $1", &[&challenge_id]).await?;
    if names.is_empty() {
        return Ok(());
    }
    let mut by_key = HashMap::new();
    for (id, slug, name) in tx.rows::<(Uuid, String, String)>("SELECT id, slug, name FROM skills", &[]).await? {
        by_key.insert(slug, id);
        by_key.insert(skill_rules::normalize(&name), id);
    }
    let linked: BTreeSet<Uuid> = names
        .iter()
        .filter_map(|name| {
            let key = skill_rules::normalize(name);
            by_key.get(&key).or_else(|| by_key.get(skill_rules::alias(&key)?)).copied()
        })
        .collect();
    tx.run(
        "INSERT INTO challenge_skills (id, challenge_id, skill_id)
         SELECT gen_random_uuid(), $1, skill FROM unnest($2::uuid[]) AS skill",
        &[&challenge_id, &linked.into_iter().collect::<Vec<_>>()],
    )
    .await?;
    Ok(())
}

async fn ensure_template_version(tx: &impl Sql, id: Option<Uuid>) -> Result<()> {
    let Some(id) = id else { return Ok(()) };
    let exists: bool =
        tx.scalar("SELECT EXISTS (SELECT 1 FROM machine_template_versions WHERE id = $1)", &[&id]).await?;
    if !exists {
        return Err(Error::not_found("Machine template version not found"));
    }
    Ok(())
}

pub async fn create(db: &Db, actor: &Actor, data: ChallengeCreate) -> Result<ChallengeOut> {
    if data.status != "draft" {
        return Err(Error::bad_request("Create challenges as drafts; use publish"));
    }
    let mut client = db.get().await?;
    let tx = client.transaction().await?;
    ensure_template_version(&tx, data.template_version_id).await?;
    let base: String = text::slugify(&data.title, "challenge").chars().take(120).collect();
    let flag_hash = data.flag.as_deref().filter(|flag| !flag.is_empty()).map(flags::hash);
    let mut slug = base.trim_end_matches('-').to_owned();
    let id: Uuid = loop {
        let inserted = tx
            .column(
                "INSERT INTO challenges (id, slug, title, description, instructions, category, difficulty, points,
                     estimated_minutes, skills, prerequisites, hints, hint_penalty, flag_hash, flag_format,
                     environment_type, template_version_id, lab_config, author_id, allow_reset, status, version)
                 VALUES (gen_random_uuid(), $1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14, $15, $16,
                     $17, $18, $19, 'draft', 1)
                 ON CONFLICT (slug) DO NOTHING RETURNING id",
                &[
                    &slug,
                    &data.title,
                    &data.description,
                    &data.instructions,
                    &data.category,
                    &data.difficulty,
                    &data.points,
                    &data.estimated_minutes,
                    &Json(&data.skills),
                    &Json(&data.prerequisites),
                    &Json(&data.hints),
                    &data.hint_penalty,
                    &flag_hash,
                    &data.flag_format,
                    &data.environment_type,
                    &data.template_version_id,
                    &data.lab_config.as_ref().map(Json),
                    &actor.id,
                    &data.allow_reset,
                ],
            )
            .await?;
        if let Some(id) = inserted.first() {
            break *id;
        }
        slug = text::with_suffix(&base, 120);
    };
    link_skills(&tx, id, &data.skills).await?;
    actor.audit(&tx, "challenge.create", &slug, None).await?;
    let created = find(&tx, actor, id).await?;
    tx.commit().await?;
    Ok(created)
}

async fn lock(tx: &impl GenericClient, id: Uuid) -> Result<(String, String, Option<String>)> {
    let row = tx
        .query_opt("SELECT slug, status, flag_hash FROM challenges WHERE id = $1 FOR UPDATE", &[&id])
        .await?
        .ok_or_else(|| Error::not_found("Challenge not found"))?;
    Ok(FromRow::from_row(&row)?)
}

pub async fn update(db: &Db, actor: &Actor, id: Uuid, data: ChallengeUpdate) -> Result<ChallengeOut> {
    let mut client = db.get().await?;
    let tx = client.transaction().await?;
    let (slug, status, _) = lock(&tx, id).await?;
    // Publishing has its own action, because it needs a flag. Hiding a challenge is a normal change.
    match data.status.as_deref() {
        None => {}
        Some("published") => return Err(Error::bad_request("Use the dedicated publish action")),
        Some(_) => actor.require(Permission::ChallengePublish)?,
    }
    let flag = data.flag.map(|flag| flag.filter(|flag| !flag.is_empty()));
    if status == "published" && flag == Some(None) {
        return Err(Error::bad_request("Published challenges require a flag"));
    }
    if let Some(Some(version_id)) = data.template_version_id {
        ensure_template_version(&tx, Some(version_id)).await?;
    }
    let mut changes = Changes::default();
    changes
        .set("title", data.title)
        .set("description", data.description)
        .set("instructions", data.instructions)
        .set("category", data.category)
        .set("difficulty", data.difficulty)
        .set("points", data.points)
        .set("estimated_minutes", data.estimated_minutes)
        .json("skills", data.skills.clone())
        .json("prerequisites", data.prerequisites)
        .json("hints", data.hints)
        .set("hint_penalty", data.hint_penalty)
        .set("flag_hash", flag.map(|flag| flag.as_deref().map(flags::hash)))
        .set("flag_format", data.flag_format)
        .set("environment_type", data.environment_type)
        .set("template_version_id", data.template_version_id)
        .set("lab_config", data.lab_config.map(|config| config.map(Json)))
        .set("allow_reset", data.allow_reset)
        .set("status", data.status);
    // The version counts real changes only.
    if changes.is_empty() {
        return find(&tx, actor, id).await;
    }
    changes.apply(&tx, "challenges", id, "version = version + 1, updated_at = now()").await?;
    if let Some(skills) = &data.skills {
        link_skills(&tx, id, skills).await?;
    }
    actor.audit(&tx, "challenge.update", &slug, None).await?;
    let updated = find(&tx, actor, id).await?;
    tx.commit().await?;
    Ok(updated)
}

pub async fn publish(db: &Db, actor: &Actor, id: Uuid) -> Result<ChallengeOut> {
    let mut client = db.get().await?;
    let tx = client.transaction().await?;
    let (slug, _, flag_hash) = lock(&tx, id).await?;
    if flag_hash.is_none() {
        return Err(Error::bad_request("A flag is required before publishing"));
    }
    tx.run(
        "UPDATE challenges SET status = 'published', version = version + 1, updated_at = now() WHERE id = $1",
        &[&id],
    )
    .await?;
    actor.audit(&tx, "challenge.publish", &slug, None).await?;
    let published = find(&tx, actor, id).await?;
    tx.commit().await?;
    Ok(published)
}

pub async fn delete(db: &Db, actor: &Actor, id: Uuid) -> Result<()> {
    let mut client = db.get().await?;
    let tx = client.transaction().await?;
    let (slug, ..) = lock(&tx, id).await?;
    tx.run("DELETE FROM challenges WHERE id = $1", &[&id])
        .await
        .map_err(|e| violation(e, Error::conflict("This challenge is still in use.")))?;
    actor.audit(&tx, "challenge.delete", &slug, None).await?;
    tx.commit().await?;
    Ok(())
}
