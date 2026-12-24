//! Fills the catalogue: skills, badges and challenges.
use crate::challenges::link_skills;
use crate::db::{Db, Sql};
use cyberlab_domain::challenges::ChallengeCreate;
use cyberlab_domain::{Error, Result, flags, text};
use serde::Deserialize;
use serde_json::Value;
use tokio_postgres::types::Json;
use uuid::Uuid;

#[derive(Debug, Deserialize)]
pub struct Skill {
    pub slug: String,
    pub name: String,
    pub description: String,
}

#[derive(Debug, Deserialize)]
pub struct Badge {
    pub code: String,
    pub name: String,
    pub description: String,
    pub icon: String,
    pub criteria: Value,
    pub skill_slug: Option<String>,
}

#[derive(Debug, Default)]
pub struct Summary {
    pub skills: u64,
    pub badges: u64,
    pub new_challenges: usize,
    pub updated_challenges: usize,
}

/// Adds missing skills and badges. A challenge with the same slug is replaced by its definition,
/// because the files are where the catalogue is maintained.
pub async fn run(db: &Db, skills: &[Skill], badges: &[Badge], challenges: &[ChallengeCreate]) -> Result<Summary> {
    let mut client = db.get().await?;
    let tx = client.transaction().await?;
    let mut summary = Summary::default();
    for skill in skills {
        summary.skills += tx
            .run(
                "INSERT INTO skills (id, slug, name, description) VALUES (gen_random_uuid(), $1, $2, $3)
                 ON CONFLICT (slug) DO NOTHING",
                &[&skill.slug, &skill.name, &skill.description],
            )
            .await?;
    }
    // The clock and not the transaction time, so that lists keep the order of the files.
    for badge in badges {
        summary.badges += tx
            .run(
                "INSERT INTO badges (id, code, name, description, icon, criteria, skill_id, is_active, created_at)
                 VALUES (gen_random_uuid(), $1, $2, $3, $4, $5, (SELECT id FROM skills WHERE slug = $6), true,
                     clock_timestamp())
                 ON CONFLICT (code) DO NOTHING",
                &[&badge.code, &badge.name, &badge.description, &badge.icon, &Json(&badge.criteria), &badge.skill_slug],
            )
            .await?;
    }
    for data in challenges {
        let flag = data.flag.as_deref().filter(|flag| !flag.is_empty());
        let flag = flag.ok_or_else(|| Error::bad_request(format!("The challenge {:?} has no flag", data.title)))?;
        let slug = text::slugify(&data.title, "challenge");
        let known: Vec<Uuid> = tx.column("SELECT id FROM challenges WHERE slug = $1", &[&slug]).await?;
        let id: Uuid = tx
            .scalar(
                "INSERT INTO challenges (id, slug, title, description, instructions, category, difficulty, points,
                     estimated_minutes, skills, prerequisites, hints, hint_penalty, flag_hash, flag_format,
                     environment_type, lab_config, author_id, status, version, created_at)
                 VALUES (gen_random_uuid(), $1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14, $15, $16,
                     (SELECT id FROM users WHERE email = 'admin@cyberlab.local' LIMIT 1), 'published', 1,
                     clock_timestamp())
                 ON CONFLICT (slug) DO UPDATE SET
                     title = excluded.title, description = excluded.description,
                     instructions = excluded.instructions, category = excluded.category,
                     difficulty = excluded.difficulty, points = excluded.points,
                     estimated_minutes = excluded.estimated_minutes, skills = excluded.skills,
                     prerequisites = excluded.prerequisites, hints = excluded.hints,
                     hint_penalty = excluded.hint_penalty, flag_hash = excluded.flag_hash,
                     flag_format = excluded.flag_format, environment_type = excluded.environment_type,
                     lab_config = excluded.lab_config, updated_at = now()
                 RETURNING id",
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
                    &flags::hash(flag),
                    &data.flag_format,
                    &data.environment_type,
                    &data.lab_config.as_ref().map(Json),
                ],
            )
            .await?;
        link_skills(&tx, id, &data.skills).await?;
        if known.is_empty() {
            summary.new_challenges += 1;
        } else {
            summary.updated_challenges += 1;
        }
    }
    tx.commit().await?;
    Ok(summary)
}
