//! Suggested challenges.
use crate::db::{Db, Sql};
use crate::skills::SkillBrief;
use chrono::Utc;
use cyberlab_domain::Result;
use cyberlab_domain::recommend::{Candidate, Signals, rank};
use serde::Serialize;
use std::collections::HashMap;
use utoipa::ToSchema;
use uuid::Uuid;

#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct ChallengeRecommendationOut {
    pub challenge_id: Uuid,
    pub slug: String,
    pub title: String,
    pub category: String,
    pub difficulty: String,
    pub points: i32,
    pub difficulty_score: f64,
    pub recommendation_score: f64,
    /// The ranking that produced this suggestion: `rule` or `graph`.
    pub source: &'static str,
    pub skills: Vec<SkillBrief>,
}

async fn signals(client: &impl Sql, user_id: Uuid) -> Result<Signals> {
    let solved: Vec<Uuid> =
        client.column("SELECT challenge_id FROM submissions WHERE user_id = $1 AND is_correct", &[&user_id]).await?;
    let co_solves: Vec<(Uuid, i64)> = client
        .rows(
            "SELECT s.challenge_id, count(DISTINCT s.user_id) FROM submissions s
             WHERE s.is_correct AND NOT s.challenge_id = ANY($1)
               AND s.user_id IN (SELECT user_id FROM submissions WHERE is_correct AND challenge_id = ANY($1))
             GROUP BY s.challenge_id",
            &[&solved],
        )
        .await?;
    let mut paths: HashMap<Uuid, HashMap<Uuid, i32>> = HashMap::new();
    let steps: Vec<(Uuid, Uuid, i32)> =
        client.rows("SELECT learning_path_id, challenge_id, step_order FROM learning_path_steps", &[]).await?;
    for (path, challenge, order) in steps {
        paths.entry(path).or_default().insert(challenge, order);
    }
    Ok(Signals {
        co_solves: co_solves.into_iter().collect(),
        paths: paths.into_values().collect(),
        solved: solved.into_iter().collect(),
    })
}

/// Ranks the unsolved published challenges and records what was shown, once a day for each challenge.
pub async fn suggest(db: &Db, user_id: Uuid, graph: bool, limit: usize) -> Result<Vec<ChallengeRecommendationOut>> {
    let client = db.get().await?;
    let rows = client
        .query(
            &client
                .prepare_cached(
                    "SELECT id, slug, title, category, difficulty, points, difficulty_score,
                            ARRAY(SELECT skill_id FROM challenge_skills l WHERE l.challenge_id = c.id ORDER BY skill_id)
                     FROM challenges c WHERE status = 'published'
                       AND NOT EXISTS (SELECT 1 FROM submissions s
                                       WHERE s.challenge_id = c.id AND s.user_id = $1 AND s.is_correct)
                     ORDER BY points, slug",
                )
                .await?,
            &[&user_id],
        )
        .await?;
    let mut candidates = Vec::with_capacity(rows.len());
    for row in &rows {
        candidates.push(Candidate {
            id: row.try_get(0)?,
            points: row.try_get(5)?,
            difficulty_score: row.try_get(6)?,
            skills: row.try_get(7)?,
        });
    }
    let competency: Vec<(Uuid, f64)> = client
        .rows("SELECT skill_id, competency_level FROM user_skill_profiles WHERE user_id = $1", &[&user_id])
        .await?;
    let signals = if graph && !candidates.is_empty() { Some(signals(&client, user_id).await?) } else { None };
    let ranked = rank(&candidates, &competency.into_iter().collect(), signals.as_ref(), limit.clamp(1, 50));
    let source = if graph { "graph" } else { "rule" };

    let mut wanted: Vec<Uuid> = ranked.iter().flat_map(|(i, _)| candidates[*i].skills.iter().copied()).collect();
    wanted.sort_unstable();
    wanted.dedup();
    let skills: Vec<SkillBrief> =
        client.rows("SELECT id, slug, name, icon FROM skills WHERE id = ANY($1)", &[&wanted]).await?;
    let mut suggestions = Vec::with_capacity(ranked.len());
    for (index, score) in ranked {
        let (row, candidate) = (&rows[index], &candidates[index]);
        suggestions.push(ChallengeRecommendationOut {
            challenge_id: candidate.id,
            slug: row.try_get(1)?,
            title: row.try_get(2)?,
            category: row.try_get(3)?,
            difficulty: row.try_get(4)?,
            points: candidate.points,
            difficulty_score: candidate.difficulty_score,
            recommendation_score: score,
            source,
            skills: skills.iter().filter(|skill| candidate.skills.contains(&skill.id)).cloned().collect(),
        });
    }
    let shown: Vec<Uuid> = suggestions.iter().map(|s| s.challenge_id).collect();
    let today = Utc::now().date_naive();
    client
        .run(
            "INSERT INTO recommendation_logs (id, user_id, challenge_id, source)
             SELECT gen_random_uuid(), $1, shown, $3 FROM unnest($2::uuid[]) AS shown
             WHERE NOT EXISTS (SELECT 1 FROM recommendation_logs r
                               WHERE r.user_id = $1 AND r.challenge_id = shown AND r.generated_at >= $4::date)",
            &[&user_id, &shown, &source, &today],
        )
        .await?;
    Ok(suggestions)
}
