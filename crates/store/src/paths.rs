//! Learning paths.
use crate::audit::Actor;
use crate::db::{Db, Sql, record, violation};
use cyberlab_domain::content::{LearningPathCreate, LearningPathStepCreate, step_states};
use cyberlab_domain::{Error, Permission, Result, text};
use serde::Serialize;
use serde_json::json;
use utoipa::ToSchema;
use uuid::Uuid;

record! {
    pub struct LearningPathSummary {
        pub id: Uuid,
        pub slug: String,
        pub title: String,
        pub description: Option<String>,
        pub is_published: bool,
    }
}

#[derive(Debug, Serialize, ToSchema)]
pub struct LearningPathStepOut {
    pub challenge_id: Uuid,
    pub title: String,
    pub step_order: i32,
    /// `completed`, `unlocked` or `locked`.
    pub status: &'static str,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct LearningPathDetail {
    #[serde(flatten)]
    pub path: LearningPathSummary,
    pub steps: Vec<LearningPathStepOut>,
}

const SELECT: &str = "SELECT id, slug, title, description, is_published FROM learning_paths";

pub async fn list(db: &Db, include_drafts: bool) -> Result<Vec<LearningPathSummary>> {
    let sql = format!("{SELECT} WHERE $1 OR is_published ORDER BY title, id");
    Ok(db.get().await?.rows(&sql, &[&include_drafts]).await?)
}

/// A path with the reader's progress. Drafts are visible only to people who manage paths.
pub async fn get(db: &Db, id: Uuid, reader: Option<&Actor>) -> Result<LearningPathDetail> {
    let client = db.get().await?;
    let manages = reader.is_some_and(|actor| actor.can(Permission::PathManage));
    let path: Option<LearningPathSummary> = client.opt(&format!("{SELECT} WHERE id = $1"), &[&id]).await?;
    let path = path.filter(|p| p.is_published || manages).ok_or_else(|| Error::not_found("Path not found"))?;
    let steps: Vec<(Uuid, String, i32, bool)> = client
        .rows(
            "SELECT s.challenge_id, c.title, s.step_order,
                    EXISTS (SELECT 1 FROM submissions x WHERE x.challenge_id = c.id AND x.user_id = $2 AND x.is_correct)
             FROM learning_path_steps s JOIN challenges c ON c.id = s.challenge_id
             WHERE s.learning_path_id = $1 ORDER BY s.step_order, c.title",
            &[&id, &reader.map(|actor| actor.id)],
        )
        .await?;
    let states = step_states(&steps.iter().map(|step| step.3).collect::<Vec<_>>());
    let steps = steps
        .into_iter()
        .zip(states)
        .map(|((challenge_id, title, step_order, _), status)| LearningPathStepOut {
            challenge_id,
            title,
            step_order,
            status,
        })
        .collect();
    Ok(LearningPathDetail { path, steps })
}

pub async fn create(db: &Db, actor: &Actor, data: LearningPathCreate) -> Result<LearningPathSummary> {
    let mut client = db.get().await?;
    let tx = client.transaction().await?;
    let slug = text::typed_slug(&data.slug);
    let created = tx
        .one(
            "INSERT INTO learning_paths (id, slug, title, description, is_published)
             VALUES (gen_random_uuid(), $1, $2, $3, $4) RETURNING *",
            &[&slug, &data.title.trim(), &data.description, &data.is_published],
        )
        .await
        .map_err(|e| violation(e, Error::conflict("A learning path with this slug exists")))?;
    actor.audit(&tx, "learning_path.create", &slug, None).await?;
    tx.commit().await?;
    Ok(created)
}

pub async fn add_step(db: &Db, actor: &Actor, id: Uuid, data: &LearningPathStepCreate) -> Result<()> {
    let mut client = db.get().await?;
    let tx = client.transaction().await?;
    let slug: Vec<String> = tx.column("SELECT slug FROM learning_paths WHERE id = $1", &[&id]).await?;
    let slug = slug.first().ok_or_else(|| Error::not_found("Path not found"))?;
    let added = tx
        .run(
            "INSERT INTO learning_path_steps (id, learning_path_id, challenge_id, step_order)
             SELECT gen_random_uuid(), $1, id, $3 FROM challenges WHERE id = $2",
            &[&id, &data.challenge_id, &data.step_order],
        )
        .await
        .map_err(|e| violation(e, Error::conflict("Challenge already in path")))?;
    if added == 0 {
        return Err(Error::not_found("Challenge not found"));
    }
    actor.audit(&tx, "learning_path.step_add", slug, Some(json!({"challenge_id": data.challenge_id}))).await?;
    tx.commit().await?;
    Ok(())
}
