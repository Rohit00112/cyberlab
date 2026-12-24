//! Flags, hints, scores and the leaderboard.
use crate::audit::Actor;
use crate::badges;
use crate::db::{Db, Sql, record};
use crate::users::{self, UserStats};
use chrono::{DateTime, Utc};
use cyberlab_domain::challenges::FlagSubmit;
use cyberlab_domain::{Error, Result, flags, num, scoring, skills as skill_rules};
use serde::Serialize;
use serde_json::json;
use std::collections::HashMap;
use utoipa::ToSchema;
use uuid::Uuid;

#[derive(Debug, Serialize, ToSchema)]
pub struct FlagSubmitResult {
    pub correct: bool,
    pub points: i32,
    pub already_solved: bool,
    pub message: &'static str,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct ChallengeSubmissionStatus {
    pub solved: bool,
    pub attempts: i64,
    pub points: i32,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct HintRevealOut {
    pub challenge_id: Uuid,
    pub hints_revealed: i64,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct ChallengeResetOut {
    pub challenge_id: Uuid,
    pub user_id: Option<Uuid>,
    pub submissions_removed: u64,
    pub hints_removed: u64,
}

record! {
    pub struct SubmissionOut {
        pub id: Uuid,
        pub challenge_id: Uuid,
        pub is_correct: bool,
        pub earned_points: i32,
        pub created_at: DateTime<Utc>,
    }
    pub struct SubmissionReviewOut {
        pub id: Uuid,
        pub user_id: Uuid,
        pub display_name: Option<String>,
        pub challenge_id: Uuid,
        pub challenge_title: Option<String>,
        pub is_correct: bool,
        pub earned_points: i32,
        pub created_at: DateTime<Utc>,
    }
    pub struct LeaderboardEntry {
        pub rank: i64,
        pub user_id: Uuid,
        pub display_name: Option<String>,
        pub points: i64,
        pub solved_count: i64,
    }
    pub struct PerChallengeStat {
        pub challenge_id: Uuid,
        pub slug: String,
        pub title: String,
        pub attempts: i64,
        pub solves: i64,
    }
}

#[derive(Debug, Serialize, ToSchema)]
pub struct AnalyticsSummary {
    pub total_users: i64,
    pub total_submissions: i64,
    pub total_solves: i64,
    pub success_rate: f64,
    pub total_points_awarded: i64,
    pub top_challenges: Vec<PerChallengeStat>,
    pub top_students: Vec<LeaderboardEntry>,
}

fn not_found() -> Error {
    Error::not_found("Challenge not found")
}

/// The digest the flag is compared with: the one of the student's own running lab, or the challenge's.
async fn expected_hash(
    client: &impl Sql,
    actor: &Actor,
    challenge_id: Uuid,
    data: &FlagSubmit,
) -> Result<(String, String)> {
    let (slug, status, flag_hash, environment_type): (String, String, Option<String>, String) = client
        .opt("SELECT slug, status, flag_hash, environment_type FROM challenges WHERE id = $1", &[&challenge_id])
        .await?
        .ok_or_else(not_found)?;
    if status != "published" {
        return Err(not_found());
    }
    let solved: bool = client
        .scalar(
            "SELECT EXISTS (SELECT 1 FROM submissions WHERE challenge_id = $1 AND user_id = $2 AND is_correct)",
            &[&challenge_id, &actor.id],
        )
        .await?;
    if solved {
        return Err(Error::conflict("Challenge already solved"));
    }
    let Some(lab_id) = data.lab_id else {
        if cyberlab_domain::challenges::has_lab(&environment_type) {
            return Err(Error::conflict("Start your lab session before submitting its flag"));
        }
        let flag_hash = flag_hash.ok_or_else(|| Error::bad_request("This challenge has no flag configured"))?;
        return Ok((slug, flag_hash));
    };
    let (owner, lab_challenge, status, lab_hash, expired): (Uuid, Uuid, String, Option<String>, bool) = client
        .opt(
            "SELECT user_id, challenge_id, status, flag_hash, coalesce(expires_at < now(), false)
             FROM lab_instances WHERE id = $1",
            &[&lab_id],
        )
        .await?
        .ok_or_else(|| Error::not_found("Lab session not found"))?;
    if owner != actor.id {
        return Err(Error::forbidden("Forbidden"));
    }
    if lab_challenge != challenge_id {
        return Err(Error::bad_request("Lab session does not belong to this challenge"));
    }
    match lab_hash {
        Some(_) if status == "running" && expired => {
            Err(Error::conflict("Lab session has expired — reset to get a fresh flag"))
        }
        Some(hash) if status == "running" => Ok((slug, hash)),
        _ => Err(Error::conflict("Lab session is not running — start it and grab its flag")),
    }
}

/// Measures the difficulty again after every ten new attempts.
async fn refresh_difficulty(tx: &impl Sql, challenge_id: Uuid) -> Result<()> {
    let (attempts, solves, measured_at): (i64, i64, i32) = tx
        .one(
            "SELECT count(s.id), count(s.id) FILTER (WHERE s.is_correct), c.difficulty_scored_at_count
             FROM challenges c LEFT JOIN submissions s ON s.challenge_id = c.id WHERE c.id = $1 GROUP BY c.id",
            &[&challenge_id],
        )
        .await?;
    if attempts - i64::from(measured_at) >= scoring::DIFFICULTY_REFRESH_EVERY {
        tx.run(
            "UPDATE challenges SET difficulty_score = $2, difficulty_scored_at_count = $3 WHERE id = $1",
            &[&challenge_id, &scoring::difficulty(attempts, solves), &(attempts as i32)],
        )
        .await?;
    }
    Ok(())
}

/// Checks a flag. A correct one is scored once per person and challenge, together with the score
/// ledger, the skill profile, badges and the audit entry.
pub async fn submit(db: &Db, actor: &Actor, challenge_id: Uuid, data: &FlagSubmit) -> Result<FlagSubmitResult> {
    let mut client = db.get().await?;
    let tx = client.transaction().await?;
    let (slug, expected) = expected_hash(&tx, actor, challenge_id, data).await?;

    if !flags::matches(&data.flag, &expected) {
        tx.run(
            "INSERT INTO submissions (id, challenge_id, user_id, is_correct, earned_points)
             VALUES (gen_random_uuid(), $1, $2, false, 0)",
            &[&challenge_id, &actor.id],
        )
        .await?;
        let submitted_hash = flags::hash(&data.flag);
        let shared: Option<(Uuid, Uuid)> = tx
            .opt(
                "SELECT id, user_id FROM lab_instances
                 WHERE challenge_id = $1 AND flag_hash = $2 AND user_id <> $3 LIMIT 1",
                &[&challenge_id, &submitted_hash, &actor.id],
            )
            .await?;
        if let Some((owner_lab_id, owner_user_id)) = shared {
            let details = json!({
                "owner_lab_id": owner_lab_id,
                "owner_user_id": owner_user_id,
                "submitted_lab_id": data.lab_id,
            });
            actor.audit(&tx, "flag.shared", &slug, Some(details)).await?;
        }
        actor.audit(&tx, "submission.attempt", &slug, Some(json!({"correct": false, "points": 0}))).await?;
        refresh_difficulty(&tx, challenge_id).await?;
        tx.commit().await?;
        return Ok(FlagSubmitResult { correct: false, points: 0, already_solved: false, message: "Incorrect flag" });
    }

    // Always lock the person before the challenge. The order keeps the score ledger and first-solve
    // rank exact when several correct flags arrive at once.
    tx.scalar::<Uuid>("SELECT id FROM users WHERE id = $1 FOR UPDATE", &[&actor.id]).await?;
    let (points, penalty, difficulty): (i32, i32, f64) = tx
        .opt("SELECT points, hint_penalty, difficulty_score FROM challenges WHERE id = $1 FOR UPDATE", &[&challenge_id])
        .await?
        .ok_or_else(not_found)?;
    // The flag may have been changed while this request waited for the lock.
    if expected_hash(&tx, actor, challenge_id, data).await?.1 != expected {
        return Err(Error::conflict("Flag has changed; retry submission"));
    }
    let solved: bool = tx
        .scalar(
            "SELECT EXISTS (SELECT 1 FROM submissions WHERE challenge_id = $1 AND user_id = $2 AND is_correct)",
            &[&challenge_id, &actor.id],
        )
        .await?;
    if solved {
        return Err(Error::conflict("Challenge already solved"));
    }
    let revealed: i64 = tx
        .scalar(
            "SELECT count(*) FROM hint_reveals WHERE user_id = $1 AND challenge_id = $2",
            &[&actor.id, &challenge_id],
        )
        .await?;
    let earned = scoring::earned(points, penalty, revealed);
    tx.run(
        "INSERT INTO submissions (id, challenge_id, user_id, is_correct, earned_points)
         VALUES (gen_random_uuid(), $1, $2, true, $3)",
        &[&challenge_id, &actor.id, &earned],
    )
    .await?;
    tx.run(
        "INSERT INTO score_events (id, user_id, challenge_id, event_type, points, current_total, is_first_blood)
         SELECT gen_random_uuid(), $1, $2, 'solve', $3,
                $3 + coalesce((SELECT sum(points) FROM score_events
                               WHERE user_id = $1 AND competition_id IS NULL), 0)::integer,
                (SELECT count(*) FROM submissions WHERE challenge_id = $2 AND is_correct) = 1",
        &[&actor.id, &challenge_id, &earned],
    )
    .await?;
    tx.run(
        "INSERT INTO user_skill_profiles (id, user_id, skill_id, competency_level, last_updated)
         SELECT gen_random_uuid(), $1, skill_id, least(100, $3::float8), now()
         FROM challenge_skills WHERE challenge_id = $2 ORDER BY skill_id
         ON CONFLICT (user_id, skill_id) DO UPDATE
             SET competency_level = least(100, user_skill_profiles.competency_level + $3), last_updated = now()",
        &[&actor.id, &challenge_id, &skill_rules::gain(difficulty)],
    )
    .await?;
    actor.audit(&tx, "submission.solve", &slug, Some(json!({"correct": true, "points": earned}))).await?;
    badges::grant(&tx, actor.id, actor.ip.as_deref()).await?;
    refresh_difficulty(&tx, challenge_id).await?;
    tx.commit().await?;
    Ok(FlagSubmitResult { correct: true, points: earned, already_solved: false, message: "Correct flag!" })
}

/// Reveals the next hint. Asking again for a revealed hint costs nothing.
pub async fn reveal_hint(db: &Db, actor: &Actor, challenge_id: Uuid, index: i32) -> Result<HintRevealOut> {
    let mut client = db.get().await?;
    let tx = client.transaction().await?;
    let (slug, status, hints): (String, String, crate::db::Js<Vec<String>>) = tx
        .opt("SELECT slug, status, hints FROM challenges WHERE id = $1 FOR SHARE", &[&challenge_id])
        .await?
        .ok_or_else(not_found)?;
    if status != "published" {
        return Err(not_found());
    }
    let position = usize::try_from(index).map_err(|_| Error::bad_request("Invalid hint index"))?;
    // One reveal at a time for each person and challenge.
    let key = format!("{}:{challenge_id}", actor.id);
    tx.run("SELECT pg_advisory_xact_lock(hashtextextended($1, 0))", &[&key]).await?;
    if position >= hints.0.len() {
        return Err(Error::bad_request(format!("Only {} hints available", hints.0.len())));
    }
    let revealed: Vec<i32> = tx
        .column(
            "SELECT hint_index FROM hint_reveals WHERE user_id = $1 AND challenge_id = $2",
            &[&actor.id, &challenge_id],
        )
        .await?;
    let mut count = revealed.len() as i64;
    if !revealed.contains(&index) {
        if i64::from(index) != count {
            return Err(Error::conflict(format!("Reveal hints in order — hint {count} next")));
        }
        tx.run(
            "INSERT INTO hint_reveals (id, user_id, challenge_id, hint_index) VALUES (gen_random_uuid(), $1, $2, $3)",
            &[&actor.id, &challenge_id, &index],
        )
        .await?;
        actor.audit(&tx, "hint.reveal", &slug, Some(json!({"hint_index": index}))).await?;
        count += 1;
    }
    tx.commit().await?;
    Ok(HintRevealOut { challenge_id, hints_revealed: count })
}

/// Clears a learner's solved challenge progress (submissions, hint reveals, and score events)
/// when the challenge has `allow_reset` enabled.
pub async fn reset_self(db: &Db, actor: &Actor, challenge_id: Uuid) -> Result<ChallengeResetOut> {
    let mut client = db.get().await?;
    let tx = client.transaction().await?;
    tx.scalar::<Uuid>("SELECT id FROM users WHERE id = $1 FOR UPDATE", &[&actor.id]).await?;
    let (slug, status, allow_reset): (String, String, bool) = tx
        .opt("SELECT slug, status, allow_reset FROM challenges WHERE id = $1 FOR UPDATE", &[&challenge_id])
        .await?
        .ok_or_else(not_found)?;
    if status != "published" {
        return Err(not_found());
    }
    if !allow_reset {
        return Err(Error::forbidden("Reset is not enabled for this challenge"));
    }
    let solved: bool = tx
        .scalar(
            "SELECT EXISTS (SELECT 1 FROM submissions WHERE challenge_id = $1 AND user_id = $2 AND is_correct)",
            &[&challenge_id, &actor.id],
        )
        .await?;
    if !solved {
        return Err(Error::conflict("Challenge has not been solved yet"));
    }
    let submissions_removed =
        tx.run("DELETE FROM submissions WHERE challenge_id = $1 AND user_id = $2", &[&challenge_id, &actor.id]).await?;
    let hints_removed = tx
        .run("DELETE FROM hint_reveals WHERE challenge_id = $1 AND user_id = $2", &[&challenge_id, &actor.id])
        .await?;
    tx.run("DELETE FROM score_events WHERE challenge_id = $1 AND user_id = $2", &[&challenge_id, &actor.id]).await?;
    actor
        .audit(
            &tx,
            "challenge.reset",
            &slug,
            Some(json!({"submissions_removed": submissions_removed, "hints_removed": hints_removed})),
        )
        .await?;
    tx.commit().await?;
    Ok(ChallengeResetOut { challenge_id, user_id: Some(actor.id), submissions_removed, hints_removed })
}

/// Clears progress for one learner (`Some(user_id)`) or every learner (`None`) on a challenge.
/// Admins and challenge editors can run this regardless of `allow_reset`.
pub async fn reset_admin(
    db: &Db,
    actor: &Actor,
    challenge_id: Uuid,
    user_id: Option<Uuid>,
) -> Result<ChallengeResetOut> {
    let mut client = db.get().await?;
    let tx = client.transaction().await?;
    let (slug, submissions_removed, hints_removed) = if let Some(uid) = user_id {
        if tx.run("SELECT 1 FROM users WHERE id = $1 FOR UPDATE", &[&uid]).await? == 0 {
            return Err(Error::not_found("User not found"));
        }
        let slug: String = tx
            .column("SELECT slug FROM challenges WHERE id = $1 FOR UPDATE", &[&challenge_id])
            .await?
            .pop()
            .ok_or_else(not_found)?;
        let subs =
            tx.run("DELETE FROM submissions WHERE challenge_id = $1 AND user_id = $2", &[&challenge_id, &uid]).await?;
        let hints =
            tx.run("DELETE FROM hint_reveals WHERE challenge_id = $1 AND user_id = $2", &[&challenge_id, &uid]).await?;
        tx.run("DELETE FROM score_events WHERE challenge_id = $1 AND user_id = $2", &[&challenge_id, &uid]).await?;
        (slug, subs, hints)
    } else {
        let slug: String = tx
            .column("SELECT slug FROM challenges WHERE id = $1 FOR UPDATE", &[&challenge_id])
            .await?
            .pop()
            .ok_or_else(not_found)?;
        let subs = tx.run("DELETE FROM submissions WHERE challenge_id = $1", &[&challenge_id]).await?;
        let hints = tx.run("DELETE FROM hint_reveals WHERE challenge_id = $1", &[&challenge_id]).await?;
        tx.run("DELETE FROM score_events WHERE challenge_id = $1", &[&challenge_id]).await?;
        (slug, subs, hints)
    };
    actor
        .audit(
            &tx,
            "challenge.reset_admin",
            &slug,
            Some(json!({
                "user_id": user_id,
                "submissions_removed": submissions_removed,
                "hints_removed": hints_removed,
            })),
        )
        .await?;
    tx.commit().await?;
    Ok(ChallengeResetOut { challenge_id, user_id, submissions_removed, hints_removed })
}

pub async fn mine(db: &Db, user_id: Uuid, limit: i64) -> Result<Vec<SubmissionOut>> {
    Ok(db
        .get()
        .await?
        .rows(
            "SELECT id, challenge_id, is_correct, earned_points, created_at FROM submissions
             WHERE user_id = $1 ORDER BY created_at DESC, id LIMIT $2",
            &[&user_id, &limit],
        )
        .await?)
}

pub async fn status(db: &Db, user_id: Uuid) -> Result<HashMap<Uuid, ChallengeSubmissionStatus>> {
    let rows: Vec<(Uuid, bool, i64, i32)> = db
        .get()
        .await?
        .rows(
            "SELECT challenge_id, bool_or(is_correct), count(*), max(earned_points) FROM submissions
             WHERE user_id = $1 GROUP BY challenge_id",
            &[&user_id],
        )
        .await?;
    Ok(rows
        .into_iter()
        .map(|(id, solved, attempts, points)| (id, ChallengeSubmissionStatus { solved, attempts, points }))
        .collect())
}

pub async fn stats(db: &Db, user_id: Uuid) -> Result<UserStats> {
    users::stats(&db.get().await?, user_id).await
}

pub async fn review(db: &Db, limit: i64, offset: i64) -> Result<Vec<SubmissionReviewOut>> {
    Ok(db
        .get()
        .await?
        .rows(
            "SELECT s.id, s.user_id, u.display_name, s.challenge_id, c.title AS challenge_title, s.is_correct,
                    s.earned_points, s.created_at
             FROM submissions s JOIN users u ON u.id = s.user_id JOIN challenges c ON c.id = s.challenge_id
             ORDER BY s.created_at DESC, s.id LIMIT $1 OFFSET $2",
            &[&limit, &offset],
        )
        .await?)
}

async fn top(client: &impl Sql, limit: i64) -> Result<Vec<LeaderboardEntry>> {
    // Scores are summed before names are joined, so the join touches only the shown rows.
    Ok(client
        .rows(
            "SELECT row_number() OVER (ORDER BY t.points DESC, t.first_at, t.user_id) AS rank, t.user_id,
                    u.display_name, t.points, t.solved_count
             FROM (SELECT user_id, sum(earned_points)::bigint AS points, count(*) AS solved_count,
                          min(created_at) AS first_at
                   FROM submissions WHERE is_correct GROUP BY user_id
                   ORDER BY points DESC, first_at, user_id LIMIT $1) t
             JOIN users u ON u.id = t.user_id ORDER BY rank",
            &[&limit],
        )
        .await?)
}

pub async fn leaderboard(db: &Db, limit: i64) -> Result<Vec<LeaderboardEntry>> {
    top(&db.get().await?, limit).await
}

pub async fn summary(db: &Db) -> Result<AnalyticsSummary> {
    let client = db.get().await?;
    let (total_users, total_submissions, total_solves, total_points_awarded): (i64, i64, i64, i64) = client
        .one(
            "SELECT (SELECT count(*) FROM users), count(*), count(*) FILTER (WHERE is_correct),
                    coalesce(sum(earned_points), 0)::bigint FROM submissions",
            &[],
        )
        .await?;
    let top_challenges = client
        .rows(
            "SELECT c.id AS challenge_id, c.slug, c.title, count(*) AS attempts,
                    count(*) FILTER (WHERE s.is_correct) AS solves
             FROM submissions s JOIN challenges c ON c.id = s.challenge_id
             GROUP BY c.id ORDER BY solves DESC, attempts DESC, c.slug LIMIT 5",
            &[],
        )
        .await?;
    Ok(AnalyticsSummary {
        total_users,
        total_submissions,
        total_solves,
        success_rate: num::ratio(total_solves, total_submissions, 4),
        total_points_awarded,
        top_challenges,
        top_students: top(&client, 5).await?,
    })
}
