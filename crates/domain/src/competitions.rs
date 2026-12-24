//! Competition inputs, phases and scoreboard.
use crate::error::{Error, Result};
use crate::validate::{Validate, Violations, nullable, optional};
use chrono::{DateTime, TimeDelta, Utc};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use utoipa::ToSchema;
use uuid::Uuid;

pub const SCORING_MODES: [&str; 2] = ["standard", "override"];

#[derive(Debug, Deserialize, ToSchema)]
pub struct CompetitionCreate {
    #[schema(min_length = 1, max_length = 200)]
    pub title: String,
    pub description: Option<String>,
    pub rules: Option<String>,
    pub start_at: Option<DateTime<Utc>>,
    pub end_at: Option<DateTime<Utc>>,
    pub registration_ends_at: Option<DateTime<Utc>>,
    #[serde(default)]
    pub allow_teams: bool,
    #[serde(default = "four")]
    #[schema(minimum = 1, maximum = 10)]
    pub max_team_size: i32,
    #[serde(default = "standard")]
    pub scoring_mode: String,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct CompetitionUpdate {
    #[schema(min_length = 1, max_length = 200)]
    pub title: Option<String>,
    #[serde(default, deserialize_with = "nullable")]
    pub description: Option<Option<String>>,
    #[serde(default, deserialize_with = "nullable")]
    pub rules: Option<Option<String>>,
    #[serde(default, deserialize_with = "nullable")]
    pub start_at: Option<Option<DateTime<Utc>>>,
    #[serde(default, deserialize_with = "nullable")]
    pub end_at: Option<Option<DateTime<Utc>>>,
    #[serde(default, deserialize_with = "nullable")]
    pub registration_ends_at: Option<Option<DateTime<Utc>>>,
    pub allow_teams: Option<bool>,
    #[schema(minimum = 1, maximum = 10)]
    pub max_team_size: Option<i32>,
    pub scoring_mode: Option<String>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct CompetitionChallengeAdd {
    pub challenge_id: Uuid,
    /// Used only when the scoring mode is `override`.
    #[schema(minimum = 0)]
    pub points: Option<i32>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct CompetitionTransitionIn {
    pub action: Action,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct TeamCreateIn {
    #[schema(min_length = 2, max_length = 120)]
    pub name: String,
}

fn four() -> i32 {
    4
}
fn standard() -> String {
    "standard".into()
}

impl Validate for CompetitionCreate {
    fn validate(&self, v: &mut Violations) {
        v.length("title", &self.title, 1..=200);
        v.number("max_team_size", &self.max_team_size, 1..=10);
        v.one_of("scoring_mode", &self.scoring_mode, &SCORING_MODES);
    }
}
impl Validate for CompetitionUpdate {
    fn validate(&self, v: &mut Violations) {
        optional(&self.title, |x| v.length("title", x, 1..=200));
        optional(&self.max_team_size.map(Box::new), |x| v.number("max_team_size", x, 1..=10));
        optional(&self.scoring_mode, |x| v.one_of("scoring_mode", x, &SCORING_MODES));
    }
}
impl Validate for CompetitionChallengeAdd {
    fn validate(&self, v: &mut Violations) {
        optional(&self.points.map(Box::new), |x| v.number("points", x, 0..=1_000_000));
    }
}
impl Validate for CompetitionTransitionIn {}
impl Validate for TeamCreateIn {
    fn validate(&self, v: &mut Violations) {
        v.length("name", self.name.trim(), 2..=120);
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum Action {
    StartRegistration,
    Schedule,
    Start,
    Finish,
    Archive,
}

impl Action {
    pub fn name(self) -> &'static str {
        match self {
            Self::StartRegistration => "start_registration",
            Self::Schedule => "schedule",
            Self::Start => "start",
            Self::Finish => "finish",
            Self::Archive => "archive",
        }
    }

    fn step(self) -> (&'static str, &'static str) {
        match self {
            Self::StartRegistration => ("draft", "registration"),
            Self::Schedule => ("registration", "scheduled"),
            Self::Start => ("scheduled", "live"),
            Self::Finish => ("live", "finished"),
            Self::Archive => ("finished", "archived"),
        }
    }
}

/// The phase that follows `current` when an organizer takes `action`.
pub fn transition(
    current: &str,
    action: Action,
    start_at: Option<DateTime<Utc>>,
    end_at: Option<DateTime<Utc>>,
    now: DateTime<Utc>,
) -> Result<&'static str> {
    let (from, to) = action.step();
    if current != from {
        let name = action.name();
        return Err(Error::conflict(format!("Cannot {name}: competition is '{current}', expected '{from}'.")));
    }
    if action == Action::Schedule && (start_at.is_none() || end_at.is_none()) {
        return Err(Error::bad_request("Set start_at and end_at before scheduling."));
    }
    if action == Action::Start && start_at.is_some_and(|start| start > now + TimeDelta::minutes(5)) {
        return Err(Error::conflict("Competition cannot start before its scheduled start time."));
    }
    Ok(to)
}

pub fn check_schedule(start_at: Option<DateTime<Utc>>, end_at: Option<DateTime<Utc>>) -> Result<()> {
    match (start_at, end_at) {
        (Some(start), Some(end)) if start >= end => Err(Error::bad_request("start_at must be before end_at")),
        _ => Ok(()),
    }
}

pub fn ensure_fields_editable(status: &str) -> Result<()> {
    match status {
        "draft" | "registration" | "scheduled" => Ok(()),
        _ => Err(Error::conflict("Competition is already live or finished — fields are locked.")),
    }
}

pub fn ensure_challenges_editable(status: &str) -> Result<()> {
    match status {
        "draft" | "registration" => Ok(()),
        _ => Err(Error::conflict("Challenge set is locked once competition leaves registration.")),
    }
}

pub fn ensure_registration_open(
    status: &str,
    registration_ends_at: Option<DateTime<Utc>>,
    now: DateTime<Utc>,
) -> Result<()> {
    match status {
        "registration" | "scheduled" => {}
        _ => return Err(Error::conflict(format!("Registration is not open (status '{status}')."))),
    }
    if registration_ends_at.is_some_and(|ends| now > ends) {
        return Err(Error::conflict("Registration has closed."));
    }
    Ok(())
}

/// Teams may be created or joined while registration is open or the competition is scheduled.
pub fn ensure_team_phase_open(status: &str) -> Result<()> {
    match status {
        "registration" | "scheduled" => Ok(()),
        _ => Err(Error::conflict(format!("Registration is not open (status '{status}')."))),
    }
}

/// Rules become visible once the schedule is fixed.
pub fn shows_rules(status: &str) -> bool {
    matches!(status, "scheduled" | "live" | "finished" | "archived")
}

#[derive(Debug, Clone, PartialEq, Serialize, ToSchema)]
pub struct CompetitionLeaderboardEntry {
    pub rank: i64,
    /// `user` or `team`.
    pub entity_type: &'static str,
    pub entity_id: Uuid,
    pub display_name: String,
    pub points: i64,
    pub solved_count: i64,
    pub last_solve_at: Option<DateTime<Utc>>,
}

/// One scored solve, already limited to the competition's challenges, participants and time window.
#[derive(Debug, Clone)]
pub struct Solve {
    pub user_id: Uuid,
    pub display_name: Option<String>,
    pub team: Option<(Uuid, String)>,
    pub points: i64,
    pub solved_at: DateTime<Utc>,
}

/// Team members score for their team. Equal points are ordered by the earlier last solve.
pub fn standings(solves: &[Solve]) -> Vec<CompetitionLeaderboardEntry> {
    let mut entries: HashMap<Uuid, CompetitionLeaderboardEntry> = HashMap::new();
    for solve in solves {
        let (entity_type, entity_id, name) = match &solve.team {
            Some((id, name)) => ("team", *id, name.clone()),
            None => ("user", solve.user_id, solve.display_name.clone().unwrap_or_else(|| "Anonymous".into())),
        };
        let entry = entries.entry(entity_id).or_insert_with(|| CompetitionLeaderboardEntry {
            rank: 0,
            entity_type,
            entity_id,
            display_name: name,
            points: 0,
            solved_count: 0,
            last_solve_at: None,
        });
        entry.points += solve.points;
        entry.solved_count += 1;
        entry.last_solve_at = entry.last_solve_at.max(Some(solve.solved_at));
    }
    let mut ranked: Vec<_> = entries.into_values().collect();
    ranked.sort_by_key(|e| (-e.points, e.last_solve_at, e.entity_id));
    for (index, entry) in ranked.iter_mut().enumerate() {
        entry.rank = index as i64 + 1;
    }
    ranked
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, ToSchema)]
pub struct ScoreBucket {
    pub bucket: i64,
    pub count: i64,
}

/// Groups scores into about ten equal ranges.
pub fn distribution(points: &[i64]) -> Vec<ScoreBucket> {
    let size = (points.iter().max().copied().unwrap_or(0) / 10).max(1);
    let mut buckets = std::collections::BTreeMap::new();
    for value in points {
        *buckets.entry(value / size * size).or_insert(0) += 1;
    }
    buckets.into_iter().map(|(bucket, count)| ScoreBucket { bucket, count }).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Kind;

    fn at(minute: i64) -> DateTime<Utc> {
        DateTime::from_timestamp(1_800_000_000 + minute * 60, 0).unwrap_or_default()
    }

    #[test]
    fn phases_follow_one_order() {
        let ok = |current, action| transition(current, action, Some(at(0)), Some(at(60)), at(0)).ok();
        assert_eq!(ok("draft", Action::StartRegistration), Some("registration"));
        assert_eq!(ok("registration", Action::Schedule), Some("scheduled"));
        assert_eq!(ok("scheduled", Action::Start), Some("live"));
        assert_eq!(ok("live", Action::Finish), Some("finished"));
        assert_eq!(ok("finished", Action::Archive), Some("archived"));
        assert_eq!(ok("draft", Action::Start), None);
        assert_eq!(ok("archived", Action::Archive), None);
    }

    #[test]
    fn schedule_and_start_need_times() {
        let kind = |r: Result<&'static str>| r.err().map(|e| e.kind);
        let schedule = transition("registration", Action::Schedule, Some(at(0)), None, at(0));
        assert_eq!(kind(schedule), Some(Kind::BadRequest));
        let early = |now| transition("scheduled", Action::Start, Some(at(10)), None, now);
        assert_eq!(kind(early(at(4))), Some(Kind::Conflict));
        assert_eq!(kind(early(at(5))), None);
        assert!(check_schedule(Some(at(1)), Some(at(1))).is_err());
        assert!(check_schedule(Some(at(1)), None).is_ok());
    }

    #[test]
    fn locks_depend_on_the_phase() {
        assert!(ensure_challenges_editable("scheduled").is_err());
        assert!(ensure_fields_editable("scheduled").is_ok());
        assert!(ensure_fields_editable("live").is_err());
        assert!(ensure_registration_open("draft", None, at(0)).is_err());
        assert!(ensure_registration_open("registration", Some(at(10)), at(10)).is_ok());
        assert!(ensure_registration_open("registration", Some(at(10)), at(11)).is_err());
        assert!(ensure_team_phase_open("scheduled").is_ok());
        assert!(ensure_team_phase_open("live").is_err());
        assert!(!shows_rules("registration") && shows_rules("live"));
    }

    #[test]
    fn teams_pool_points_and_the_earlier_solve_wins_a_tie() {
        let team = Uuid::from_u128(100);
        let solve = |user, in_team: bool, points, minute| Solve {
            user_id: Uuid::from_u128(user),
            display_name: (user != 3).then(|| format!("user {user}")),
            team: in_team.then(|| (team, "Blue".into())),
            points,
            solved_at: at(minute),
        };
        let board = standings(&[solve(1, true, 100, 1), solve(2, true, 50, 9), solve(3, false, 150, 5)]);
        let summary: Vec<_> = board.iter().map(|e| (e.rank, e.display_name.as_str(), e.points)).collect();
        assert_eq!(summary, [(1, "Anonymous", 150), (2, "Blue", 150)]);
        assert!(standings(&[]).is_empty());
    }

    #[test]
    fn distribution_groups_scores() {
        let buckets: Vec<_> = distribution(&[0, 5, 95, 100, 100]).iter().map(|b| (b.bucket, b.count)).collect();
        assert_eq!(buckets, [(0, 2), (90, 1), (100, 2)]);
        assert!(distribution(&[]).is_empty());
    }
}
