//! Learning paths.
use crate::auth::{Can, User, to};
use crate::error::Answer;
use crate::extract::{Json, Path};
use crate::state::App;
use axum::extract::State;
use axum::http::StatusCode;
use cyberlab_domain::content::{LearningPathCreate, LearningPathStepCreate};
use cyberlab_store::paths::{self, LearningPathDetail, LearningPathSummary};
use serde::Serialize;
use utoipa::ToSchema;
use utoipa_axum::{router::OpenApiRouter, routes};
use uuid::Uuid;

pub fn routes() -> OpenApiRouter<App> {
    OpenApiRouter::new()
        .routes(routes!(list_paths, create_path))
        .routes(routes!(admin_list_paths))
        .routes(routes!(get_path))
        .routes(routes!(add_path_step))
}

#[utoipa::path(get, path = "/paths", tag = "learning paths", security(()), responses((status = 200, body = [LearningPathSummary])))]
async fn list_paths(State(app): State<App>) -> Answer<Json<Vec<LearningPathSummary>>> {
    Ok(Json(paths::list(&app.db, false).await?))
}

#[utoipa::path(get, path = "/admin/paths", tag = "learning paths", responses((status = 200, body = [LearningPathSummary])))]
async fn admin_list_paths(_: Can<to::PathManage>, State(app): State<App>) -> Answer<Json<Vec<LearningPathSummary>>> {
    Ok(Json(paths::list(&app.db, true).await?))
}

#[utoipa::path(post, path = "/paths", tag = "learning paths", responses((status = 201, body = LearningPathSummary)))]
async fn create_path(
    user: Can<to::PathManage>,
    State(app): State<App>,
    Json(data): Json<LearningPathCreate>,
) -> Answer<(StatusCode, Json<LearningPathSummary>)> {
    Ok((StatusCode::CREATED, Json(paths::create(&app.db, &user, data).await?)))
}

/// A path with its steps, and the progress of the reader when signed in.
#[utoipa::path(get, path = "/paths/{path_id}", tag = "learning paths", security((), ("bearer" = [])), responses((status = 200, body = LearningPathDetail), (status = 404)))]
async fn get_path(
    reader: Option<User>,
    State(app): State<App>,
    Path(path_id): Path<Uuid>,
) -> Answer<Json<LearningPathDetail>> {
    Ok(Json(paths::get(&app.db, path_id, reader.as_ref().map(|user| &user.actor)).await?))
}

#[derive(Serialize, ToSchema)]
struct StepAdded {
    message: &'static str,
}

#[utoipa::path(post, path = "/paths/{path_id}/steps", tag = "learning paths", responses((status = 201, body = StepAdded), (status = 404)))]
async fn add_path_step(
    user: Can<to::PathManage>,
    State(app): State<App>,
    Path(path_id): Path<Uuid>,
    Json(data): Json<LearningPathStepCreate>,
) -> Answer<(StatusCode, Json<StepAdded>)> {
    paths::add_step(&app.db, &user, path_id, &data).await?;
    Ok((StatusCode::CREATED, Json(StepAdded { message: "Step added" })))
}
