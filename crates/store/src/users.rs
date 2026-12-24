//! Local users, profiles and the public portfolio.
use crate::audit::{self, Actor};
use crate::badges;
use crate::db::{Changes, Db, FromRow, Js, Sql, like, record};
use crate::skills;
use chrono::{DateTime, Timelike, Utc};
use cyberlab_domain::content::AdminUserUpdate;
use cyberlab_domain::{Error, Result};
use serde::Serialize;
use serde_json::json;
use sha2::{Digest, Sha256};
use std::collections::BTreeSet;
use tokio_postgres::types::Json;
use utoipa::ToSchema;
use uuid::Uuid;

/// The facts from an access token that are kept locally.
#[derive(Debug, Default, Clone)]
pub struct Identity {
    pub subject: String,
    pub email: Option<String>,
    pub name: Option<String>,
    /// Sorted.
    pub roles: Vec<String>,
}

record! {
    pub struct LocalUser {
        pub id: Uuid,
        pub email: Option<String>,
        pub display_name: Option<String>,
        #[schema(value_type = Vec<String>)]
        pub roles: Js<Vec<String>>,
        pub is_active: bool,
    }
    pub struct ProfileSolve {
        pub challenge_id: Uuid,
        pub slug: String,
        pub title: String,
        pub points: i32,
        #[schema(value_type = Vec<String>)]
        pub skills: Js<Vec<String>>,
        pub solved_at: DateTime<Utc>,
    }
    pub struct AdminUserOut {
        pub id: Uuid,
        pub email: Option<String>,
        pub display_name: Option<String>,
        #[schema(value_type = Vec<String>)]
        pub roles: Js<Vec<String>>,
        pub is_active: bool,
        pub points: i64,
        pub solved_count: i64,
        pub attempts: i64,
        pub created_at: DateTime<Utc>,
    }
    pub struct UserStats {
        pub points: i64,
        pub solved_count: i64,
        pub attempts: i64,
    }
}

#[derive(Debug, Serialize, ToSchema)]
pub struct UserProfile {
    pub id: Uuid,
    pub email: Option<String>,
    pub display_name: Option<String>,
    pub roles: Vec<String>,
    pub created_at: DateTime<Utc>,
    #[serde(flatten)]
    pub stats: UserStats,
    pub recent_solves: Vec<ProfileSolve>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct PortfolioSkill {
    pub skill_id: Uuid,
    pub name: String,
    pub score: i64,
    /// From 0 to 1: how much evidence supports the score. Five solves count as full evidence.
    pub confidence: f64,
    pub solved_count: i64,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct StudentPortfolioOut {
    pub id: Uuid,
    pub display_name: Option<String>,
    pub created_at: DateTime<Utc>,
    #[serde(flatten)]
    pub stats: UserStats,
    pub rank: Option<i64>,
    pub recent_solves: Vec<ProfileSolve>,
    pub earned_badges: Vec<badges::PublicBadge>,
    pub skills: Vec<PortfolioSkill>,
    pub verification_hash: String,
}

/// Finds or creates the local user. Writes only when the token says something new.
pub async fn sync(db: &Db, identity: &Identity) -> Result<LocalUser> {
    const COLUMNS: &str = "id, email, display_name, roles, is_active";
    let client = db.get().await?;
    let known: Option<LocalUser> =
        client.opt(&format!("SELECT {COLUMNS} FROM users WHERE keycloak_sub = $1"), &[&identity.subject]).await?;
    if let Some(user) = known {
        let differs = |new: &Option<String>, old: &Option<String>| new.is_some() && new != old;
        if !differs(&identity.email, &user.email)
            && !differs(&identity.name, &user.display_name)
            && (identity.roles.is_empty() || identity.roles == user.roles.0)
        {
            return Ok(user);
        }
    }
    let roles = (!identity.roles.is_empty()).then_some(Json(&identity.roles));
    Ok(client
        .one(
            &format!(
                "INSERT INTO users (id, keycloak_sub, email, display_name, roles)
                 VALUES (gen_random_uuid(), $1, $2, $3, coalesce($4, '[]'::json))
                 ON CONFLICT (keycloak_sub) DO UPDATE SET
                     email = coalesce($2, users.email),
                     display_name = coalesce($3, users.display_name),
                     roles = coalesce($4, users.roles),
                     updated_at = now()
                 RETURNING {COLUMNS}"
            ),
            &[&identity.subject, &identity.email, &identity.name, &roles],
        )
        .await?)
}

pub async fn stats(client: &impl Sql, user_id: Uuid) -> Result<UserStats> {
    Ok(client
        .one(
            "SELECT coalesce(sum(earned_points), 0)::bigint AS points,
                    count(*) FILTER (WHERE is_correct) AS solved_count, count(*) AS attempts
             FROM submissions WHERE user_id = $1",
            &[&user_id],
        )
        .await?)
}

async fn recent_solves(client: &impl Sql, user_id: Uuid, limit: i64) -> Result<Vec<ProfileSolve>> {
    Ok(client
        .rows(
            "SELECT s.challenge_id, c.slug, c.title, c.points, c.skills, s.created_at AS solved_at
             FROM submissions s JOIN challenges c ON c.id = s.challenge_id
             WHERE s.user_id = $1 AND s.is_correct ORDER BY s.created_at DESC LIMIT $2",
            &[&user_id, &limit],
        )
        .await?)
}

pub async fn profile(db: &Db, actor: &Actor) -> Result<UserProfile> {
    let client = db.get().await?;
    let (email, display_name, created_at) = client
        .opt("SELECT email, display_name, created_at FROM users WHERE id = $1", &[&actor.id])
        .await?
        .ok_or_else(|| Error::not_found("User not found"))?;
    Ok(UserProfile {
        id: actor.id,
        email,
        display_name,
        roles: actor.roles.clone(),
        created_at,
        stats: stats(&client, actor.id).await?,
        recent_solves: recent_solves(&client, actor.id, 10).await?,
    })
}

/// Lets a reader confirm that a shared portfolio shows the numbers the platform holds.
fn verification_hash(id: Uuid, stats: &UserStats, created_at: DateTime<Utc>) -> String {
    // The time format is part of the hash: published portfolios quote it.
    let format = if created_at.nanosecond() == 0 { "%Y-%m-%d %H:%M:%S+00:00" } else { "%Y-%m-%d %H:%M:%S%.6f+00:00" };
    let text = format!("cyberlab:portfolio:{id}:{}:{}:{}", stats.points, stats.solved_count, created_at.format(format));
    let digest = Sha256::digest(text.as_bytes());
    digest.iter().take(8).map(|byte| format!("{byte:02x}")).collect()
}

pub async fn portfolio(db: &Db, user_id: Uuid) -> Result<StudentPortfolioOut> {
    let client = db.get().await?;
    let (display_name, created_at): (Option<String>, DateTime<Utc>) = client
        .opt("SELECT display_name, created_at FROM users WHERE id = $1 AND is_active", &[&user_id])
        .await?
        .ok_or_else(|| Error::not_found("Student portfolio not found"))?;
    let stats = stats(&client, user_id).await?;
    let ahead: i64 = client
        .scalar(
            "SELECT count(*) FROM (
                 SELECT user_id FROM submissions WHERE is_correct
                 GROUP BY user_id HAVING sum(earned_points) > $1::bigint
             ) better",
            &[&stats.points],
        )
        .await?;
    let skills = skills::profile_scores(&client, user_id, false)
        .await?
        .into_iter()
        .map(|s| PortfolioSkill {
            skill_id: s.skill.id,
            name: s.skill.name,
            score: s.score,
            confidence: (s.solved_count as f64 / 5.0).min(1.0),
            solved_count: s.solved_count,
        })
        .collect();
    Ok(StudentPortfolioOut {
        id: user_id,
        display_name,
        created_at,
        rank: (stats.points > 0).then_some(ahead + 1),
        recent_solves: recent_solves(&client, user_id, 20).await?,
        earned_badges: badges::public(&client, user_id).await?,
        skills,
        verification_hash: verification_hash(user_id, &stats, created_at),
        stats,
    })
}

const DIRECTORY: &str = "
    SELECT u.id, u.email, u.display_name, u.roles, u.is_active, u.created_at,
           coalesce(sum(s.earned_points), 0)::bigint AS points,
           count(s.id) FILTER (WHERE s.is_correct) AS solved_count, count(s.id) AS attempts
    FROM users u LEFT JOIN submissions s ON s.user_id = u.id";

pub async fn list(db: &Db, role: Option<&str>, q: Option<&str>, limit: i64, offset: i64) -> Result<Vec<AdminUserOut>> {
    let pattern = q.filter(|q| !q.is_empty()).map(like);
    let role = role.filter(|role| !role.is_empty());
    let sql = format!(
        "{DIRECTORY}
         WHERE ($1::text IS NULL OR (jsonb_typeof(u.roles::jsonb) = 'array' AND jsonb_exists(u.roles::jsonb, $1)))
           AND ($2::text IS NULL OR u.display_name ILIKE $2 OR u.email ILIKE $2)
         GROUP BY u.id ORDER BY u.created_at DESC, u.id LIMIT $3 OFFSET $4"
    );
    Ok(db.get().await?.rows(&sql, &[&role, &pattern, &limit, &offset]).await?)
}

pub async fn update(db: &Db, actor: &Actor, user_id: Uuid, data: AdminUserUpdate) -> Result<AdminUserOut> {
    let mut client = db.get().await?;
    let tx = client.transaction().await?;
    let row = tx
        .query_opt("SELECT id, email, display_name, roles, is_active FROM users WHERE id = $1 FOR UPDATE", &[&user_id])
        .await?
        .ok_or_else(|| Error::not_found("User not found"))?;
    let before = LocalUser::from_row(&row)?;
    let is_active = data.is_active.filter(|value| *value != before.is_active);
    let roles = data
        .roles
        .map(|roles| roles.into_iter().collect::<BTreeSet<_>>().into_iter().collect::<Vec<_>>())
        .filter(|roles| *roles != before.roles.0);
    let mut changes = Changes::default();
    changes.set("is_active", is_active).json("roles", roles.clone());
    if !changes.is_empty() {
        changes.apply(&tx, "users", user_id, "updated_at = now()").await?;
    }
    let target = user_id.to_string();
    if let Some(active) = is_active {
        actor.audit(&tx, if active { "user.activate" } else { "user.suspend" }, &target, None).await?;
    }
    if let Some(roles) = roles {
        actor.audit(&tx, "user.roles", &target, Some(json!({ "roles": roles }))).await?;
    }
    let updated = tx.one(&format!("{DIRECTORY} WHERE u.id = $1 GROUP BY u.id"), &[&user_id]).await?;
    tx.commit().await?;
    Ok(updated)
}

pub async fn signed_out(db: &Db, actor: &Actor) -> Result<()> {
    let client = db.get().await?;
    audit::write(&client, "auth.logout", Some(actor.id), None, actor.ip.as_deref(), None).await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn verification_hash_matches_published_portfolios() {
        // Computed with the Python formula for the same values.
        let stats = UserStats { points: 300, solved_count: 3, attempts: 9 };
        let at = |text: &str| DateTime::parse_from_rfc3339(text).map(|t| t.to_utc()).unwrap_or_default();
        let id = Uuid::from_u128(1);
        assert_eq!(verification_hash(id, &stats, at("2026-12-24T10:00:00.120000Z")), "bc66afd6209c0f0e");
        assert_eq!(verification_hash(id, &stats, at("2026-12-24T10:00:00Z")), "9910be87f2f31418");
    }
}
