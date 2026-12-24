//! Pseudonymous exports, research metrics, the knowledge graph and the experiment registry.
use crate::audit::Actor;
use crate::db::{Db, Js, Sql, record};
use chrono::{DateTime, TimeDelta, Utc};
use cyberlab_domain::research::{DATASET_KINDS, DatasetCreate, ExperimentCreate, ExperimentUpdate, participant_id};
use cyberlab_domain::{Error, Permission, Result, num};
use futures_util::TryStreamExt;
use serde::Serialize;
use serde_json::{Map, Value, json};
use std::path::{Path, PathBuf};
use tokio::io::{AsyncWriteExt, BufWriter};
use tokio_postgres::types::Json;
use utoipa::ToSchema;
use uuid::Uuid;

type Object = Map<String, Value>;

record! {
    pub struct ResearchDatasetOut {
        pub id: Uuid,
        pub name: String,
        pub description: Option<String>,
        pub kind: String,
        pub pseudonymized: bool,
        pub row_count: i32,
        pub file_ref: Option<String>,
        pub created_by: Option<Uuid>,
        pub expires_at: Option<DateTime<Utc>>,
        pub created_at: DateTime<Utc>,
    }
    pub struct ResearchExperimentOut {
        pub id: Uuid,
        pub name: String,
        pub description: Option<String>,
        pub model_ref: String,
        #[schema(value_type = Option<Object>)]
        pub params: Js<Option<Object>>,
        #[schema(value_type = Option<Object>)]
        pub metrics: Js<Option<Object>>,
        pub status: String,
        pub created_by: Option<Uuid>,
        pub created_at: DateTime<Utc>,
    }
    pub struct MetricsLearning {
        pub assessed_users: i64,
        pub completion_rate: f64,
        pub avg_skill_delta: f64,
        pub retention_rate: f64,
        pub median_days_to_competency: Option<f64>,
    }
    pub struct MetricsEngagement {
        pub weekly_active_users: i64,
        pub challenges_attempted: i64,
        pub hints_used: i64,
        pub median_return_days: Option<f64>,
    }
    pub struct ChallengeQualityMetric {
        pub challenge_id: Uuid,
        pub slug: String,
        pub title: String,
        pub success_rate: f64,
        pub median_solve_seconds: Option<f64>,
        pub abandonment_rate: f64,
    }
}

#[derive(Debug, Serialize, ToSchema)]
pub struct SourceRecommendationMetrics {
    pub source: String,
    pub served: i64,
    pub accepted: i64,
    pub solved: i64,
    pub acceptance_rate: f64,
    pub completion_rate: f64,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct MetricsRecommendations {
    pub served: i64,
    pub accepted: i64,
    pub solved: i64,
    pub acceptance_rate: f64,
    pub completion_rate: f64,
    pub per_source: Vec<SourceRecommendationMetrics>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct ResearchMetricsOut {
    pub learning: MetricsLearning,
    pub engagement: MetricsEngagement,
    pub challenge_quality: Vec<ChallengeQualityMetric>,
    pub recommendations: MetricsRecommendations,
    pub generated_at: DateTime<Utc>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct GraphNode {
    pub id: String,
    /// `skill`, `challenge` or `category`.
    pub r#type: &'static str,
    pub label: String,
    #[schema(value_type = Object)]
    pub meta: Value,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct GraphEdge {
    pub source: String,
    pub target: String,
    /// `requires`, `in`, `co_solved` or `step`.
    pub relation: &'static str,
    pub weight: f64,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct ResearchGraphOut {
    pub nodes: Vec<GraphNode>,
    pub edges: Vec<GraphEdge>,
    pub generated_at: DateTime<Utc>,
}

/// The rows of one export. `sub` is replaced by a pseudonym before anything is written.
fn export_sql(kind: &str) -> &'static str {
    match kind {
        "submissions" => {
            "SELECT u.keycloak_sub AS sub, s.challenge_id, c.slug AS challenge_slug, c.title, c.category, c.difficulty,
                    c.points, s.is_correct, s.earned_points, s.created_at
             FROM submissions s JOIN challenges c ON c.id = s.challenge_id JOIN users u ON u.id = s.user_id
             ORDER BY s.created_at, s.id"
        }
        "skill_profiles" => {
            "SELECT u.keycloak_sub AS sub, p.skill_id, k.slug AS skill_slug, k.name AS skill_name,
                    k.parent_id AS parent_skill_id, round(p.competency_level::numeric, 4)::float8 AS competency_level,
                    p.last_updated
             FROM user_skill_profiles p JOIN users u ON u.id = p.user_id JOIN skills k ON k.id = p.skill_id
             ORDER BY p.last_updated, p.id"
        }
        "badges" => {
            "SELECT u.keycloak_sub AS sub, x.badge_id, b.code AS badge_code, b.name AS badge_name, x.earned_at,
                    x.evidence
             FROM user_badges x JOIN users u ON u.id = x.user_id JOIN badges b ON b.id = x.badge_id
             ORDER BY x.earned_at, x.id"
        }
        "hints" => {
            "SELECT u.keycloak_sub AS sub, h.challenge_id, c.slug AS challenge_slug, c.title, h.hint_index, h.revealed_at
             FROM hint_reveals h JOIN challenges c ON c.id = h.challenge_id JOIN users u ON u.id = h.user_id
             ORDER BY h.revealed_at, h.id"
        }
        "labs" => {
            "SELECT u.keycloak_sub AS sub, l.challenge_id, c.slug AS challenge_slug, c.title, l.status, l.created_at,
                    l.updated_at, l.expires_at
             FROM lab_instances l JOIN challenges c ON c.id = l.challenge_id JOIN users u ON u.id = l.user_id
             ORDER BY l.created_at, l.id"
        }
        "learning_progress" => {
            "SELECT u.keycloak_sub AS sub, s.challenge_id, c.slug AS challenge_slug, c.title, p.learning_path_id,
                    p.step_order, s.created_at AS solved_at
             FROM submissions s JOIN challenges c ON c.id = s.challenge_id JOIN users u ON u.id = s.user_id
             LEFT JOIN learning_path_steps p ON p.challenge_id = s.challenge_id
             WHERE s.is_correct ORDER BY s.created_at, s.id, p.learning_path_id"
        }
        _ => {
            "SELECT u.keycloak_sub AS sub, a.day AS activity_date, sum(a.attempt) AS attempts, sum(a.solve) AS solves,
                    sum(a.hint) AS hints_used
             FROM (SELECT user_id, created_at::date AS day, 1 AS attempt, is_correct::integer AS solve, 0 AS hint
                   FROM submissions
                   UNION ALL SELECT user_id, revealed_at::date, 0, 0, 1 FROM hint_reveals) a
             JOIN users u ON u.id = a.user_id GROUP BY u.id, a.day ORDER BY u.id, a.day"
        }
    }
}

/// One CSV field, with quotes only where they are needed.
fn csv_field(value: Option<&Value>) -> String {
    let text = match value {
        None | Some(Value::Null) => return String::new(),
        // Earlier exports wrote booleans like this, and analysis scripts read them.
        Some(Value::Bool(flag)) => return if *flag { "True" } else { "False" }.into(),
        Some(Value::String(text)) => text.clone(),
        Some(other) => other.to_string(),
    };
    if text.contains([',', '"', '\r', '\n']) { format!("\"{}\"", text.replace('"', "\"\"")) } else { text }
}

async fn write_files(db: &Db, kinds: &[&str], tagged: bool, secret: &str, json: &Path, csv: &Path) -> Result<i32> {
    let mut client = db.get().await?;
    // One snapshot, so the kinds of a combined export agree with each other.
    let tx = client
        .build_transaction()
        .isolation_level(tokio_postgres::IsolationLevel::RepeatableRead)
        .read_only(true)
        .start()
        .await?;
    let mut columns: Vec<String> = Vec::new();
    let mut add = |name: &str| {
        if !columns.iter().any(|c| c == name) {
            columns.push(name.to_owned());
        }
    };
    let mut statements = Vec::new();
    for kind in kinds {
        for column in tx.prepare(export_sql(kind)).await?.columns() {
            if column.name() != "sub" {
                add(column.name());
            }
        }
        add("participant_id");
        if tagged {
            add("source_kind");
        }
        statements.push(tx.prepare(&format!("SELECT row_to_json(t) FROM ({}) t", export_sql(kind))).await?);
    }
    let mut json_file = BufWriter::new(tokio::fs::File::create(json).await?);
    let mut csv_file = BufWriter::new(tokio::fs::File::create(csv).await?);
    csv_file.write_all((columns.join(",") + "\r\n").as_bytes()).await?;
    let mut count = 0;
    for (kind, statement) in kinds.iter().zip(&statements) {
        let no_params: [i32; 0] = [];
        let rows = tx.query_raw(statement, no_params).await?;
        futures_util::pin_mut!(rows);
        while let Some(row) = rows.try_next().await? {
            let Json(mut fields): Json<Object> = row.try_get(0)?;
            let subject = fields.shift_remove("sub").unwrap_or_default();
            fields.insert("participant_id".into(), participant_id(secret, subject.as_str().unwrap_or_default()).into());
            if tagged {
                fields.insert("source_kind".into(), (*kind).into());
            }
            json_file.write_all(if count == 0 { b"[\n  " } else { b",\n  " }).await?;
            json_file.write_all(&serde_json::to_vec(&fields)?).await?;
            let line: Vec<_> = columns.iter().map(|column| csv_field(fields.get(column))).collect();
            csv_file.write_all((line.join(",") + "\r\n").as_bytes()).await?;
            count += 1;
        }
    }
    json_file.write_all(if count == 0 { b"[]\n" } else { b"\n]\n" }).await?;
    json_file.flush().await?;
    csv_file.flush().await?;
    Ok(count)
}

pub struct Export<'a> {
    pub directory: &'a Path,
    pub secret: &'a str,
    pub default_days: i64,
}

pub async fn build(db: &Db, actor: &Actor, data: DatasetCreate, export: &Export<'_>) -> Result<ResearchDatasetOut> {
    let all = data.kind == "all";
    let kinds: Vec<&str> = if all { DATASET_KINDS.to_vec() } else { vec![data.kind.as_str()] };
    let id = Uuid::new_v4();
    let (csv_name, json_name) = (format!("{id}.csv"), format!("{id}.json"));
    let (csv, json) = (export.directory.join(&csv_name), export.directory.join(json_name));
    tokio::fs::create_dir_all(export.directory).await?;
    let saved: Result<ResearchDatasetOut> = async {
        let rows = write_files(db, &kinds, all, export.secret, &json, &csv).await?;
        let expires_at = Utc::now() + TimeDelta::days(data.expires_in_days.unwrap_or(export.default_days));
        let mut client = db.get().await?;
        let tx = client.transaction().await?;
        let dataset = tx
            .one(
                "INSERT INTO research_datasets (id, name, description, kind, pseudonymized, row_count, file_ref,
                     created_by, expires_at)
                 VALUES ($1, $2, $3, $4, true, $5, $6, $7, $8) RETURNING *",
                &[&id, &data.name.trim(), &data.description, &data.kind, &rows, &csv_name, &actor.id, &expires_at],
            )
            .await?;
        actor
            .audit(&tx, "research.dataset.create", &id.to_string(), Some(json!({"kind": data.kind, "rows": rows})))
            .await?;
        tx.commit().await?;
        Ok(dataset)
    }
    .await;
    if saved.is_err() {
        // Files without a ledger entry would never expire.
        remove_files([&csv, &json]).await;
    }
    saved
}

async fn remove_files(paths: [&PathBuf; 2]) {
    for path in paths {
        match tokio::fs::remove_file(path).await {
            Err(error) if error.kind() != std::io::ErrorKind::NotFound => {
                tracing::error!(%error, path = %path.display(), "could not remove a research file");
            }
            _ => {}
        }
    }
}

pub async fn datasets(db: &Db) -> Result<Vec<ResearchDatasetOut>> {
    Ok(db.get().await?.rows("SELECT * FROM research_datasets ORDER BY created_at DESC, id", &[]).await?)
}

async fn find(client: &impl Sql, id: Uuid) -> Result<ResearchDatasetOut> {
    client
        .opt("SELECT * FROM research_datasets WHERE id = $1", &[&id])
        .await?
        .ok_or_else(|| Error::not_found("Dataset not found"))
}

pub async fn dataset(db: &Db, id: Uuid) -> Result<ResearchDatasetOut> {
    find(&db.get().await?, id).await
}

fn ensure_owner(actor: &Actor, owner: Option<Uuid>) -> Result<()> {
    if owner == Some(actor.id) { Ok(()) } else { actor.require(Permission::UserManage) }
}

/// The artifact's path in one format. The database only ever holds names that this module created,
/// but a name with a directory in it is refused anyway.
fn artifact(directory: &Path, dataset: &ResearchDatasetOut, format: &str) -> Result<PathBuf> {
    let name = dataset.file_ref.as_deref().ok_or_else(|| Error::not_found("Dataset has no artifact"))?;
    if Path::new(name).components().count() != 1 || name.starts_with('.') {
        return Err(Error::internal("Dataset artifact has an unsafe name"));
    }
    Ok(directory.join(name).with_extension(format))
}

/// Opens an export for download and records who took it.
pub async fn download(
    db: &Db,
    actor: &Actor,
    id: Uuid,
    format: &str,
    directory: &Path,
) -> Result<(ResearchDatasetOut, tokio::fs::File)> {
    let client = db.get().await?;
    let dataset = find(&client, id).await?;
    if dataset.expires_at.is_some_and(|at| at < Utc::now()) {
        return Err(Error::gone(
            "This dataset has expired and can no longer be downloaded. Build a fresh export from the research datasets page.",
        ));
    }
    if !["csv", "json"].contains(&format) {
        return Err(Error::bad_request("format must be csv or json"));
    }
    let path = artifact(directory, &dataset, format)?;
    let file = tokio::fs::File::open(path).await.map_err(|e| Error::not_found("Artifact missing").because(e))?;
    let details = json!({"format": format, "kind": dataset.kind, "rows": dataset.row_count});
    actor.audit(&client, "research.dataset.download", &id.to_string(), Some(details)).await?;
    Ok((dataset, file))
}

pub async fn delete_dataset(db: &Db, actor: &Actor, id: Uuid, directory: &Path) -> Result<()> {
    let mut client = db.get().await?;
    let tx = client.transaction().await?;
    let dataset = find(&tx, id).await?;
    ensure_owner(actor, dataset.created_by)?;
    tx.run("DELETE FROM research_datasets WHERE id = $1", &[&id]).await?;
    actor.audit(&tx, "research.dataset.delete", &id.to_string(), None).await?;
    tx.commit().await?;
    if dataset.file_ref.is_some() {
        remove_files([&artifact(directory, &dataset, "csv")?, &artifact(directory, &dataset, "json")?]).await;
    }
    Ok(())
}

pub async fn metrics(db: &Db) -> Result<ResearchMetricsOut> {
    let client = db.get().await?;
    let (assessed, attempted, solved, retained): (i64, i64, i64, i64) = client
        .one(
            "WITH pairs AS (SELECT user_id, challenge_id, bool_or(is_correct) AS solved
                            FROM submissions GROUP BY user_id, challenge_id)
             SELECT (SELECT count(DISTINCT user_id) FROM pairs), (SELECT count(*) FROM pairs),
                    (SELECT count(*) FROM pairs WHERE solved),
                    (SELECT count(*) FROM (SELECT user_id FROM submissions GROUP BY user_id
                                           HAVING count(DISTINCT date_trunc('week', created_at)) >= 2) returning_users)",
            &[],
        )
        .await?;
    let (competency, weekly, hints, gap): (Option<f64>, i64, i64, Option<f64>) = client
        .one(
            "SELECT (SELECT avg(level) FROM (SELECT percentile_cont(0.5) WITHIN GROUP (ORDER BY competency_level) AS level
                                             FROM user_skill_profiles GROUP BY user_id) medians),
                    (SELECT count(DISTINCT user_id) FROM submissions WHERE created_at >= now() - interval '7 days'),
                    (SELECT count(*) FROM hint_reveals),
                    (SELECT percentile_cont(0.5) WITHIN GROUP (ORDER BY gap) FROM (
                         SELECT day - lag(day) OVER (PARTITION BY user_id ORDER BY day) AS gap
                         FROM (SELECT DISTINCT user_id, created_at::date AS day FROM submissions) days) gaps
                     WHERE gap IS NOT NULL)",
            &[],
        )
        .await?;
    let quality: Vec<(Uuid, String, String, i64, i64, Option<f64>)> = client
        .rows(
            "SELECT c.id, c.slug, c.title, count(a.user_id), count(a.user_id) FILTER (WHERE a.solved),
                    percentile_cont(0.5) WITHIN GROUP (ORDER BY a.seconds)
             FROM challenges c
             LEFT JOIN (SELECT challenge_id, user_id, bool_or(is_correct) AS solved,
                               extract(epoch FROM min(created_at) FILTER (WHERE is_correct) - min(created_at))::float8
                                   AS seconds
                        FROM submissions GROUP BY challenge_id, user_id) a ON a.challenge_id = c.id
             WHERE c.status = 'published' GROUP BY c.id ORDER BY c.title, c.id",
            &[],
        )
        .await?;
    let sources: Vec<(String, i64, i64, i64)> = client
        .rows(
            "SELECT source, count(*), count(*) FILTER (WHERE attempted AND NOT solved), count(*) FILTER (WHERE solved)
             FROM (SELECT r.source, count(s.id) > 0 AS attempted, coalesce(bool_or(s.is_correct), false) AS solved
                   FROM recommendation_logs r
                   LEFT JOIN submissions s ON s.user_id = r.user_id AND s.challenge_id = r.challenge_id
                     AND s.created_at BETWEEN r.generated_at AND r.generated_at + interval '7 days'
                   GROUP BY r.id) served
             GROUP BY source ORDER BY source",
            &[],
        )
        .await?;
    let sum = |pick: fn(&(String, i64, i64, i64)) -> i64| sources.iter().map(pick).sum::<i64>();
    let (served, accepted, finished) = (sum(|s| s.1), sum(|s| s.2), sum(|s| s.3));
    Ok(ResearchMetricsOut {
        learning: MetricsLearning {
            assessed_users: assessed,
            completion_rate: num::ratio(solved, attempted, 4),
            avg_skill_delta: num::round_to(competency.unwrap_or(0.0), 2),
            retention_rate: num::ratio(retained, assessed, 4),
            median_days_to_competency: None,
        },
        engagement: MetricsEngagement {
            weekly_active_users: weekly,
            challenges_attempted: attempted,
            hints_used: hints,
            median_return_days: gap.map(|days| num::round_to(days, 1)),
        },
        challenge_quality: quality
            .into_iter()
            .map(|(challenge_id, slug, title, students, solvers, seconds)| ChallengeQualityMetric {
                challenge_id,
                slug,
                title,
                success_rate: num::ratio(solvers, students, 4),
                median_solve_seconds: seconds.map(|s| num::round_to(s, 1)),
                abandonment_rate: num::ratio(students - solvers, students, 4),
            })
            .collect(),
        recommendations: MetricsRecommendations {
            served,
            accepted,
            solved: finished,
            acceptance_rate: num::ratio(accepted, served, 4),
            completion_rate: num::ratio(finished, served, 4),
            per_source: sources
                .into_iter()
                .map(|(source, served, accepted, solved)| SourceRecommendationMetrics {
                    source,
                    served,
                    accepted,
                    solved,
                    acceptance_rate: num::ratio(accepted, served, 4),
                    completion_rate: num::ratio(solved, served, 4),
                })
                .collect(),
        },
        generated_at: Utc::now(),
    })
}

/// How skills, challenges, categories and learning paths are connected.
pub async fn graph(db: &Db) -> Result<ResearchGraphOut> {
    let client = db.get().await?;
    let skills = client
        .rows::<(Uuid, String, String, Option<String>)>(
            "SELECT id, slug, name, icon FROM skills ORDER BY name, id",
            &[],
        )
        .await?;
    let challenges = client
        .rows::<(Uuid, String, String, String, String, i32)>(
            "SELECT id, slug, title, category, difficulty, points FROM challenges
             WHERE status = 'published' ORDER BY title, id",
            &[],
        )
        .await?;
    let mut nodes: Vec<GraphNode> = Vec::new();
    for (id, slug, name, icon) in skills {
        nodes.push(GraphNode {
            id: format!("skill:{id}"),
            r#type: "skill",
            label: name,
            meta: json!({"slug": slug, "icon": icon}),
        });
    }
    let mut edges: Vec<GraphEdge> = Vec::new();
    let mut categories = std::collections::BTreeSet::new();
    for (id, slug, title, category, difficulty, points) in challenges {
        edges.push(GraphEdge {
            source: format!("challenge:{id}"),
            target: format!("category:{category}"),
            relation: "in",
            weight: 1.0,
        });
        nodes.push(GraphNode {
            id: format!("challenge:{id}"),
            r#type: "challenge",
            label: title,
            meta: json!({"slug": slug, "category": category, "difficulty": difficulty, "points": points}),
        });
        categories.insert(category);
    }
    nodes.extend(categories.into_iter().map(|category| GraphNode {
        id: format!("category:{category}"),
        r#type: "category",
        label: category,
        meta: json!({}),
    }));
    // Each query returns source, target and weight.
    const EDGES: [(&str, &str); 5] = [
        (
            "requires",
            "SELECT 'challenge:' || l.challenge_id, 'skill:' || l.skill_id, 1::float8
             FROM challenge_skills l JOIN challenges c ON c.id = l.challenge_id
             WHERE c.status = 'published' ORDER BY 1, 2",
        ),
        (
            "requires",
            "SELECT 'skill:' || parent_id, 'skill:' || id, 1::float8 FROM skills WHERE parent_id IS NOT NULL ORDER BY 1, 2",
        ),
        (
            "co_solved",
            "WITH solved AS (SELECT DISTINCT s.user_id, l.skill_id FROM submissions s
                             JOIN challenge_skills l ON l.challenge_id = s.challenge_id WHERE s.is_correct)
             SELECT 'skill:' || a.skill_id, 'skill:' || b.skill_id, count(*)::float8
             FROM solved a JOIN solved b ON b.user_id = a.user_id AND a.skill_id < b.skill_id
             GROUP BY a.skill_id, b.skill_id ORDER BY 3 DESC, 1, 2 LIMIT 200",
        ),
        (
            "co_solved",
            "SELECT 'challenge:' || a.challenge_id, 'challenge:' || b.challenge_id, count(*)::float8
             FROM submissions a JOIN submissions b ON b.user_id = a.user_id AND a.challenge_id < b.challenge_id
             JOIN challenges ca ON ca.id = a.challenge_id AND ca.status = 'published'
             JOIN challenges cb ON cb.id = b.challenge_id AND cb.status = 'published'
             WHERE a.is_correct AND b.is_correct
             GROUP BY a.challenge_id, b.challenge_id ORDER BY 3 DESC, 1, 2 LIMIT 200",
        ),
        (
            "step",
            "SELECT 'challenge:' || s.challenge_id, 'challenge:' || s.next_id, 1::float8
             FROM (SELECT challenge_id, lead(challenge_id) OVER (PARTITION BY learning_path_id ORDER BY step_order, id)
                              AS next_id FROM learning_path_steps) s
             JOIN challenges a ON a.id = s.challenge_id AND a.status = 'published'
             JOIN challenges b ON b.id = s.next_id AND b.status = 'published' ORDER BY 1, 2",
        ),
    ];
    for (relation, sql) in EDGES {
        let found: Vec<(String, String, f64)> = client.rows(sql, &[]).await?;
        edges.extend(found.into_iter().map(|(source, target, weight)| GraphEdge { source, target, relation, weight }));
    }
    Ok(ResearchGraphOut { nodes, edges, generated_at: Utc::now() })
}

pub async fn experiments(db: &Db) -> Result<Vec<ResearchExperimentOut>> {
    Ok(db.get().await?.rows("SELECT * FROM research_experiments ORDER BY created_at DESC, id", &[]).await?)
}

pub async fn experiment(db: &Db, id: Uuid) -> Result<ResearchExperimentOut> {
    db.get()
        .await?
        .opt("SELECT * FROM research_experiments WHERE id = $1", &[&id])
        .await?
        .ok_or_else(|| Error::not_found("Experiment not found"))
}

pub async fn create_experiment(db: &Db, actor: &Actor, data: ExperimentCreate) -> Result<ResearchExperimentOut> {
    let mut client = db.get().await?;
    let tx = client.transaction().await?;
    let created: ResearchExperimentOut = tx
        .one(
            "INSERT INTO research_experiments (id, name, description, model_ref, params, status, created_by)
             VALUES (gen_random_uuid(), $1, $2, $3, $4, 'queued', $5) RETURNING *",
            &[&data.name.trim(), &data.description, &data.model_ref.trim(), &data.params.map(Json), &actor.id],
        )
        .await?;
    actor.audit(&tx, "research.experiment.create", &created.id.to_string(), None).await?;
    tx.commit().await?;
    Ok(created)
}

async fn owned_experiment(tx: &impl Sql, actor: &Actor, id: Uuid) -> Result<()> {
    let owner: Vec<Option<Uuid>> =
        tx.column("SELECT created_by FROM research_experiments WHERE id = $1 FOR UPDATE", &[&id]).await?;
    ensure_owner(actor, *owner.first().ok_or_else(|| Error::not_found("Experiment not found"))?)
}

pub async fn update_experiment(
    db: &Db,
    actor: &Actor,
    id: Uuid,
    data: ExperimentUpdate,
) -> Result<ResearchExperimentOut> {
    let mut client = db.get().await?;
    let tx = client.transaction().await?;
    owned_experiment(&tx, actor, id).await?;
    let updated = tx
        .one(
            "UPDATE research_experiments SET status = coalesce($2, status), metrics = coalesce($3, metrics)
             WHERE id = $1 RETURNING *",
            &[&id, &data.status, &data.metrics.map(Json)],
        )
        .await?;
    actor.audit(&tx, "research.experiment.update", &id.to_string(), None).await?;
    tx.commit().await?;
    Ok(updated)
}

pub async fn delete_experiment(db: &Db, actor: &Actor, id: Uuid) -> Result<()> {
    let mut client = db.get().await?;
    let tx = client.transaction().await?;
    owned_experiment(&tx, actor, id).await?;
    tx.run("DELETE FROM research_experiments WHERE id = $1", &[&id]).await?;
    actor.audit(&tx, "research.experiment.delete", &id.to_string(), None).await?;
    tx.commit().await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn csv_fields_are_quoted_when_needed() {
        assert_eq!(csv_field(Some(&json!("a,b\"c"))), "\"a,b\"\"c\"");
        assert_eq!(csv_field(Some(&json!({"a": [1, 2]}))), "\"{\"\"a\"\":[1,2]}\"");
        assert_eq!(csv_field(Some(&json!(true))) + &csv_field(None) + &csv_field(Some(&json!(1.5))), "True1.5");
    }
}
