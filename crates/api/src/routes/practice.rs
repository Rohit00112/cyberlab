//! Challenges, submissions, hints, skills, badges and suggestions.
use super::Page;
use crate::auth::{Can, to};
use crate::error::Answer;
use crate::extract::{Json, Path, Query};
use crate::state::App;
use axum::extract::State;
use axum::http::StatusCode;
use cyberlab_domain::badges::{BadgeCreate, BadgeUpdate};
use cyberlab_domain::challenges::{ChallengeCreate, ChallengeResetIn, ChallengeUpdate, FlagSubmit};
use cyberlab_domain::skills::{SkillCreate, SkillUpdate};
use cyberlab_domain::{Validate, Violations};
use cyberlab_store::badges::{self, BadgeEarned, BadgeOut};
use cyberlab_store::challenges::{self, ChallengeOut, Filter};
use cyberlab_store::recommendations::{self, ChallengeRecommendationOut};
use cyberlab_store::skills::{
    self, ChallengeDifficultyOut, SkillAggregate, SkillOut, SkillProfileOut, StudentAnalyticsOut,
};
use cyberlab_store::submissions::{
    self, AnalyticsSummary, ChallengeResetOut, ChallengeSubmissionStatus, FlagSubmitResult, HintRevealOut,
    LeaderboardEntry, SubmissionOut, SubmissionReviewOut,
};
use cyberlab_store::users::UserStats;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use utoipa::{IntoParams, ToSchema};
use utoipa_axum::{router::OpenApiRouter, routes};
use uuid::Uuid;

pub fn routes() -> OpenApiRouter<App> {
    OpenApiRouter::new()
        .routes(routes!(list_challenges, create_challenge))
        .routes(routes!(get_challenge, update_challenge, delete_challenge))
        .routes(routes!(publish_challenge))
        .routes(routes!(reset_my_challenge))
        .routes(routes!(admin_reset_challenge))
        .routes(routes!(submit_flag))
        .routes(routes!(reveal_hint))
        .routes(routes!(my_submissions))
        .routes(routes!(my_status))
        .routes(routes!(my_stats))
        .routes(routes!(review_submissions))
        .routes(routes!(analytics_summary))
        .routes(routes!(leaderboard))
        .routes(routes!(list_skills))
        .routes(routes!(my_skills))
        .routes(routes!(admin_list_skills, create_skill))
        .routes(routes!(update_skill))
        .routes(routes!(skill_analytics))
        .routes(routes!(student_analytics))
        .routes(routes!(challenge_difficulty))
        .routes(routes!(list_badges))
        .routes(routes!(my_badges))
        .routes(routes!(admin_list_badges, create_badge))
        .routes(routes!(update_badge, delete_badge))
        .routes(routes!(suggest_challenges))
        .routes(routes!(suggestion_status))
}

#[derive(Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
struct ChallengeQuery {
    #[param(max_length = 32)]
    category: Option<String>,
    #[param(max_length = 16)]
    difficulty: Option<String>,
    /// `draft`, `published` or `archived`. Only editors can see more than published challenges.
    status: Option<String>,
    #[param(minimum = 1, maximum = 200, default = 100)]
    limit: Option<i64>,
    #[param(minimum = 0, default = 0)]
    offset: Option<i64>,
}
impl Validate for ChallengeQuery {
    fn validate(&self, v: &mut Violations) {
        self.category.as_ref().inspect(|text| v.length("category", text, 0..=32));
        self.difficulty.as_ref().inspect(|text| v.length("difficulty", text, 0..=16));
        self.status.as_ref().inspect(|status| v.one_of("status", status, &["draft", "published", "archived"]));
        super::check_page(v, self.limit, self.offset);
    }
}

#[utoipa::path(get, path = "/challenges", tag = "challenges", params(ChallengeQuery), responses((status = 200, body = [ChallengeOut])))]
async fn list_challenges(
    user: Can<to::ChallengeView>,
    State(app): State<App>,
    Query(q): Query<ChallengeQuery>,
) -> Answer<Json<Vec<ChallengeOut>>> {
    let filter = Filter {
        category: q.category.as_deref(),
        difficulty: q.difficulty.as_deref(),
        status: q.status.as_deref(),
        limit: q.limit.unwrap_or(100),
        offset: q.offset.unwrap_or(0),
    };
    Ok(Json(challenges::list(&app.db, &user, &filter).await?))
}

#[utoipa::path(post, path = "/challenges", tag = "challenges", responses((status = 201, body = ChallengeOut)))]
async fn create_challenge(
    user: Can<to::ChallengeCreate>,
    State(app): State<App>,
    Json(data): Json<ChallengeCreate>,
) -> Answer<(StatusCode, Json<ChallengeOut>)> {
    Ok((StatusCode::CREATED, Json(challenges::create(&app.db, &user, data).await?)))
}

#[utoipa::path(get, path = "/challenges/{challenge_id}", tag = "challenges", responses((status = 200, body = ChallengeOut), (status = 404)))]
async fn get_challenge(
    user: Can<to::ChallengeView>,
    State(app): State<App>,
    Path(challenge_id): Path<Uuid>,
) -> Answer<Json<ChallengeOut>> {
    Ok(Json(challenges::get(&app.db, &user, challenge_id).await?))
}

#[utoipa::path(patch, path = "/challenges/{challenge_id}", tag = "challenges", responses((status = 200, body = ChallengeOut), (status = 404)))]
async fn update_challenge(
    user: Can<to::ChallengeEdit>,
    State(app): State<App>,
    Path(challenge_id): Path<Uuid>,
    Json(data): Json<ChallengeUpdate>,
) -> Answer<Json<ChallengeOut>> {
    Ok(Json(challenges::update(&app.db, &user, challenge_id, data).await?))
}

#[utoipa::path(delete, path = "/challenges/{challenge_id}", tag = "challenges", responses((status = 204), (status = 404)))]
async fn delete_challenge(
    user: Can<to::ChallengeEdit>,
    State(app): State<App>,
    Path(challenge_id): Path<Uuid>,
) -> Answer<StatusCode> {
    challenges::delete(&app.db, &user, challenge_id).await?;
    Ok(StatusCode::NO_CONTENT)
}

#[utoipa::path(post, path = "/challenges/{challenge_id}/publish", tag = "challenges", responses((status = 200, body = ChallengeOut), (status = 404)))]
async fn publish_challenge(
    user: Can<to::ChallengePublish>,
    State(app): State<App>,
    Path(challenge_id): Path<Uuid>,
) -> Answer<Json<ChallengeOut>> {
    Ok(Json(challenges::publish(&app.db, &user, challenge_id).await?))
}

/// Resets the caller's own solved challenge when an admin enabled `allow_reset` on it.
#[utoipa::path(post, path = "/challenges/{challenge_id}/reset", tag = "challenges", responses((status = 200, body = ChallengeResetOut), (status = 403), (status = 404), (status = 409), (status = 429)))]
async fn reset_my_challenge(
    user: Can<to::SubmissionCreate>,
    State(app): State<App>,
    Path(challenge_id): Path<Uuid>,
) -> Answer<Json<ChallengeResetOut>> {
    app.limiter.check(user.id, "challenges.reset", 10, 60).await?;
    let reset = submissions::reset_self(&app.db, &user, challenge_id).await?;
    app.labs.close_for_challenge(&user, challenge_id).await;
    Ok(Json(reset))
}

/// Resets one learner's or every learner's progress on a challenge, regardless of `allow_reset`.
#[utoipa::path(post, path = "/admin/challenges/{challenge_id}/reset", tag = "challenges", responses((status = 200, body = ChallengeResetOut), (status = 403), (status = 404)))]
async fn admin_reset_challenge(
    user: Can<to::ChallengeEdit>,
    State(app): State<App>,
    Path(challenge_id): Path<Uuid>,
    Json(data): Json<ChallengeResetIn>,
) -> Answer<Json<ChallengeResetOut>> {
    let reset = submissions::reset_admin(&app.db, &user, challenge_id, data.user_id).await?;
    if let Some(uid) = data.user_id {
        app.labs.close_for_user_challenge(&user, uid, challenge_id).await;
    } else {
        app.labs.close_all_for_challenge(&user, challenge_id).await;
    }
    Ok(Json(reset))
}

/// Checks a flag. At most 10 tries in a minute for each person.
#[utoipa::path(post, path = "/challenges/{challenge_id}/submissions", tag = "submissions", responses((status = 201, body = FlagSubmitResult), (status = 404), (status = 409), (status = 429)))]
async fn submit_flag(
    user: Can<to::SubmissionCreate>,
    State(app): State<App>,
    Path(challenge_id): Path<Uuid>,
    Json(data): Json<FlagSubmit>,
) -> Answer<(StatusCode, Json<FlagSubmitResult>)> {
    app.limiter.check(user.id, "submissions.submit", 10, 60).await?;
    let result = submissions::submit(&app.db, &user, challenge_id, &data).await?;
    if result.correct {
        app.labs.close_for_challenge(&user, challenge_id).await;
    }
    Ok((StatusCode::CREATED, Json(result)))
}

/// Reveals the next hint. Hints are numbered from 0 and opened in order.
#[utoipa::path(post, path = "/challenges/{challenge_id}/hints/{hint_index}/reveal", tag = "hints", responses((status = 201, body = HintRevealOut), (status = 404), (status = 429)))]
async fn reveal_hint(
    user: Can<to::ChallengeAttempt>,
    State(app): State<App>,
    Path((challenge_id, hint_index)): Path<(Uuid, i32)>,
) -> Answer<(StatusCode, Json<HintRevealOut>)> {
    app.limiter.check(user.id, "hints.reveal", 20, 60).await?;
    Ok((StatusCode::CREATED, Json(submissions::reveal_hint(&app.db, &user, challenge_id, hint_index).await?)))
}

#[derive(Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
struct RecentQuery {
    #[param(minimum = 1, maximum = 100, default = 20)]
    limit: Option<i64>,
}
impl Validate for RecentQuery {
    fn validate(&self, v: &mut Violations) {
        self.limit.inspect(|limit| v.number("limit", limit, 1..=100));
    }
}

#[utoipa::path(get, path = "/submissions/me", tag = "submissions", params(RecentQuery), responses((status = 200, body = [SubmissionOut])))]
async fn my_submissions(
    user: Can<to::ChallengeView>,
    State(app): State<App>,
    Query(q): Query<RecentQuery>,
) -> Answer<Json<Vec<SubmissionOut>>> {
    Ok(Json(submissions::mine(&app.db, user.id, q.limit.unwrap_or(20)).await?))
}

/// Solved and attempted challenges, by challenge ID.
#[utoipa::path(get, path = "/submissions/status", tag = "submissions", responses((status = 200, body = HashMap<Uuid, ChallengeSubmissionStatus>)))]
async fn my_status(
    user: Can<to::ChallengeView>,
    State(app): State<App>,
) -> Answer<Json<HashMap<Uuid, ChallengeSubmissionStatus>>> {
    Ok(Json(submissions::status(&app.db, user.id).await?))
}

#[utoipa::path(get, path = "/submissions/stats", tag = "submissions", responses((status = 200, body = UserStats)))]
async fn my_stats(user: Can<to::ChallengeView>, State(app): State<App>) -> Answer<Json<UserStats>> {
    Ok(Json(submissions::stats(&app.db, user.id).await?))
}

#[utoipa::path(get, path = "/submissions/review", tag = "submissions", params(Page), responses((status = 200, body = [SubmissionReviewOut])))]
async fn review_submissions(
    _: Can<to::SubmissionReview>,
    State(app): State<App>,
    Query(page): Query<Page>,
) -> Answer<Json<Vec<SubmissionReviewOut>>> {
    Ok(Json(submissions::review(&app.db, page.limit(), page.offset()).await?))
}

#[utoipa::path(get, path = "/analytics/summary", tag = "submissions", responses((status = 200, body = AnalyticsSummary)))]
async fn analytics_summary(_: Can<to::AnalyticsView>, State(app): State<App>) -> Answer<Json<AnalyticsSummary>> {
    Ok(Json(submissions::summary(&app.db).await?))
}

#[derive(Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
struct RankQuery {
    #[param(minimum = 1, maximum = 200, default = 50)]
    limit: Option<i64>,
}
impl Validate for RankQuery {
    fn validate(&self, v: &mut Violations) {
        super::check_page(v, self.limit, None);
    }
}

#[utoipa::path(get, path = "/leaderboard", tag = "leaderboard", params(RankQuery), responses((status = 200, body = [LeaderboardEntry])))]
async fn leaderboard(
    _: Can<to::ChallengeView>,
    State(app): State<App>,
    Query(q): Query<RankQuery>,
) -> Answer<Json<Vec<LeaderboardEntry>>> {
    Ok(Json(submissions::leaderboard(&app.db, q.limit.unwrap_or(50)).await?))
}

#[utoipa::path(get, path = "/skills", tag = "skills", security(()), responses((status = 200, body = [SkillOut])))]
async fn list_skills(State(app): State<App>) -> Answer<Json<Vec<SkillOut>>> {
    Ok(Json(skills::list(&app.db, false).await?))
}

#[utoipa::path(get, path = "/skills/me", tag = "skills", responses((status = 200, body = SkillProfileOut)))]
async fn my_skills(user: Can<to::SkillView>, State(app): State<App>) -> Answer<Json<SkillProfileOut>> {
    Ok(Json(skills::profile(&app.db, user.id).await?))
}

#[utoipa::path(get, path = "/admin/skills", tag = "skills", responses((status = 200, body = [SkillOut])))]
async fn admin_list_skills(_: Can<to::SkillManage>, State(app): State<App>) -> Answer<Json<Vec<SkillOut>>> {
    Ok(Json(skills::list(&app.db, true).await?))
}

#[utoipa::path(post, path = "/admin/skills", tag = "skills", responses((status = 201, body = SkillOut), (status = 409)))]
async fn create_skill(
    user: Can<to::SkillManage>,
    State(app): State<App>,
    Json(data): Json<SkillCreate>,
) -> Answer<(StatusCode, Json<SkillOut>)> {
    Ok((StatusCode::CREATED, Json(skills::create(&app.db, &user, data).await?)))
}

#[utoipa::path(patch, path = "/admin/skills/{skill_id}", tag = "skills", responses((status = 200, body = SkillOut), (status = 404)))]
async fn update_skill(
    user: Can<to::SkillManage>,
    State(app): State<App>,
    Path(skill_id): Path<Uuid>,
    Json(data): Json<SkillUpdate>,
) -> Answer<Json<SkillOut>> {
    Ok(Json(skills::update(&app.db, &user, skill_id, data).await?))
}

#[utoipa::path(get, path = "/analytics/skills", tag = "skills", responses((status = 200, body = [SkillAggregate])))]
async fn skill_analytics(_: Can<to::AnalyticsView>, State(app): State<App>) -> Answer<Json<Vec<SkillAggregate>>> {
    Ok(Json(skills::analytics(&app.db).await?))
}

#[utoipa::path(get, path = "/analytics/students/{user_id}", tag = "skills", responses((status = 200, body = StudentAnalyticsOut), (status = 404)))]
async fn student_analytics(
    _: Can<to::AnalyticsView>,
    State(app): State<App>,
    Path(user_id): Path<Uuid>,
) -> Answer<Json<StudentAnalyticsOut>> {
    Ok(Json(skills::student(&app.db, user_id).await?))
}

#[utoipa::path(get, path = "/analytics/challenges/{challenge_id}/difficulty", tag = "skills", responses((status = 200, body = ChallengeDifficultyOut), (status = 404)))]
async fn challenge_difficulty(
    _: Can<to::AnalyticsView>,
    State(app): State<App>,
    Path(challenge_id): Path<Uuid>,
) -> Answer<Json<ChallengeDifficultyOut>> {
    Ok(Json(skills::difficulty(&app.db, challenge_id).await?))
}

#[utoipa::path(get, path = "/badges", tag = "badges", security(()), responses((status = 200, body = [BadgeOut])))]
async fn list_badges(State(app): State<App>) -> Answer<Json<Vec<BadgeOut>>> {
    Ok(Json(badges::list(&app.db, false).await?))
}

#[utoipa::path(get, path = "/badges/me", tag = "badges", responses((status = 200, body = [BadgeEarned])))]
async fn my_badges(user: Can<to::BadgeView>, State(app): State<App>) -> Answer<Json<Vec<BadgeEarned>>> {
    Ok(Json(badges::earned(&app.db, user.id).await?))
}

#[utoipa::path(get, path = "/admin/badges", tag = "badges", responses((status = 200, body = [BadgeOut])))]
async fn admin_list_badges(_: Can<to::BadgeManage>, State(app): State<App>) -> Answer<Json<Vec<BadgeOut>>> {
    Ok(Json(badges::list(&app.db, true).await?))
}

#[utoipa::path(post, path = "/admin/badges", tag = "badges", responses((status = 201, body = BadgeOut), (status = 409)))]
async fn create_badge(
    user: Can<to::BadgeManage>,
    State(app): State<App>,
    Json(data): Json<BadgeCreate>,
) -> Answer<(StatusCode, Json<BadgeOut>)> {
    Ok((StatusCode::CREATED, Json(badges::create(&app.db, &user, data).await?)))
}

#[utoipa::path(patch, path = "/admin/badges/{badge_id}", tag = "badges", responses((status = 200, body = BadgeOut), (status = 404)))]
async fn update_badge(
    user: Can<to::BadgeManage>,
    State(app): State<App>,
    Path(badge_id): Path<Uuid>,
    Json(data): Json<BadgeUpdate>,
) -> Answer<Json<BadgeOut>> {
    Ok(Json(badges::update(&app.db, &user, badge_id, data).await?))
}

#[utoipa::path(delete, path = "/admin/badges/{badge_id}", tag = "badges", responses((status = 204), (status = 404)))]
async fn delete_badge(
    user: Can<to::BadgeManage>,
    State(app): State<App>,
    Path(badge_id): Path<Uuid>,
) -> Answer<StatusCode> {
    badges::delete(&app.db, &user, badge_id).await?;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
struct SuggestQuery {
    /// Moved into the range 1 to 50.
    #[param(default = 10)]
    limit: Option<i64>,
}
impl Validate for SuggestQuery {}

#[utoipa::path(get, path = "/recommendations/challenges", tag = "recommendations", params(SuggestQuery), responses((status = 200, body = [ChallengeRecommendationOut])))]
async fn suggest_challenges(
    user: Can<to::ChallengeView>,
    State(app): State<App>,
    Query(q): Query<SuggestQuery>,
) -> Answer<Json<Vec<ChallengeRecommendationOut>>> {
    let limit = usize::try_from(q.limit.unwrap_or(10).clamp(1, 50))?;
    let graph = app.settings.recommendation_backend == "graph";
    Ok(Json(recommendations::suggest(&app.db, user.id, graph, limit).await?))
}

#[derive(Serialize, ToSchema)]
struct SuggestionStatus {
    backend: String,
    healthy: bool,
    model_path: Option<&'static str>,
}

#[utoipa::path(get, path = "/recommendations/status", tag = "recommendations", responses((status = 200, body = SuggestionStatus)))]
async fn suggestion_status(_: Can<to::AnalyticsView>, State(app): State<App>) -> Json<SuggestionStatus> {
    let backend = app.settings.recommendation_backend.clone();
    // A trained model is not available, so any other name uses the rules instead.
    Json(SuggestionStatus { healthy: matches!(backend.as_str(), "rule" | "graph"), backend, model_path: None })
}
