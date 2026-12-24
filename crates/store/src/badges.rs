//! Badges: catalogue, administration and awards.
use crate::audit::Actor;
use crate::competitions;
use crate::db::{Changes, Db, Js, Sql, record, violation};
use crate::notifications;
use crate::skills;
use chrono::{DateTime, Utc};
use cyberlab_domain::badges::{BadgeCreate, BadgeUpdate, Progress, evidence};
use cyberlab_domain::{Error, Result};
use serde_json::{Map, Value, json};
use tokio_postgres::types::Json;
use uuid::Uuid;

record! {
    pub struct BadgeOut {
        pub id: Uuid,
        pub code: String,
        pub name: String,
        pub description: Option<String>,
        #[schema(value_type = Object)]
        pub criteria: Js<Map<String, Value>>,
        pub icon: Option<String>,
        pub skill_id: Option<Uuid>,
        pub skill_name: Option<String>,
        pub is_active: bool,
    }
    pub struct BadgeEarned {
        pub id: Uuid,
        pub code: String,
        pub name: String,
        pub description: Option<String>,
        pub icon: Option<String>,
        pub skill_name: Option<String>,
        pub earned_at: DateTime<Utc>,
        #[schema(value_type = Option<Object>)]
        pub evidence: Option<Js<Map<String, Value>>>,
    }
    /// A badge on a public portfolio, without its evidence.
    pub struct PublicBadge {
        pub id: Uuid,
        pub code: String,
        pub name: String,
        pub description: Option<String>,
        pub icon: Option<String>,
        pub skill_name: Option<String>,
        pub earned_at: DateTime<Utc>,
    }
    pub struct EvidenceBadge {
        pub code: String,
        pub name: String,
        pub icon: Option<String>,
        pub earned_at: DateTime<Utc>,
        #[schema(value_type = Option<Object>)]
        pub evidence: Option<Js<Map<String, Value>>>,
    }
}

pub async fn list(db: &Db, include_inactive: bool) -> Result<Vec<BadgeOut>> {
    Ok(db
        .get()
        .await?
        .rows(
            "SELECT b.id, b.code, b.name, b.description, b.criteria, b.icon, b.skill_id, s.name AS skill_name, b.is_active
             FROM badges b LEFT JOIN skills s ON s.id = b.skill_id
             WHERE $1 OR b.is_active ORDER BY b.created_at, b.code",
            &[&include_inactive],
        )
        .await?)
}

async fn plain(client: &impl Sql, id: Uuid) -> Result<BadgeOut> {
    Ok(client
        .one(
            "SELECT id, code, name, description, criteria, icon, skill_id, NULL::text AS skill_name, is_active
             FROM badges WHERE id = $1",
            &[&id],
        )
        .await?)
}

fn refused(e: tokio_postgres::Error) -> Error {
    match e.code() {
        Some(&tokio_postgres::error::SqlState::FOREIGN_KEY_VIOLATION) => Error::not_found("Skill not found"),
        _ => violation(e, Error::conflict("A badge with this code exists")),
    }
}

pub async fn create(db: &Db, actor: &Actor, data: BadgeCreate) -> Result<BadgeOut> {
    let mut client = db.get().await?;
    let tx = client.transaction().await?;
    let id: Uuid = tx
        .scalar(
            "INSERT INTO badges (id, code, name, description, criteria, icon, skill_id, is_active)
             VALUES (gen_random_uuid(), $1, $2, $3, $4, $5, $6, $7) RETURNING id",
            &[
                &data.code,
                &data.name.trim(),
                &data.description,
                &Json(&data.criteria),
                &data.icon,
                &data.skill_id,
                &data.is_active,
            ],
        )
        .await
        .map_err(refused)?;
    actor.audit(&tx, "badge.create", &data.code, None).await?;
    let created = plain(&tx, id).await?;
    tx.commit().await?;
    Ok(created)
}

pub async fn update(db: &Db, actor: &Actor, id: Uuid, data: BadgeUpdate) -> Result<BadgeOut> {
    let mut client = db.get().await?;
    let tx = client.transaction().await?;
    let mut changes = Changes::default();
    changes
        .set("name", data.name)
        .set("description", data.description)
        .json("criteria", data.criteria)
        .set("icon", data.icon)
        .set("skill_id", data.skill_id)
        .set("is_active", data.is_active);
    if changes.apply(&tx, "badges", id, "updated_at = now()").await.map_err(refused)? == 0 {
        return Err(Error::not_found("Badge not found"));
    }
    let updated = plain(&tx, id).await?;
    actor.audit(&tx, "badge.update", &updated.code, None).await?;
    tx.commit().await?;
    Ok(updated)
}

pub async fn delete(db: &Db, actor: &Actor, id: Uuid) -> Result<()> {
    let mut client = db.get().await?;
    let tx = client.transaction().await?;
    let code: Vec<String> = tx.column("DELETE FROM badges WHERE id = $1 RETURNING code", &[&id]).await?;
    let code = code.first().ok_or_else(|| Error::not_found("Badge not found"))?;
    actor.audit(&tx, "badge.delete", code, None).await?;
    tx.commit().await?;
    Ok(())
}

/// Every badge a person holds. Each reader selects the columns it shows.
const EARNED: &str = "
    SELECT ub.id, b.code, b.name, b.description, b.icon, s.name AS skill_name, ub.earned_at, ub.evidence
    FROM user_badges ub JOIN badges b ON b.id = ub.badge_id LEFT JOIN skills s ON s.id = b.skill_id
    WHERE ub.user_id = $1 ORDER BY ub.earned_at, b.code";

pub async fn earned(db: &Db, user_id: Uuid) -> Result<Vec<BadgeEarned>> {
    Ok(db.get().await?.rows(EARNED, &[&user_id]).await?)
}
pub(crate) async fn public(client: &impl Sql, user_id: Uuid) -> Result<Vec<PublicBadge>> {
    Ok(client.rows(EARNED, &[&user_id]).await?)
}
pub(crate) async fn with_evidence(client: &impl Sql, user_id: Uuid) -> Result<Vec<EvidenceBadge>> {
    Ok(client.rows(EARNED, &[&user_id]).await?)
}

/// Awards every active badge that this person has newly earned.
/// The caller must hold a lock on the user row, so that two events cannot award the same badge.
pub(crate) async fn grant(tx: &impl Sql, user_id: Uuid, ip: Option<&str>) -> Result<()> {
    let open: Vec<BadgeOut> = tx
        .rows(
            "SELECT id, code, name, description, criteria, icon, skill_id, NULL::text AS skill_name, is_active
             FROM badges b WHERE is_active
               AND NOT EXISTS (SELECT 1 FROM user_badges ub WHERE ub.badge_id = b.id AND ub.user_id = $1)
             ORDER BY created_at, code",
            &[&user_id],
        )
        .await?;
    if open.is_empty() {
        return Ok(());
    }
    let needs =
        |rule: &str| open.iter().any(|b| b.criteria.0.get("code").and_then(Value::as_str).unwrap_or(&b.code) == rule);
    // Only the facts that an open badge asks for are read.
    let mut progress = Progress::default();
    let categories: Vec<(String, i64)> = tx
        .rows(
            "SELECT c.category, count(DISTINCT c.id) FROM submissions s JOIN challenges c ON c.id = s.challenge_id
             WHERE s.user_id = $1 AND s.is_correct GROUP BY c.category",
            &[&user_id],
        )
        .await?;
    progress.solved = categories.iter().map(|(_, count)| count).sum();
    progress.solved_by_category = categories.into_iter().collect();
    if needs("lab_session") {
        progress.labs = tx.scalar("SELECT count(*) FROM lab_instances WHERE user_id = $1", &[&user_id]).await?;
    }
    if needs("skill_score") {
        progress.skill_scores =
            skills::profile_scores(tx, user_id, false).await?.into_iter().map(|s| s.score).collect();
    }
    if needs("ctf_participant") {
        progress.competitions = tx
            .column(
                "SELECT c.slug FROM competitions c JOIN competition_participants p ON p.competition_id = c.id
                 WHERE p.user_id = $1 AND c.status IN ('live', 'finished', 'archived') ORDER BY c.created_at",
                &[&user_id],
            )
            .await?;
    }
    if needs("ctf_winner") {
        progress.finishes = competitions::finishes(tx, user_id).await?;
    }
    for badge in open {
        let Some(refs) = evidence(&badge.code, &badge.criteria.0, &progress) else { continue };
        tx.run(
            "INSERT INTO user_badges (id, user_id, badge_id, evidence) VALUES (gen_random_uuid(), $1, $2, $3)
             ON CONFLICT DO NOTHING",
            &[&user_id, &badge.id, &Json(json!({"refs": refs, "badge": badge.code}))],
        )
        .await?;
        crate::audit::write(tx, "badge.grant", Some(user_id), Some(&badge.code), ip, Some(json!({"granted": true})))
            .await?;
        let icon = badge.icon.as_deref().unwrap_or("🏅");
        notifications::notify(
            tx,
            Some(user_id),
            &format!("{icon} Badge Unlocked: {}!", badge.name),
            &badge.description.unwrap_or_else(|| format!("You earned the {} badge.", badge.name)),
            Some("/badges"),
            "badge",
        )
        .await?;
    }
    Ok(())
}
