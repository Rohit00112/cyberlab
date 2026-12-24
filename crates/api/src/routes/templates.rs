//! Machine templates. An administrator names one by ID or slug.
use crate::auth::{Can, to};
use crate::error::Answer;
use crate::extract::{Json, Path, Query};
use crate::state::App;
use axum::extract::State;
use axum::http::StatusCode;
use cyberlab_domain::Validate;
use cyberlab_domain::templates::{
    MachineTemplateApprovalIn, MachineTemplateCreate, MachineTemplateUpdate, MachineTemplateValidationResult,
    MachineTemplateVersionCreate,
};
use cyberlab_store::templates::{self, Limits, MachineTemplateOut, MachineTemplateVersionOut};
use serde::Deserialize;
use utoipa::IntoParams;
use utoipa_axum::{router::OpenApiRouter, routes};

type Author = Can<to::ChallengeEdit>;

pub fn routes() -> OpenApiRouter<App> {
    OpenApiRouter::new()
        .routes(routes!(list_published_templates))
        .routes(routes!(admin_list_templates, create_template))
        .routes(routes!(get_template, update_template, delete_template))
        .routes(routes!(validate_template))
        .routes(routes!(template_workflow))
        .routes(routes!(list_template_versions, create_template_version))
}

fn limits(app: &App) -> Limits {
    let labs = &app.settings.labs;
    Limits { cpu: (labs.cpu_limit * 4.0).max(4.0), memory_mb: (labs.memory_limit_mb * 4).max(4096) }
}

#[derive(Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
struct TemplateQuery {
    /// Only for administrators.
    status_filter: Option<String>,
    category: Option<String>,
    #[param(default = 50)]
    limit: Option<i64>,
    #[param(default = 0)]
    offset: Option<i64>,
}
impl Validate for TemplateQuery {}
impl TemplateQuery {
    async fn run(&self, app: &App, status: Option<&str>) -> Answer<Vec<MachineTemplateOut>> {
        let (limit, offset) = (self.limit.unwrap_or(50).clamp(1, 200), self.offset.unwrap_or(0).max(0));
        Ok(templates::list(&app.db, status, self.category.as_deref(), limit, offset).await?.0)
    }
}

/// Published templates, without their flags and hints.
#[utoipa::path(get, path = "/templates", tag = "templates", security(()), params(TemplateQuery), responses((status = 200, body = [MachineTemplateOut])))]
async fn list_published_templates(
    State(app): State<App>,
    Query(q): Query<TemplateQuery>,
) -> Answer<Json<Vec<MachineTemplateOut>>> {
    let published = q.run(&app, Some("published")).await?;
    Ok(Json(published.into_iter().map(MachineTemplateOut::without_answers).collect()))
}

#[utoipa::path(get, path = "/admin/templates", tag = "templates", params(TemplateQuery), responses((status = 200, body = [MachineTemplateOut])))]
async fn admin_list_templates(
    _: Author,
    State(app): State<App>,
    Query(q): Query<TemplateQuery>,
) -> Answer<Json<Vec<MachineTemplateOut>>> {
    Ok(Json(q.run(&app, q.status_filter.as_deref()).await?))
}

#[utoipa::path(post, path = "/admin/templates", tag = "templates", responses((status = 201, body = MachineTemplateOut), (status = 409)))]
async fn create_template(
    user: Author,
    State(app): State<App>,
    Json(data): Json<MachineTemplateCreate>,
) -> Answer<(StatusCode, Json<MachineTemplateOut>)> {
    Ok((StatusCode::CREATED, Json(templates::create(&app.db, &user, data).await?)))
}

#[utoipa::path(get, path = "/admin/templates/{identifier}", tag = "templates", responses((status = 200, body = MachineTemplateOut), (status = 404)))]
async fn get_template(
    _: Author,
    State(app): State<App>,
    Path(identifier): Path<String>,
) -> Answer<Json<MachineTemplateOut>> {
    Ok(Json(templates::get(&app.db, &identifier).await?))
}

#[utoipa::path(put, path = "/admin/templates/{identifier}", tag = "templates", responses((status = 200, body = MachineTemplateOut), (status = 404)))]
async fn update_template(
    user: Author,
    State(app): State<App>,
    Path(identifier): Path<String>,
    Json(data): Json<MachineTemplateUpdate>,
) -> Answer<Json<MachineTemplateOut>> {
    Ok(Json(templates::update(&app.db, &user, &identifier, data).await?))
}

#[utoipa::path(delete, path = "/admin/templates/{identifier}", tag = "templates", responses((status = 204), (status = 404)))]
async fn delete_template(user: Author, State(app): State<App>, Path(identifier): Path<String>) -> Answer<StatusCode> {
    templates::delete(&app.db, &user, &identifier).await?;
    Ok(StatusCode::NO_CONTENT)
}

#[utoipa::path(post, path = "/admin/templates/{identifier}/validate", tag = "templates", responses((status = 200, body = MachineTemplateValidationResult), (status = 404)))]
async fn validate_template(
    _: Author,
    State(app): State<App>,
    Path(identifier): Path<String>,
) -> Answer<Json<MachineTemplateValidationResult>> {
    Ok(Json(templates::validate(&app.db, &identifier, limits(&app)).await?))
}

/// Submits, approves, rejects, publishes or archives a template.
#[utoipa::path(post, path = "/admin/templates/{identifier}/workflow", tag = "templates", responses((status = 200, body = MachineTemplateOut), (status = 400), (status = 404)))]
async fn template_workflow(
    user: Author,
    State(app): State<App>,
    Path(identifier): Path<String>,
    Json(data): Json<MachineTemplateApprovalIn>,
) -> Answer<Json<MachineTemplateOut>> {
    Ok(Json(templates::workflow(&app.db, &user, &identifier, &data, limits(&app)).await?))
}

#[utoipa::path(get, path = "/admin/templates/{identifier}/versions", tag = "templates", responses((status = 200, body = [MachineTemplateVersionOut]), (status = 404)))]
async fn list_template_versions(
    _: Author,
    State(app): State<App>,
    Path(identifier): Path<String>,
) -> Answer<Json<Vec<MachineTemplateVersionOut>>> {
    Ok(Json(templates::versions(&app.db, &identifier).await?))
}

#[utoipa::path(post, path = "/admin/templates/{identifier}/versions", tag = "templates", responses((status = 201, body = MachineTemplateVersionOut), (status = 404)))]
async fn create_template_version(
    user: Author,
    State(app): State<App>,
    Path(identifier): Path<String>,
    Json(data): Json<MachineTemplateVersionCreate>,
) -> Answer<(StatusCode, Json<MachineTemplateVersionOut>)> {
    let version = templates::create_version(&app.db, &user, &identifier, data, limits(&app)).await?;
    Ok((StatusCode::CREATED, Json(version)))
}
