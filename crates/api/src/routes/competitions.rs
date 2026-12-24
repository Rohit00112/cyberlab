use crate::auth::{Can, User, to};
use crate::error::Answer;
use crate::extract::{Json, Path, Query};
use crate::state::App;
use axum::extract::State;
use axum::http::StatusCode;
use cyberlab_domain::competitions::{
    CompetitionChallengeAdd, CompetitionCreate, CompetitionTransitionIn, CompetitionUpdate, TeamCreateIn,
};
use cyberlab_domain::{Permission, Validate};
use cyberlab_store::competitions::{
    self, CompetitionAnalyticsOut, CompetitionLeaderboardOut, CompetitionOut, CompetitionResultsOut, CompetitionSummary,
};
use serde::Deserialize;
use utoipa::IntoParams;
use utoipa_axum::{router::OpenApiRouter, routes};
use uuid::Uuid;

pub fn routes() -> OpenApiRouter<App> {
    OpenApiRouter::new()
        .routes(routes!(list_competitions, create_competition))
        .routes(routes!(get_competition, update_competition))
        .routes(routes!(transition_competition))
        .routes(routes!(add_challenge))
        .routes(routes!(remove_challenge))
        .routes(routes!(register))
        .routes(routes!(unregister))
        .routes(routes!(create_team))
        .routes(routes!(join_team))
        .routes(routes!(competition_leaderboard))
        .routes(routes!(freeze_leaderboard))
        .routes(routes!(unfreeze_leaderboard))
        .routes(routes!(competition_results))
        .routes(routes!(competition_analytics))
}

#[derive(Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
struct StatusQuery {
    status_filter: Option<String>,
}
impl Validate for StatusQuery {}

type Shown = Answer<Json<CompetitionOut>>;

fn can_see_drafts(reader: Option<&User>) -> bool {
    reader.is_some_and(|u| u.actor.can(Permission::CompetitionManage) || u.actor.can(Permission::CompetitionCreate))
}

#[utoipa::path(get, path = "/competitions", tag = "competitions", security((), ("bearer" = [])), params(StatusQuery), responses((status = 200, body = [CompetitionSummary])))]
async fn list_competitions(
    reader: Option<User>,
    State(app): State<App>,
    Query(q): Query<StatusQuery>,
) -> Answer<Json<Vec<CompetitionSummary>>> {
    Ok(Json(competitions::list(&app.db, q.status_filter.as_deref(), can_see_drafts(reader.as_ref())).await?))
}

#[utoipa::path(post, path = "/competitions", tag = "competitions", responses((status = 201, body = CompetitionOut)))]
async fn create_competition(
    user: Can<to::CompetitionCreate>,
    State(app): State<App>,
    Json(data): Json<CompetitionCreate>,
) -> Answer<(StatusCode, Json<CompetitionOut>)> {
    Ok((StatusCode::CREATED, Json(competitions::create(&app.db, &user, data).await?)))
}

#[utoipa::path(get, path = "/competitions/{competition_id}", tag = "competitions", security((), ("bearer" = [])), responses((status = 200, body = CompetitionOut), (status = 404)))]
async fn get_competition(reader: Option<User>, State(app): State<App>, Path(competition_id): Path<Uuid>) -> Shown {
    let drafts = can_see_drafts(reader.as_ref());
    Ok(Json(competitions::get(&app.db, competition_id, reader.map(|user| user.actor.id), drafts).await?))
}

#[utoipa::path(patch, path = "/competitions/{competition_id}", tag = "competitions", responses((status = 200, body = CompetitionOut), (status = 404), (status = 409)))]
async fn update_competition(
    user: Can<to::CompetitionManage>,
    State(app): State<App>,
    Path(competition_id): Path<Uuid>,
    Json(data): Json<CompetitionUpdate>,
) -> Shown {
    Ok(Json(competitions::update(&app.db, &user, competition_id, data).await?))
}

/// Moves the competition to its next phase.
#[utoipa::path(post, path = "/competitions/{competition_id}/transition", tag = "competitions", responses((status = 200, body = CompetitionOut), (status = 404), (status = 409)))]
async fn transition_competition(
    user: Can<to::CompetitionManage>,
    State(app): State<App>,
    Path(competition_id): Path<Uuid>,
    Json(data): Json<CompetitionTransitionIn>,
) -> Shown {
    Ok(Json(competitions::transition(&app.db, &user, competition_id, data.action).await?))
}

#[utoipa::path(post, path = "/competitions/{competition_id}/challenges", tag = "competitions", responses((status = 200, body = CompetitionOut), (status = 404), (status = 409)))]
async fn add_challenge(
    user: Can<to::CompetitionManage>,
    State(app): State<App>,
    Path(competition_id): Path<Uuid>,
    Json(data): Json<CompetitionChallengeAdd>,
) -> Shown {
    Ok(Json(competitions::add_challenge(&app.db, &user, competition_id, &data).await?))
}

#[utoipa::path(delete, path = "/competitions/{competition_id}/challenges/{challenge_id}", tag = "competitions", responses((status = 200, body = CompetitionOut), (status = 404), (status = 409)))]
async fn remove_challenge(
    user: Can<to::CompetitionManage>,
    State(app): State<App>,
    Path((competition_id, challenge_id)): Path<(Uuid, Uuid)>,
) -> Shown {
    Ok(Json(competitions::remove_challenge(&app.db, &user, competition_id, challenge_id).await?))
}

#[utoipa::path(post, path = "/competitions/{competition_id}/register", tag = "competitions", responses((status = 200, body = CompetitionOut), (status = 404), (status = 409)))]
async fn register(user: Can<to::ChallengeAttempt>, State(app): State<App>, Path(competition_id): Path<Uuid>) -> Shown {
    Ok(Json(competitions::register(&app.db, &user, competition_id).await?))
}

#[utoipa::path(post, path = "/competitions/{competition_id}/unregister", tag = "competitions", responses((status = 200, body = CompetitionOut), (status = 404), (status = 409)))]
async fn unregister(
    user: Can<to::ChallengeAttempt>,
    State(app): State<App>,
    Path(competition_id): Path<Uuid>,
) -> Shown {
    Ok(Json(competitions::unregister(&app.db, &user, competition_id).await?))
}

#[utoipa::path(post, path = "/competitions/{competition_id}/teams", tag = "competitions", responses((status = 200, body = CompetitionOut), (status = 404), (status = 409)))]
async fn create_team(
    user: Can<to::ChallengeAttempt>,
    State(app): State<App>,
    Path(competition_id): Path<Uuid>,
    Json(data): Json<TeamCreateIn>,
) -> Shown {
    Ok(Json(competitions::create_team(&app.db, &user, competition_id, &data.name).await?))
}

#[utoipa::path(post, path = "/competitions/{competition_id}/teams/{team_id}/join", tag = "competitions", responses((status = 200, body = CompetitionOut), (status = 404), (status = 409)))]
async fn join_team(
    user: Can<to::ChallengeAttempt>,
    State(app): State<App>,
    Path((competition_id, team_id)): Path<(Uuid, Uuid)>,
) -> Shown {
    Ok(Json(competitions::join_team(&app.db, &user, competition_id, team_id).await?))
}

#[utoipa::path(get, path = "/competitions/{competition_id}/leaderboard", tag = "competitions", security((), ("bearer" = [])), responses((status = 200, body = CompetitionLeaderboardOut), (status = 404)))]
async fn competition_leaderboard(
    reader: Option<User>,
    State(app): State<App>,
    Path(competition_id): Path<Uuid>,
) -> Answer<Json<CompetitionLeaderboardOut>> {
    Ok(Json(competitions::leaderboard(&app.db, competition_id, 50, can_see_drafts(reader.as_ref())).await?))
}

#[utoipa::path(post, path = "/competitions/{competition_id}/freeze", tag = "competitions", responses((status = 200, body = CompetitionOut), (status = 404)))]
async fn freeze_leaderboard(
    user: Can<to::CompetitionManage>,
    State(app): State<App>,
    Path(competition_id): Path<Uuid>,
) -> Shown {
    Ok(Json(competitions::freeze(&app.db, &user, competition_id, true).await?))
}

#[utoipa::path(post, path = "/competitions/{competition_id}/unfreeze", tag = "competitions", responses((status = 200, body = CompetitionOut), (status = 404)))]
async fn unfreeze_leaderboard(
    user: Can<to::CompetitionManage>,
    State(app): State<App>,
    Path(competition_id): Path<Uuid>,
) -> Shown {
    Ok(Json(competitions::freeze(&app.db, &user, competition_id, false).await?))
}

#[utoipa::path(get, path = "/competitions/{competition_id}/results", tag = "competitions", responses((status = 200, body = CompetitionResultsOut), (status = 404)))]
async fn competition_results(
    _: Can<to::CompetitionManage>,
    State(app): State<App>,
    Path(competition_id): Path<Uuid>,
) -> Answer<Json<CompetitionResultsOut>> {
    Ok(Json(competitions::results(&app.db, competition_id).await?))
}

#[utoipa::path(get, path = "/competitions/{competition_id}/analytics", tag = "competitions", responses((status = 200, body = CompetitionAnalyticsOut), (status = 404)))]
async fn competition_analytics(
    _: Can<to::AnalyticsView>,
    State(app): State<App>,
    Path(competition_id): Path<Uuid>,
) -> Answer<Json<CompetitionAnalyticsOut>> {
    Ok(Json(competitions::analytics(&app.db, competition_id).await?))
}
