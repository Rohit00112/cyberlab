//! Competitions, registration, teams and scoreboards.
//!
//! Every change locks the competition row first. That keeps the phase, the challenge set and the
//! team sizes consistent when requests and the sweep run at the same time.
use crate::audit::{self, Actor};
use crate::badges;
use crate::db::{Changes, Db, Sql, record, violation};
use chrono::{DateTime, Utc};
use cyberlab_domain::competitions::{
    self as rules, Action, CompetitionChallengeAdd, CompetitionCreate, CompetitionLeaderboardEntry, CompetitionUpdate,
    ScoreBucket, Solve,
};
use cyberlab_domain::{Error, Result, num, text};
use serde::Serialize;
use serde_json::json;
use std::collections::{BTreeSet, HashMap};
use tokio_postgres::types::ToSql;
use utoipa::ToSchema;
use uuid::Uuid;

record! {
    pub struct CompetitionSummary {
        pub id: Uuid,
        pub slug: String,
        pub title: String,
        pub description: Option<String>,
        pub status: String,
        pub start_at: Option<DateTime<Utc>>,
        pub end_at: Option<DateTime<Utc>>,
        pub registration_ends_at: Option<DateTime<Utc>>,
        pub allow_teams: bool,
        pub max_team_size: i32,
        pub scoring_mode: String,
        pub freeze_leaderboard: bool,
        pub frozen_at: Option<DateTime<Utc>>,
        pub challenge_count: i64,
        pub participant_count: i64,
        pub created_at: DateTime<Utc>,
        pub updated_at: DateTime<Utc>,
    }
    pub struct ChallengeShot {
        pub id: Uuid,
        pub slug: String,
        pub title: String,
        pub category: String,
        pub difficulty: String,
        pub points: i32,
        pub environment_type: String,
    }
    pub struct CompetitionChallengeStats {
        pub challenge_id: Uuid,
        pub slug: String,
        pub title: String,
        pub solves: i64,
        pub solve_rate: f64,
        pub time_to_first_solve_seconds: Option<f64>,
    }
}

#[derive(Debug, Serialize, ToSchema)]
pub struct CompetitionChallengeOut {
    pub challenge: ChallengeShot,
    pub position: i32,
    pub points: Option<i32>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct TeamOut {
    pub id: Uuid,
    pub competition_id: Uuid,
    pub name: String,
    /// `captain` or `member`.
    pub role: String,
    pub member_count: i64,
    pub members: Vec<String>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct ParticipantSelf {
    pub registered: bool,
    pub entity_type: Option<&'static str>,
    pub entity_id: Option<Uuid>,
    pub entity_name: Option<String>,
    pub team: Option<TeamOut>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct CompetitionOut {
    #[serde(flatten)]
    pub summary: CompetitionSummary,
    pub rules: Option<String>,
    pub team_count: i64,
    pub challenges: Vec<CompetitionChallengeOut>,
    /// The reader's registration. Absent when they are not registered.
    pub me: Option<ParticipantSelf>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct CompetitionLeaderboardOut {
    pub items: Vec<CompetitionLeaderboardEntry>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct CompetitionResultsEntry {
    pub rank: i64,
    pub entity_type: &'static str,
    pub entity_id: Uuid,
    pub display_name: String,
    pub points: i64,
    pub solved_count: i64,
    pub solved_slugs: Vec<String>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct CompetitionResultsOut {
    pub competition_id: Uuid,
    pub slug: String,
    pub title: String,
    pub status: String,
    pub entries: Vec<CompetitionResultsEntry>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct CompetitionAnalyticsOut {
    pub competition_id: Uuid,
    pub slug: String,
    pub title: String,
    pub status: String,
    pub participant_count: i64,
    pub total_solves: i64,
    pub per_challenge: Vec<CompetitionChallengeStats>,
    pub score_distribution: Vec<ScoreBucket>,
}

const SUMMARY: &str = "
    SELECT c.*, (SELECT count(*) FROM competition_challenges x WHERE x.competition_id = c.id) AS challenge_count,
           (SELECT count(*) FROM competition_participants x WHERE x.competition_id = c.id) AS participant_count
    FROM competitions c";

fn not_found() -> Error {
    Error::not_found("Competition not found")
}

pub async fn list(db: &Db, status: Option<&str>, include_drafts: bool) -> Result<Vec<CompetitionSummary>> {
    let status = status.filter(|s| !s.is_empty());
    let sql = format!(
        "{SUMMARY} WHERE ($1::text IS NULL OR c.status = $1) AND ($2::bool OR c.status <> 'draft')
         ORDER BY c.created_at DESC, c.id"
    );
    Ok(db.get().await?.rows(&sql, &[&status, &include_drafts]).await?)
}

async fn summary(client: &impl Sql, id: Uuid) -> Result<CompetitionSummary> {
    client.opt(&format!("{SUMMARY} WHERE c.id = $1"), &[&id]).await?.ok_or_else(not_found)
}

async fn myself(client: &impl Sql, competition_id: Uuid, user_id: Uuid) -> Result<Option<ParticipantSelf>> {
    let registration: Option<(Option<Uuid>, Option<String>)> = client
        .opt(
            "SELECT p.team_id, u.display_name FROM competition_participants p JOIN users u ON u.id = p.user_id
             WHERE p.competition_id = $1 AND p.user_id = $2",
            &[&competition_id, &user_id],
        )
        .await?;
    let Some((team_id, name)) = registration else { return Ok(None) };
    let alone = ParticipantSelf {
        registered: true,
        entity_type: Some("user"),
        entity_id: Some(user_id),
        entity_name: name,
        team: None,
    };
    let Some(team_id) = team_id else { return Ok(Some(alone)) };
    let team: String = client.scalar("SELECT name FROM teams WHERE id = $1", &[&team_id]).await?;
    let members: Vec<(Uuid, String, Option<String>)> = client
        .rows(
            "SELECT m.user_id, m.role, u.display_name FROM team_members m JOIN users u ON u.id = m.user_id
             WHERE m.team_id = $1 ORDER BY m.joined_at, m.id",
            &[&team_id],
        )
        .await?;
    Ok(Some(ParticipantSelf {
        registered: true,
        entity_type: Some("team"),
        entity_id: Some(team_id),
        entity_name: Some(team.clone()),
        team: Some(TeamOut {
            id: team_id,
            competition_id,
            name: team,
            role: members.iter().find(|m| m.0 == user_id).map_or_else(|| "member".into(), |m| m.1.clone()),
            member_count: members.len() as i64,
            members: members.into_iter().filter_map(|m| m.2).collect(),
        }),
    }))
}

async fn view(client: &impl Sql, id: Uuid, reader: Option<Uuid>, with_rules: bool) -> Result<CompetitionOut> {
    let summary = summary(client, id).await?;
    let (rules_text, team_count): (Option<String>, i64) = client
        .one(
            "SELECT rules, (SELECT count(*) FROM teams WHERE competition_id = $1) FROM competitions WHERE id = $1",
            &[&id],
        )
        .await?;
    let rows = client
        .query(
            &client
                .prepare_cached(
                    "SELECT c.id, c.slug, c.title, c.category, c.difficulty, c.points, c.environment_type,
                            l.position, l.points AS own_points
                     FROM competition_challenges l JOIN challenges c ON c.id = l.challenge_id
                     WHERE l.competition_id = $1 ORDER BY l.position, c.slug",
                )
                .await?,
            &[&id],
        )
        .await?;
    let challenges = rows
        .iter()
        .map(|row| {
            Ok(CompetitionChallengeOut {
                challenge: crate::db::FromRow::from_row(row)?,
                position: row.try_get("position")?,
                points: row.try_get("own_points")?,
            })
        })
        .collect::<std::result::Result<_, tokio_postgres::Error>>()?;
    let me = match reader {
        Some(user_id) => myself(client, id, user_id).await?,
        None => None,
    };
    Ok(CompetitionOut {
        rules: rules_text.filter(|_| with_rules && rules::shows_rules(&summary.status)),
        summary,
        team_count,
        challenges,
        me,
    })
}

pub async fn get(db: &Db, id: Uuid, reader: Option<Uuid>, include_drafts: bool) -> Result<CompetitionOut> {
    let client = db.get().await?;
    let competition = view(&client, id, reader, true).await?;
    if !include_drafts && competition.summary.status == "draft" {
        return Err(not_found());
    }
    Ok(competition)
}

/// Locks the competition for the rest of the transaction.
async fn lock(tx: &impl Sql, id: Uuid) -> Result<CompetitionSummary> {
    tx.query_opt("SELECT 1 FROM competitions WHERE id = $1 FOR UPDATE", &[&id]).await?.ok_or_else(not_found)?;
    summary(tx, id).await
}

pub async fn create(db: &Db, actor: &Actor, data: CompetitionCreate) -> Result<CompetitionOut> {
    rules::check_schedule(data.start_at, data.end_at)?;
    let mut client = db.get().await?;
    let tx = client.transaction().await?;
    let base = text::slugify(&data.title, "competition");
    let mut slug: String = base.chars().take(120).collect();
    let id: Uuid = loop {
        let inserted = tx
            .column(
                "INSERT INTO competitions (id, slug, title, description, rules, status, start_at, end_at,
                     registration_ends_at, allow_teams, max_team_size, scoring_mode, freeze_leaderboard, created_by)
                 VALUES (gen_random_uuid(), $1, $2, $3, $4, 'draft', $5, $6, $7, $8, $9, $10, false, $11)
                 ON CONFLICT DO NOTHING RETURNING id",
                &[
                    &slug,
                    &data.title,
                    &data.description,
                    &data.rules,
                    &data.start_at,
                    &data.end_at,
                    &data.registration_ends_at,
                    &data.allow_teams,
                    &data.max_team_size,
                    &data.scoring_mode,
                    &actor.id,
                ],
            )
            .await?;
        if let Some(id) = inserted.first() {
            break *id;
        }
        slug = text::with_suffix(&base, 120);
    };
    actor.audit(&tx, "competition.create", &slug, None).await?;
    let created = view(&tx, id, Some(actor.id), false).await?;
    tx.commit().await?;
    Ok(created)
}

pub async fn update(db: &Db, actor: &Actor, id: Uuid, data: CompetitionUpdate) -> Result<CompetitionOut> {
    let mut client = db.get().await?;
    let tx = client.transaction().await?;
    let before = lock(&tx, id).await?;
    rules::ensure_fields_editable(&before.status)?;
    rules::check_schedule(data.start_at.unwrap_or(before.start_at), data.end_at.unwrap_or(before.end_at))?;
    let mut changes = Changes::default();
    changes
        .set("title", data.title)
        .set("description", data.description)
        .set("rules", data.rules)
        .set("start_at", data.start_at)
        .set("end_at", data.end_at)
        .set("registration_ends_at", data.registration_ends_at)
        .set("allow_teams", data.allow_teams)
        .set("max_team_size", data.max_team_size)
        .set("scoring_mode", data.scoring_mode);
    changes.apply(&tx, "competitions", id, "updated_at = now()").await?;
    actor.audit(&tx, "competition.update", &before.slug, None).await?;
    let updated = view(&tx, id, Some(actor.id), false).await?;
    tx.commit().await?;
    Ok(updated)
}

/// Saves the new phase. When a competition finishes, its participants get the badges they earned.
async fn enter(tx: &impl Sql, competition: &CompetitionSummary, to: &str, ip: Option<&str>) -> Result<()> {
    tx.run("UPDATE competitions SET status = $2, updated_at = now() WHERE id = $1", &[&competition.id, &to]).await?;
    if to == "finished" {
        // Taking the locks in one order prevents deadlocks between two finishing competitions.
        let participants: Vec<Uuid> = tx
            .column(
                "SELECT u.id FROM users u JOIN competition_participants p ON p.user_id = u.id
                 WHERE p.competition_id = $1 ORDER BY u.id FOR UPDATE OF u",
                &[&competition.id],
            )
            .await?;
        for user_id in participants {
            badges::grant(tx, user_id, ip).await?;
        }
    }
    Ok(())
}

pub async fn transition(db: &Db, actor: &Actor, id: Uuid, action: Action) -> Result<CompetitionOut> {
    let mut client = db.get().await?;
    let tx = client.transaction().await?;
    let before = lock(&tx, id).await?;
    let to = rules::transition(&before.status, action, before.start_at, before.end_at, Utc::now())?;
    let details = json!({"action": action.name(), "from": before.status, "to": to, "competition_id": id});
    actor.audit(&tx, "competition.transition", &before.slug, Some(details)).await?;
    enter(&tx, &before, to, actor.ip.as_deref()).await?;
    let changed = view(&tx, id, Some(actor.id), false).await?;
    tx.commit().await?;
    Ok(changed)
}

/// Starts and finishes competitions on time. Returns how many changed.
pub async fn advance_due(db: &Db) -> Result<usize> {
    const DUE: &str = "((status = 'scheduled' AND start_at <= now()) OR (status = 'live' AND end_at <= now()))";
    let mut client = db.get().await?;
    let due: Vec<Uuid> = client.column(&format!("SELECT id FROM competitions WHERE {DUE} ORDER BY id"), &[]).await?;
    let mut changed = 0;
    for id in due {
        // Each competition has its own transaction, so one failure does not hold back the others.
        let tx = client.transaction().await?;
        let still_due: Vec<Uuid> =
            tx.column(&format!("SELECT id FROM competitions WHERE id = $1 AND {DUE} FOR UPDATE"), &[&id]).await?;
        if still_due.is_empty() {
            continue;
        }
        let before = summary(&tx, id).await?;
        let to = if before.status == "scheduled" { "live" } else { "finished" };
        let details = json!({"action": "auto", "from": before.status, "to": to, "competition_id": id});
        audit::write(&tx, "competition.auto_transition", None, Some(&before.slug), None, Some(details)).await?;
        enter(&tx, &before, to, None).await?;
        tx.commit().await?;
        changed += 1;
    }
    Ok(changed)
}

pub async fn add_challenge(db: &Db, actor: &Actor, id: Uuid, data: &CompetitionChallengeAdd) -> Result<CompetitionOut> {
    let mut client = db.get().await?;
    let tx = client.transaction().await?;
    let competition = lock(&tx, id).await?;
    rules::ensure_challenges_editable(&competition.status)?;
    let points = data.points.filter(|_| competition.scoring_mode == "override");
    let added = tx
        .run(
            "INSERT INTO competition_challenges (id, competition_id, challenge_id, points, position)
             SELECT gen_random_uuid(), $1, c.id, $3,
                    (SELECT coalesce(max(position), -1) + 1 FROM competition_challenges WHERE competition_id = $1)
             FROM challenges c WHERE c.id = $2 AND c.status = 'published'",
            &[&id, &data.challenge_id, &points],
        )
        .await
        .map_err(|e| violation(e, Error::conflict("Challenge already in competition")))?;
    if added == 0 {
        return Err(Error::not_found("Challenge not found"));
    }
    let details = json!({"competition": competition.slug});
    actor.audit(&tx, "competition.challenge_add", &data.challenge_id.to_string(), Some(details)).await?;
    let changed = view(&tx, id, Some(actor.id), false).await?;
    tx.commit().await?;
    Ok(changed)
}

pub async fn remove_challenge(db: &Db, actor: &Actor, id: Uuid, challenge_id: Uuid) -> Result<CompetitionOut> {
    let mut client = db.get().await?;
    let tx = client.transaction().await?;
    let competition = lock(&tx, id).await?;
    rules::ensure_challenges_editable(&competition.status)?;
    let removed = tx
        .run(
            "DELETE FROM competition_challenges WHERE competition_id = $1 AND challenge_id = $2",
            &[&id, &challenge_id],
        )
        .await?;
    if removed > 0 {
        let details = json!({"competition": competition.slug});
        actor.audit(&tx, "competition.challenge_remove", &challenge_id.to_string(), Some(details)).await?;
    }
    let changed = view(&tx, id, Some(actor.id), false).await?;
    tx.commit().await?;
    Ok(changed)
}

pub async fn register(db: &Db, actor: &Actor, id: Uuid) -> Result<CompetitionOut> {
    let mut client = db.get().await?;
    let tx = client.transaction().await?;
    let competition = lock(&tx, id).await?;
    rules::ensure_registration_open(&competition.status, competition.registration_ends_at, Utc::now())?;
    tx.run(
        "INSERT INTO competition_participants (id, competition_id, user_id) VALUES (gen_random_uuid(), $1, $2)",
        &[&id, &actor.id],
    )
    .await
    .map_err(|e| violation(e, Error::conflict("Already registered")))?;
    actor.audit(&tx, "competition.register", &competition.slug, None).await?;
    let changed = view(&tx, id, Some(actor.id), false).await?;
    tx.commit().await?;
    Ok(changed)
}

pub async fn unregister(db: &Db, actor: &Actor, id: Uuid) -> Result<CompetitionOut> {
    let mut client = db.get().await?;
    let tx = client.transaction().await?;
    let competition = lock(&tx, id).await?;
    let registration: Vec<Option<Uuid>> = tx
        .column(
            "DELETE FROM competition_participants WHERE competition_id = $1 AND user_id = $2 RETURNING team_id",
            &[&id, &actor.id],
        )
        .await?;
    let team_id = registration.first().ok_or_else(|| Error::conflict("Not registered"))?;
    tx.run("DELETE FROM team_members WHERE team_id = $1 AND user_id = $2", &[team_id, &actor.id]).await?;
    actor.audit(&tx, "competition.unregister", &competition.slug, None).await?;
    let changed = view(&tx, id, Some(actor.id), false).await?;
    tx.commit().await?;
    Ok(changed)
}

/// Puts a registered person without a team into `team_id`.
async fn enlist(tx: &impl Sql, actor: &Actor, id: Uuid, team_id: Uuid, role: &str) -> Result<()> {
    tx.run(
        "INSERT INTO team_members (id, team_id, user_id, role) VALUES (gen_random_uuid(), $1, $2, $3)",
        &[&team_id, &actor.id, &role],
    )
    .await?;
    tx.run(
        "UPDATE competition_participants SET team_id = $3 WHERE competition_id = $1 AND user_id = $2",
        &[&id, &actor.id, &team_id],
    )
    .await?;
    Ok(())
}

async fn ensure_free(tx: &impl Sql, actor: &Actor, id: Uuid, purpose: &str) -> Result<()> {
    let team: Vec<Option<Uuid>> = tx
        .column(
            "SELECT team_id FROM competition_participants WHERE competition_id = $1 AND user_id = $2",
            &[&id, &actor.id],
        )
        .await?;
    match team.first() {
        None => Err(Error::conflict(format!("Register for the competition before {purpose} a team."))),
        Some(Some(_)) => Err(Error::conflict("You are already on a team in this competition.")),
        Some(None) => Ok(()),
    }
}

fn ensure_teams_open(competition: &CompetitionSummary) -> Result<()> {
    rules::ensure_team_phase_open(&competition.status)?;
    if competition.allow_teams { Ok(()) } else { Err(Error::conflict("Teams are not enabled for this competition.")) }
}

pub async fn create_team(db: &Db, actor: &Actor, id: Uuid, name: &str) -> Result<CompetitionOut> {
    let mut client = db.get().await?;
    let tx = client.transaction().await?;
    let competition = lock(&tx, id).await?;
    ensure_teams_open(&competition)?;
    ensure_free(&tx, actor, id, "creating").await?;
    let name = name.trim();
    let team_id = tx
        .scalar(
            "INSERT INTO teams (id, competition_id, name, created_by) VALUES (gen_random_uuid(), $1, $2, $3) RETURNING id",
            &[&id, &name, &actor.id],
        )
        .await?;
    enlist(&tx, actor, id, team_id, "captain").await?;
    actor.audit(&tx, "team.create", name, Some(json!({"competition": competition.slug}))).await?;
    let changed = view(&tx, id, Some(actor.id), false).await?;
    tx.commit().await?;
    Ok(changed)
}

pub async fn join_team(db: &Db, actor: &Actor, id: Uuid, team_id: Uuid) -> Result<CompetitionOut> {
    let mut client = db.get().await?;
    let tx = client.transaction().await?;
    let competition = lock(&tx, id).await?;
    ensure_teams_open(&competition)?;
    let (name, members): (String, i64) = tx
        .opt(
            "SELECT name, (SELECT count(*) FROM team_members WHERE team_id = $1) FROM teams
             WHERE id = $1 AND competition_id = $2",
            &[&team_id, &id],
        )
        .await?
        .ok_or_else(|| Error::not_found("Team not found"))?;
    ensure_free(&tx, actor, id, "joining").await?;
    if members >= i64::from(competition.max_team_size) {
        return Err(Error::conflict(format!("Team is full (max {}).", competition.max_team_size)));
    }
    enlist(&tx, actor, id, team_id, "member").await?;
    actor.audit(&tx, "team.join", &name, Some(json!({"competition": competition.slug}))).await?;
    let changed = view(&tx, id, Some(actor.id), false).await?;
    tx.commit().await?;
    Ok(changed)
}

pub async fn freeze(db: &Db, actor: &Actor, id: Uuid, frozen: bool) -> Result<CompetitionOut> {
    let mut client = db.get().await?;
    let tx = client.transaction().await?;
    let competition = lock(&tx, id).await?;
    tx.run(
        "UPDATE competitions SET freeze_leaderboard = $2, frozen_at = CASE WHEN $2 THEN now() END, updated_at = now()
         WHERE id = $1",
        &[&id, &frozen],
    )
    .await?;
    let event = if frozen { "competition.freeze" } else { "competition.unfreeze" };
    actor.audit(&tx, event, &competition.slug, None).await?;
    let changed = view(&tx, id, Some(actor.id), false).await?;
    tx.commit().await?;
    Ok(changed)
}

/// Solves that count: by participants, on the competition's challenges, between the start and the
/// end. A frozen scoreboard stops at the freeze.
const SCORED: &str = "
    FROM competitions k
    JOIN competition_participants p ON p.competition_id = k.id
    JOIN competition_challenges l ON l.competition_id = k.id
    JOIN submissions s ON s.user_id = p.user_id AND s.challenge_id = l.challenge_id AND s.is_correct
     AND (k.start_at IS NULL OR s.created_at >= k.start_at)
     AND (k.end_at IS NULL OR s.created_at <= k.end_at)
     AND (NOT k.freeze_leaderboard OR k.frozen_at IS NULL OR s.created_at <= k.frozen_at)";

/// Scored solves of the competitions selected by `filter`, with the challenge slug.
async fn scored(
    client: &impl Sql,
    filter: &str,
    param: &(dyn ToSql + Sync),
) -> Result<HashMap<Uuid, Vec<(Solve, String)>>> {
    let sql = format!(
        "SELECT k.id, s.user_id, u.display_name, t.id, t.name,
                CASE WHEN k.scoring_mode = 'override' AND l.points IS NOT NULL
                     THEN l.points::bigint
                     ELSE s.earned_points::bigint
                END,
                s.created_at, c.slug
         {SCORED}
         JOIN challenges c ON c.id = s.challenge_id JOIN users u ON u.id = s.user_id
         LEFT JOIN teams t ON t.id = p.team_id WHERE {filter} ORDER BY s.created_at"
    );
    let statement = client.prepare_cached(&sql).await?;
    let mut solves: HashMap<Uuid, Vec<(Solve, String)>> = HashMap::new();
    for row in client.query(&statement, &[param]).await? {
        let team: Option<Uuid> = row.try_get(3)?;
        let solve = Solve {
            user_id: row.try_get(1)?,
            display_name: row.try_get(2)?,
            team: match team {
                Some(id) => Some((id, row.try_get(4)?)),
                None => None,
            },
            points: row.try_get(5)?,
            solved_at: row.try_get(6)?,
        };
        solves.entry(row.try_get(0)?).or_default().push((solve, row.try_get(7)?));
    }
    Ok(solves)
}

fn standings(solves: &[(Solve, String)]) -> Vec<CompetitionLeaderboardEntry> {
    rules::standings(&solves.iter().map(|(solve, _)| solve.clone()).collect::<Vec<_>>())
}

pub async fn leaderboard(db: &Db, id: Uuid, limit: usize, include_drafts: bool) -> Result<CompetitionLeaderboardOut> {
    let client = db.get().await?;
    let competition = summary(&client, id).await?;
    if !include_drafts && competition.status == "draft" {
        return Err(not_found());
    }
    let solves = scored(&client, "k.id = $1", &id).await?.remove(&id).unwrap_or_default();
    let mut items = standings(&solves);
    items.truncate(limit);
    Ok(CompetitionLeaderboardOut { items })
}

pub async fn results(db: &Db, id: Uuid) -> Result<CompetitionResultsOut> {
    let client = db.get().await?;
    let competition = summary(&client, id).await?;
    let solves = scored(&client, "k.id = $1", &id).await?.remove(&id).unwrap_or_default();
    let mut slugs: HashMap<Uuid, BTreeSet<String>> = HashMap::new();
    let entries = standings(&solves);
    for (solve, slug) in solves {
        slugs.entry(solve.team.map_or(solve.user_id, |team| team.0)).or_default().insert(slug);
    }
    Ok(CompetitionResultsOut {
        competition_id: id,
        slug: competition.slug,
        title: competition.title,
        status: competition.status,
        entries: entries
            .into_iter()
            .map(|entry| CompetitionResultsEntry {
                rank: entry.rank,
                entity_type: entry.entity_type,
                solved_slugs: slugs.remove(&entry.entity_id).unwrap_or_default().into_iter().collect(),
                entity_id: entry.entity_id,
                display_name: entry.display_name,
                points: entry.points,
                solved_count: entry.solved_count,
            })
            .collect(),
    })
}

/// The rank this person, or their team, reached in each finished competition.
pub(crate) async fn finishes(client: &impl Sql, user_id: Uuid) -> Result<Vec<(String, usize)>> {
    const MINE: &str = "k.status = 'finished' AND EXISTS (
        SELECT 1 FROM competition_participants me WHERE me.competition_id = k.id AND me.user_id = $1)";
    let mut finishes = Vec::new();
    let solves = scored(client, MINE, &user_id).await?;
    let names: Vec<(Uuid, String)> = client
        .rows(&format!("SELECT k.id, k.slug FROM competitions k WHERE {MINE} ORDER BY k.created_at, k.id"), &[&user_id])
        .await?;
    for (id, slug) in names {
        let Some(solves) = solves.get(&id) else { continue };
        let team: Option<Uuid> = client
            .scalar(
                "SELECT team_id FROM competition_participants WHERE competition_id = $1 AND user_id = $2",
                &[&id, &user_id],
            )
            .await?;
        let entity = team.unwrap_or(user_id);
        if let Some(entry) = standings(solves).iter().find(|entry| entry.entity_id == entity) {
            finishes.push((slug, entry.rank as usize));
        }
    }
    Ok(finishes)
}

pub async fn analytics(db: &Db, id: Uuid) -> Result<CompetitionAnalyticsOut> {
    let client = db.get().await?;
    let competition = summary(&client, id).await?;
    // Organizers see every solve in the time window, also after a freeze.
    let rows: Vec<(Uuid, String, String, i64, Option<f64>)> = client
        .rows(
            "SELECT c.id, c.slug, c.title, count(p.user_id),
                    extract(epoch FROM min(s.created_at) FILTER (WHERE p.user_id IS NOT NULL) - k.start_at)::float8
             FROM competitions k JOIN competition_challenges l ON l.competition_id = k.id
             JOIN challenges c ON c.id = l.challenge_id
             LEFT JOIN submissions s ON s.challenge_id = c.id AND s.is_correct
               AND (k.start_at IS NULL OR s.created_at >= k.start_at)
               AND (k.end_at IS NULL OR s.created_at <= k.end_at)
             LEFT JOIN competition_participants p ON p.competition_id = k.id AND p.user_id = s.user_id
             WHERE k.id = $1 GROUP BY c.id, k.start_at, l.position ORDER BY l.position, c.slug",
            &[&id],
        )
        .await?;
    let per_challenge: Vec<_> = rows
        .into_iter()
        .map(|(challenge_id, slug, title, solves, seconds)| CompetitionChallengeStats {
            challenge_id,
            slug,
            title,
            solves,
            solve_rate: num::ratio(solves, competition.participant_count, 4),
            time_to_first_solve_seconds: seconds,
        })
        .collect();
    let solves = scored(&client, "k.id = $1", &id).await?.remove(&id).unwrap_or_default();
    let points: Vec<i64> = standings(&solves).iter().map(|entry| entry.points).collect();
    Ok(CompetitionAnalyticsOut {
        competition_id: id,
        slug: competition.slug,
        title: competition.title,
        status: competition.status,
        participant_count: competition.participant_count,
        total_solves: per_challenge.iter().map(|c| c.solves).sum(),
        per_challenge,
        score_distribution: rules::distribution(&points),
    })
}
