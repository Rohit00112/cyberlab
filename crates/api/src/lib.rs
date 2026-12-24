//! The HTTP API of CyberLab.
mod auth;
mod error;
mod extract;
mod limit;
mod live;
mod observe;
mod routes;
mod state;

use axum::extract::Request;
use axum::http::{HeaderName, HeaderValue, Method, StatusCode, header};
use axum::middleware::{from_fn, from_fn_with_state};
use axum::response::Response;
use axum::{Json, Router};
use cyberlab_common::Settings;
use cyberlab_domain::{Error, Result};
use cyberlab_store::Db;
use std::net::SocketAddr;
use std::time::Duration;
use tokio::sync::watch;
use tower_http::catch_panic::CatchPanicLayer;
use tower_http::cors::{AllowOrigin, CorsLayer};

/// The description from which the website generates its client.
pub fn openapi() -> utoipa::openapi::OpenApi {
    routes::all().1
}

async fn unknown(_: Request) -> Response {
    error::answer(StatusCode::NOT_FOUND, "Not Found")
}

fn cors(settings: &Settings) -> Result<CorsLayer> {
    let origins = settings.cors_origins.iter().map(|origin| origin.parse::<HeaderValue>());
    let origins = origins.collect::<std::result::Result<Vec<_>, _>>()?;
    Ok(CorsLayer::new()
        .allow_origin(AllowOrigin::list(origins))
        .allow_methods([Method::GET, Method::POST, Method::PUT, Method::PATCH, Method::DELETE])
        .allow_headers([
            header::AUTHORIZATION,
            header::CONTENT_TYPE,
            HeaderName::from_static("x-idempotency-key"),
            HeaderName::from_static("x-request-id"),
        ])
        .expose_headers([header::CONTENT_DISPOSITION, HeaderName::from_static("x-request-id")])
        .allow_credentials(true))
}

fn router(app: state::App) -> Result<Router> {
    let (mut router, document) = routes::all();
    if !app.settings.is_production() {
        let document = serde_json::to_value(document)?;
        router = router.route("/openapi.json", axum::routing::get(|| async { Json(document) }));
    }
    Ok(router
        .fallback(unknown)
        .layer(from_fn(observe::shape))
        .layer(CatchPanicLayer::custom(observe::panicked))
        .layer(cors(&app.settings)?)
        .layer(from_fn_with_state(app.clone(), observe::observe))
        .with_state(app))
}

/// Serves requests until `stop` completes, then lets running requests finish.
pub async fn serve(
    settings: Settings,
    db: Db,
    listener: tokio::net::TcpListener,
    stop: impl Future<Output = ()> + Send + 'static,
) -> Result<()> {
    let (stopper, stopping) = watch::channel(false);
    let app = state::State::new(settings, db, stopping)?;
    let live = tokio::spawn(live::run(app.clone()));
    let service = router(app.clone())?.into_make_service_with_connect_info::<SocketAddr>();
    let mut ended = app.stopping.clone();
    let server = axum::serve(listener, service).with_graceful_shutdown(async move {
        stop.await;
        tracing::info!("stopping");
        // Open streams would otherwise hold the process until its time is up.
        let _ = stopper.send(true);
    });
    let late = async {
        let _ = ended.wait_for(|stop| *stop).await;
        tokio::time::sleep(Duration::from_secs(25)).await;
    };
    let result = tokio::select! {
        result = async { server.await } => result.map_err(Error::from),
        () = late => { tracing::warn!("some requests did not finish in time"); Ok(()) }
    };
    live.abort();
    result
}
