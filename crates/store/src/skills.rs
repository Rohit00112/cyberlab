//! Skill taxonomy, competency scores and teaching analytics.
use crate::audit::Actor;
use crate::badges::{self, EvidenceBadge};
use crate::db::{Changes, Db, Sql, record, violation};
use crate::users;
use chrono::{DateTime, Utc};
use cyberlab_domain::skills::{self as rules, SkillCreate, SkillUpdate};
use cyberlab_domain::{Error, Result, num, text};
use serde::Serialize;
use std::collections::HashMap;
use utoipa::ToSchema;
use uuid::Uuid;

record! {
    pub struct SkillOut {
        pub id: Uuid,
        pub slug: String,
        pub name: String,
        pub description: Option<String>,
        /// `Parent / Skill`.
        pub path: String,
        pub icon: Option<String>,
        pub is_active: bool,
        pub challenge_count: i64,
    }
    pub struct SkillBrief {
        pub id: Uuid,
        pub slug: String,
        pub name: String,
        pub icon: Option<String>,
    }
}

#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct SkillEvidence {
    pub challenge_id: Uuid,
    pub challenge_title: String,
    pub difficulty: String,
    pub earned_points: i64,
    pub solved_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct SkillScore {
    pub skill: SkillBrief,
    /// From 0 to 100.
    pub score: i64,
    pub solved_count: i64,
    pub total_points: i64,
    pub evidence: Vec<SkillEvidence>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct SkillProfileOut {
    pub user_id: Uuid,
    pub display_name: Option<String>,
    pub total_points: i64,
    pub solved_count: i64,
    pub skills: Vec<SkillScore>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct SkillAggregate {
    pub skill: SkillBrief,
    pub students_with_evidence: i64,
    pub total_solves: i64,
    pub total_points: i64,
    pub avg_score: f64,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct ChallengeDifficultyOut {
    pub challenge_id: Uuid,
    pub slug: String,
    pub title: String,
    pub estimated_minutes: Option<i32>,
    pub attempts: i64,
    pub distinct_students: i64,
    pub solvers: i64,
    pub success_rate: f64,
    pub median_seconds: Option<f64>,
    pub avg_attempts_per_student: f64,
    pub hint_users: i64,
    pub hint_usage: f64,
    pub verdict: &'static str,
}

record! {
    pub struct ChallengeAttemptOut {
        pub challenge_id: Uuid,
        pub slug: String,
        pub title: String,
        pub category: String,
        pub points: i32,
        pub attempts: i64,
        pub solved: bool,
        pub earned_points: i64,
        pub hints_revealed: i64,
        pub first_attempt_at: DateTime<Utc>,
        pub solved_at: Option<DateTime<Utc>>,
    }
}

#[derive(Debug, Serialize, ToSchema)]
pub struct StudentAnalyticsOut {
    pub user_id: Uuid,
    pub display_name: Option<String>,
    pub email: Option<String>,
    pub total_points: i64,
    pub solved_count: i64,
    pub attempts: i64,
    pub hint_reveals: i64,
    pub badges: Vec<EvidenceBadge>,
    pub challenges: Vec<ChallengeAttemptOut>,
    pub skills: Vec<SkillScore>,
}

pub async fn list(db: &Db, admin: bool) -> Result<Vec<SkillOut>> {
    // A parent is named only when the reader can see it.
    let sql = "SELECT s.id, s.slug, s.name, s.description, s.icon, s.is_active,
                (SELECT count(*) FROM challenge_skills l JOIN challenges c ON c.id = l.challenge_id
                 WHERE l.skill_id = s.id AND ($1 OR c.status = 'published')) AS challenge_count,
                CASE WHEN p.id IS NULL THEN s.name ELSE p.name || ' / ' || s.name END AS path
         FROM skills s LEFT JOIN skills p ON p.id = s.parent_id AND ($1 OR p.is_active)
         WHERE $1 OR s.is_active ORDER BY s.name, s.id";
    Ok(db.get().await?.rows(sql, &[&admin]).await?)
}

async fn plain(client: &impl Sql, id: Uuid) -> Result<SkillOut> {
    Ok(client
        .one(
            "SELECT id, slug, name, description, name AS path, icon, is_active, 0::bigint AS challenge_count
             FROM skills WHERE id = $1",
            &[&id],
        )
        .await?)
}

fn taken(e: tokio_postgres::Error) -> Error {
    match e.code() {
        Some(&tokio_postgres::error::SqlState::FOREIGN_KEY_VIOLATION) => Error::not_found("Parent skill not found"),
        _ => violation(e, Error::conflict("A skill with this slug exists")),
    }
}

pub async fn create(db: &Db, actor: &Actor, data: SkillCreate) -> Result<SkillOut> {
    let mut client = db.get().await?;
    let tx = client.transaction().await?;
    let slug = text::typed_slug(&data.slug);
    let id: Uuid = tx
        .scalar(
            "INSERT INTO skills (id, slug, name, description, parent_id, icon, is_active)
             VALUES (gen_random_uuid(), $1, $2, $3, $4, $5, $6) RETURNING id",
            &[&slug, &data.name.trim(), &data.description, &data.parent_id, &data.icon, &data.is_active],
        )
        .await
        .map_err(taken)?;
    actor.audit(&tx, "skill.create", &slug, None).await?;
    let created = plain(&tx, id).await?;
    tx.commit().await?;
    Ok(created)
}

pub async fn update(db: &Db, actor: &Actor, id: Uuid, data: SkillUpdate) -> Result<SkillOut> {
    let mut client = db.get().await?;
    let tx = client.transaction().await?;
    if data.parent_id == Some(Some(id)) {
        return Err(Error::bad_request("A skill cannot be its own parent"));
    }
    let mut changes = Changes::default();
    changes
        .set("slug", data.slug.as_deref().map(text::typed_slug))
        .set("name", data.name)
        .set("description", data.description)
        .set("parent_id", data.parent_id)
        .set("icon", data.icon)
        .set("is_active", data.is_active);
    if changes.apply(&tx, "skills", id, "updated_at = now()").await.map_err(taken)? == 0 {
        return Err(Error::not_found("Skill not found"));
    }
    let updated = plain(&tx, id).await?;
    actor.audit(&tx, "skill.update", &updated.slug, None).await?;
    tx.commit().await?;
    Ok(updated)
}

/// Scores for the active skills, best first. Without `include_zero`, only skills with evidence.
pub(crate) async fn profile_scores(client: &impl Sql, user_id: Uuid, include_zero: bool) -> Result<Vec<SkillScore>> {
    let rows = client
        .query(
            &client
                .prepare_cached(
                    "SELECT l.skill_id, c.id, c.title, c.difficulty, s.earned_points::bigint, s.created_at
                     FROM submissions s JOIN challenges c ON c.id = s.challenge_id
                     JOIN challenge_skills l ON l.challenge_id = c.id
                     WHERE s.user_id = $1 AND s.is_correct ORDER BY s.created_at",
                )
                .await?,
            &[&user_id],
        )
        .await?;
    let mut evidence: HashMap<Uuid, Vec<SkillEvidence>> = HashMap::new();
    for row in &rows {
        evidence.entry(row.try_get(0)?).or_default().push(SkillEvidence {
            challenge_id: row.try_get(1)?,
            challenge_title: row.try_get(2)?,
            difficulty: row.try_get(3)?,
            earned_points: row.try_get(4)?,
            solved_at: row.try_get(5)?,
        });
    }
    let active: Vec<SkillBrief> =
        client.rows("SELECT id, slug, name, icon FROM skills WHERE is_active ORDER BY name, id", &[]).await?;
    let mut scores: Vec<_> = active
        .into_iter()
        .map(|skill| {
            let evidence = evidence.remove(&skill.id).unwrap_or_default();
            let units: f64 = evidence.iter().map(|e| e.earned_points as f64 * rules::weight(&e.difficulty)).sum();
            SkillScore {
                skill,
                score: rules::score(units),
                solved_count: evidence.len() as i64,
                total_points: evidence.iter().map(|e| e.earned_points).sum(),
                evidence,
            }
        })
        .filter(|score| include_zero || score.solved_count > 0)
        .collect();
    // The sort is stable, so equal scores stay in name order.
    scores.sort_by_key(|score| -score.score);
    Ok(scores)
}

async fn display_name(client: &impl Sql, user_id: Uuid) -> Result<(Option<String>, Option<String>)> {
    client
        .opt("SELECT display_name, email FROM users WHERE id = $1", &[&user_id])
        .await?
        .ok_or_else(|| Error::not_found("User not found"))
}

pub async fn profile(db: &Db, user_id: Uuid) -> Result<SkillProfileOut> {
    let client = db.get().await?;
    let (display_name, _) = display_name(&client, user_id).await?;
    let stats = users::stats(&client, user_id).await?;
    Ok(SkillProfileOut {
        user_id,
        display_name,
        total_points: stats.points,
        solved_count: stats.solved_count,
        skills: profile_scores(&client, user_id, true).await?,
    })
}

pub async fn analytics(db: &Db) -> Result<Vec<SkillAggregate>> {
    let client = db.get().await?;
    let rows: Vec<(Uuid, i64, i64, f64)> = client
        .rows(
            "SELECT l.skill_id, count(*), sum(s.earned_points)::bigint,
                    sum(s.earned_points * CASE c.difficulty WHEN 'intermediate' THEN 1.5
                                                            WHEN 'advanced' THEN 2.25 ELSE 1 END)::float8
             FROM submissions s JOIN challenges c ON c.id = s.challenge_id
             JOIN challenge_skills l ON l.challenge_id = c.id
             WHERE s.is_correct GROUP BY l.skill_id, s.user_id",
            &[],
        )
        .await?;
    let mut students: HashMap<Uuid, Vec<(i64, i64, f64)>> = HashMap::new();
    for (skill, solves, points, units) in rows {
        students.entry(skill).or_default().push((solves, points, units));
    }
    let skills: Vec<SkillBrief> = client.rows("SELECT id, slug, name, icon FROM skills ORDER BY name, id", &[]).await?;
    let mut aggregates: Vec<_> = skills
        .into_iter()
        .filter_map(|skill| {
            let students = students.remove(&skill.id)?;
            let total: i64 = students.iter().map(|(.., units)| rules::score(*units)).sum();
            Some(SkillAggregate {
                skill,
                students_with_evidence: students.len() as i64,
                total_solves: students.iter().map(|s| s.0).sum(),
                total_points: students.iter().map(|s| s.1).sum(),
                avg_score: num::ratio(total, students.len() as i64, 1),
            })
        })
        .collect();
    aggregates.sort_by_key(|aggregate| -aggregate.students_with_evidence);
    Ok(aggregates)
}

pub async fn difficulty(db: &Db, challenge_id: Uuid) -> Result<ChallengeDifficultyOut> {
    let client = db.get().await?;
    let (slug, title, estimated_minutes) = client
        .opt("SELECT slug, title, estimated_minutes FROM challenges WHERE id = $1", &[&challenge_id])
        .await?
        .ok_or_else(|| Error::not_found("Challenge not found"))?;
    let (attempts, students, solvers, hint_users, median): (i64, i64, i64, i64, Option<f64>) = client
        .one(
            "WITH students AS (
                 SELECT count(*) AS attempts, bool_or(is_correct) AS solved,
                        extract(epoch FROM min(created_at) FILTER (WHERE is_correct) - min(created_at))::float8 AS seconds
                 FROM submissions WHERE challenge_id = $1 GROUP BY user_id
             )
             SELECT coalesce(sum(attempts), 0)::bigint, count(*), count(*) FILTER (WHERE solved),
                    (SELECT count(DISTINCT user_id) FROM hint_reveals WHERE challenge_id = $1),
                    percentile_cont(0.5) WITHIN GROUP (ORDER BY seconds)
             FROM students",
            &[&challenge_id],
        )
        .await?;
    let success_rate = num::ratio(solvers, students, 4);
    let hint_usage = num::ratio(hint_users, students, 4);
    Ok(ChallengeDifficultyOut {
        challenge_id,
        slug,
        title,
        estimated_minutes,
        attempts,
        distinct_students: students,
        solvers,
        success_rate,
        median_seconds: median.map(|seconds| num::round_to(seconds, 1)),
        avg_attempts_per_student: num::ratio(attempts, students, 2),
        hint_users,
        hint_usage,
        verdict: rules::verdict(students, success_rate, hint_usage),
    })
}

pub async fn student(db: &Db, user_id: Uuid) -> Result<StudentAnalyticsOut> {
    let client = db.get().await?;
    let (display_name, email) = display_name(&client, user_id).await?;
    let stats = users::stats(&client, user_id).await?;
    let challenges = client
        .rows(
            "SELECT c.id AS challenge_id, c.slug, c.title, c.category, c.points, count(*) AS attempts,
                    bool_or(s.is_correct) AS solved,
                    coalesce(max(s.earned_points) FILTER (WHERE s.is_correct), 0)::bigint AS earned_points,
                    (SELECT count(*) FROM hint_reveals h WHERE h.challenge_id = c.id AND h.user_id = $1)
                        AS hints_revealed,
                    min(s.created_at) AS first_attempt_at, min(s.created_at) FILTER (WHERE s.is_correct) AS solved_at
             FROM submissions s JOIN challenges c ON c.id = s.challenge_id
             WHERE s.user_id = $1 GROUP BY c.id ORDER BY solved_at NULLS LAST, first_attempt_at",
            &[&user_id],
        )
        .await?;
    Ok(StudentAnalyticsOut {
        user_id,
        display_name,
        email,
        total_points: stats.points,
        solved_count: stats.solved_count,
        attempts: stats.attempts,
        hint_reveals: client.scalar("SELECT count(*) FROM hint_reveals WHERE user_id = $1", &[&user_id]).await?,
        badges: badges::with_evidence(&client, user_id).await?,
        challenges,
        skills: profile_scores(&client, user_id, false).await?,
    })
}
