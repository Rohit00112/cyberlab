use crate::auth::{Can, to};
use crate::error::Answer;
use crate::extract::{Json, Path, Query};
use crate::state::App;
use axum::body::Body;
use axum::extract::State;
use axum::http::StatusCode;
use axum::http::header::{CONTENT_DISPOSITION, CONTENT_TYPE};
use axum::response::IntoResponse;
use cyberlab_domain::Validate;
use cyberlab_domain::research::{DatasetCreate, ExperimentCreate, ExperimentUpdate};
use cyberlab_store::research::{
    self, Export, ResearchDatasetOut, ResearchExperimentOut, ResearchGraphOut, ResearchMetricsOut,
};
use serde::Deserialize;
use std::path::Path as FilePath;
use tokio_util::io::ReaderStream;
use utoipa::IntoParams;
use utoipa_axum::{router::OpenApiRouter, routes};
use uuid::Uuid;

type Researcher = Can<to::AnalyticsResearch>;

pub fn routes() -> OpenApiRouter<App> {
    OpenApiRouter::new()
        .routes(routes!(list_datasets, create_dataset))
        .routes(routes!(get_dataset, delete_dataset))
        .routes(routes!(download_dataset))
        .routes(routes!(research_metrics))
        .routes(routes!(research_graph))
        .routes(routes!(list_experiments, create_experiment))
        .routes(routes!(get_experiment, update_experiment, delete_experiment))
}

#[utoipa::path(get, path = "/research/datasets", tag = "research", responses((status = 200, body = [ResearchDatasetOut])))]
async fn list_datasets(_: Researcher, State(app): State<App>) -> Answer<Json<Vec<ResearchDatasetOut>>> {
    Ok(Json(research::datasets(&app.db).await?))
}

/// Exports data with pseudonyms in place of people.
#[utoipa::path(post, path = "/research/datasets", tag = "research", responses((status = 201, body = ResearchDatasetOut)))]
async fn create_dataset(
    user: Researcher,
    State(app): State<App>,
    Json(data): Json<DatasetCreate>,
) -> Answer<(StatusCode, Json<ResearchDatasetOut>)> {
    let export = Export {
        directory: FilePath::new(&app.settings.research_data_dir),
        secret: app.settings.app_secret.expose(),
        default_days: app.settings.research_dataset_expiry_days,
    };
    Ok((StatusCode::CREATED, Json(research::build(&app.db, &user, data, &export).await?)))
}

#[utoipa::path(get, path = "/research/datasets/{dataset_id}", tag = "research", responses((status = 200, body = ResearchDatasetOut), (status = 404)))]
async fn get_dataset(
    _: Researcher,
    State(app): State<App>,
    Path(dataset_id): Path<Uuid>,
) -> Answer<Json<ResearchDatasetOut>> {
    Ok(Json(research::dataset(&app.db, dataset_id).await?))
}

#[utoipa::path(delete, path = "/research/datasets/{dataset_id}", tag = "research", responses((status = 204), (status = 404)))]
async fn delete_dataset(user: Researcher, State(app): State<App>, Path(dataset_id): Path<Uuid>) -> Answer<StatusCode> {
    research::delete_dataset(&app.db, &user, dataset_id, FilePath::new(&app.settings.research_data_dir)).await?;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
struct DownloadQuery {
    /// `csv` or `json`.
    #[param(default = "csv")]
    format: Option<String>,
}
impl Validate for DownloadQuery {}

#[utoipa::path(get, path = "/research/datasets/{dataset_id}/download", tag = "research", params(DownloadQuery), responses((status = 200, body = String, content_type = "text/csv"), (status = 404), (status = 410)))]
async fn download_dataset(
    user: Researcher,
    State(app): State<App>,
    Path(dataset_id): Path<Uuid>,
    Query(q): Query<DownloadQuery>,
) -> Answer<impl IntoResponse> {
    let format = q.format.as_deref().unwrap_or("csv");
    let directory = FilePath::new(&app.settings.research_data_dir);
    let (dataset, file) = research::download(&app.db, &user, dataset_id, format, directory).await?;
    let stem = dataset.file_ref.as_deref().and_then(|name| name.split('.').next()).unwrap_or("dataset");
    let headers = [
        (CONTENT_TYPE, if format == "json" { "application/json" } else { "text/csv; charset=utf-8" }.to_owned()),
        (CONTENT_DISPOSITION, format!("attachment; filename=\"{stem}.{format}\"")),
    ];
    Ok((headers, Body::from_stream(ReaderStream::new(file))))
}

#[utoipa::path(get, path = "/research/metrics", tag = "research", responses((status = 200, body = ResearchMetricsOut)))]
async fn research_metrics(_: Researcher, State(app): State<App>) -> Answer<Json<ResearchMetricsOut>> {
    Ok(Json(research::metrics(&app.db).await?))
}

#[utoipa::path(get, path = "/research/graph", tag = "research", responses((status = 200, body = ResearchGraphOut)))]
async fn research_graph(_: Researcher, State(app): State<App>) -> Answer<Json<ResearchGraphOut>> {
    Ok(Json(research::graph(&app.db).await?))
}

#[utoipa::path(get, path = "/research/experiments", tag = "research", responses((status = 200, body = [ResearchExperimentOut])))]
async fn list_experiments(_: Researcher, State(app): State<App>) -> Answer<Json<Vec<ResearchExperimentOut>>> {
    Ok(Json(research::experiments(&app.db).await?))
}

#[utoipa::path(post, path = "/research/experiments", tag = "research", responses((status = 201, body = ResearchExperimentOut)))]
async fn create_experiment(
    user: Researcher,
    State(app): State<App>,
    Json(data): Json<ExperimentCreate>,
) -> Answer<(StatusCode, Json<ResearchExperimentOut>)> {
    Ok((StatusCode::CREATED, Json(research::create_experiment(&app.db, &user, data).await?)))
}

#[utoipa::path(get, path = "/research/experiments/{experiment_id}", tag = "research", responses((status = 200, body = ResearchExperimentOut), (status = 404)))]
async fn get_experiment(
    _: Researcher,
    State(app): State<App>,
    Path(experiment_id): Path<Uuid>,
) -> Answer<Json<ResearchExperimentOut>> {
    Ok(Json(research::experiment(&app.db, experiment_id).await?))
}

#[utoipa::path(patch, path = "/research/experiments/{experiment_id}", tag = "research", responses((status = 200, body = ResearchExperimentOut), (status = 404)))]
async fn update_experiment(
    user: Researcher,
    State(app): State<App>,
    Path(experiment_id): Path<Uuid>,
    Json(data): Json<ExperimentUpdate>,
) -> Answer<Json<ResearchExperimentOut>> {
    Ok(Json(research::update_experiment(&app.db, &user, experiment_id, data).await?))
}

#[utoipa::path(delete, path = "/research/experiments/{experiment_id}", tag = "research", responses((status = 204), (status = 404)))]
async fn delete_experiment(
    user: Researcher,
    State(app): State<App>,
    Path(experiment_id): Path<Uuid>,
) -> Answer<StatusCode> {
    research::delete_experiment(&app.db, &user, experiment_id).await?;
    Ok(StatusCode::NO_CONTENT)
}
