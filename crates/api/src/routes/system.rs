use crate::auth::{Can, to};
use crate::error::Answer;
use crate::extract::Json;
use crate::state::App;
use axum::extract::State;
use axum::http::header::CONTENT_TYPE;
use axum::response::IntoResponse;
use cyberlab_store::{health, labs};
use serde::Serialize;
use utoipa::ToSchema;
use utoipa_axum::{router::OpenApiRouter, routes};

pub fn routes() -> OpenApiRouter<App> {
    OpenApiRouter::new().routes(routes!(alive)).routes(routes!(ready)).routes(routes!(lab_health))
}

pub fn metrics_route() -> OpenApiRouter<App> {
    OpenApiRouter::new().routes(routes!(metrics))
}

#[derive(Serialize, ToSchema)]
struct Health {
    status: &'static str,
    service: &'static str,
}

/// The process answers.
#[utoipa::path(get, path = "/health", tag = "system", security(()), responses((status = 200, body = Health)))]
async fn alive() -> Json<Health> {
    Json(Health { status: "ok", service: "cyberlab-api" })
}

#[derive(Serialize, ToSchema)]
struct DatabaseHealth {
    status: &'static str,
    database: &'static str,
}

/// The process can serve requests.
#[utoipa::path(get, path = "/health/db", tag = "system", security(()), responses((status = 200, body = DatabaseHealth), (status = 503)))]
async fn ready(State(app): State<App>) -> Answer<Json<DatabaseHealth>> {
    health::ping(&app.db).await?;
    Ok(Json(DatabaseHealth { status: "ok", database: "connected" }))
}

#[derive(Serialize, ToSchema)]
struct ProviderHealth {
    reachable: bool,
}
#[derive(Serialize, ToSchema)]
struct LabCounts {
    running: i64,
    provisioning: i64,
    total: i64,
}
#[derive(Serialize, ToSchema)]
struct LabHealth {
    /// `ok` or `degraded`.
    status: &'static str,
    /// The configured lab provider. The name is kept for existing monitors.
    docker: ProviderHealth,
    labs: LabCounts,
}

#[utoipa::path(get, path = "/health/lab", tag = "system", responses((status = 200, body = LabHealth), (status = 401), (status = 403)))]
async fn lab_health(_: Can<to::LabAdmin>, State(app): State<App>) -> Answer<Json<LabHealth>> {
    let counts = labs::counts(&app.db).await?;
    let count = |status: &str| counts.iter().find(|(name, _)| name == status).map_or(0, |(_, count)| *count);
    let reachable = app.labs.ping().await;
    Ok(Json(LabHealth {
        status: if reachable { "ok" } else { "degraded" },
        docker: ProviderHealth { reachable },
        labs: LabCounts {
            running: count("running"),
            provisioning: count("provisioning"),
            total: counts.iter().map(|(_, count)| count).sum(),
        },
    }))
}

/// Metrics in the Prometheus text format.
#[utoipa::path(get, path = "/metrics", tag = "metrics", security(()), responses((status = 200, body = String, content_type = "text/plain")))]
async fn metrics(State(app): State<App>) -> impl IntoResponse {
    // Request metrics are still useful while the database is away.
    let labs = labs::counts(&app.db).await.ok();
    ([(CONTENT_TYPE, "text/plain; version=0.0.4; charset=utf-8")], app.metrics.render(labs.as_deref()))
}
