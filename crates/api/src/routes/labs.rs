use crate::auth::{Can, to};
use crate::error::Answer;
use crate::extract::{Json, Path, Query};
use crate::state::App;
use axum::extract::State;
use axum::http::{HeaderMap, StatusCode};
use axum::response::sse::{Event, Sse};
use cyberlab_domain::labs::{LabExtendIn, SETTLED};
use cyberlab_domain::{Error, Result, Validate, Violations};
use cyberlab_store::Actor;
use cyberlab_store::labs::{self, Lab, LabAdminOut, LabOut};
use futures_util::{Stream, stream};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};
use std::convert::Infallible;
use std::time::Duration;
use utoipa::{IntoParams, ToSchema};
use utoipa_axum::{router::OpenApiRouter, routes};
use uuid::Uuid;

type Learner = Can<to::LabLaunch>;

/// Routes that wait for a machine.
pub fn slow() -> OpenApiRouter<App> {
    OpenApiRouter::new()
        .routes(routes!(launch_lab))
        .routes(routes!(stop_lab))
        .routes(routes!(reset_lab))
        .routes(routes!(expire_lab))
        .routes(routes!(terminate_lab))
}

pub fn quick() -> OpenApiRouter<App> {
    OpenApiRouter::new()
        .routes(routes!(extend_lab))
        .routes(routes!(my_labs))
        .routes(routes!(lab_status))
        .routes(routes!(lab_logs))
        .routes(routes!(admin_list_labs))
}

pub fn stream() -> OpenApiRouter<App> {
    OpenApiRouter::new().routes(routes!(lab_events))
}

/// Work on a machine continues when the caller goes away. Otherwise the machine could be left
/// running without a record.
async fn finish<T, F>(app: &App, actor: &Actor, work: impl FnOnce(App, Actor) -> F) -> Result<T>
where
    T: Send + 'static,
    F: Future<Output = Result<T>> + Send + 'static,
{
    use tracing::Instrument;
    let work = work(app.clone(), actor.clone()).in_current_span();
    tokio::spawn(work).await.map_err(|error| Error::internal("Internal server error").because(error))?
}

fn yes() -> bool {
    true
}

#[derive(Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
struct LaunchQuery {
    /// Wait until the lab runs. With `false` the lab is queued and the answer is 202.
    #[serde(default = "yes")]
    #[param(default = true)]
    sync: bool,
}
impl Validate for LaunchQuery {}

/// Starts a lab for a challenge, or returns the one that is already active.
#[utoipa::path(post, path = "/challenges/{challenge_id}/lab/launch", tag = "labs", params(LaunchQuery), responses((status = 201, body = LabOut), (status = 202, body = LabOut), (status = 400), (status = 404), (status = 409), (status = 503)))]
async fn launch_lab(
    user: Learner,
    State(app): State<App>,
    Path(challenge_id): Path<Uuid>,
    Query(q): Query<LaunchQuery>,
    headers: HeaderMap,
) -> Answer<(StatusCode, Json<LabOut>)> {
    let key = headers.get("x-idempotency-key").and_then(|value| value.to_str().ok());
    let key = key.map(|key| key.chars().take(128).collect::<String>());
    let lab = finish(&app, &user, move |app, actor| async move {
        app.labs.launch(&actor, challenge_id, !q.sync, key.as_deref()).await
    })
    .await?;
    Ok((if q.sync { StatusCode::CREATED } else { StatusCode::ACCEPTED }, Json(lab)))
}

/// Own labs, newest first.
#[utoipa::path(get, path = "/labs", tag = "labs", responses((status = 200, body = [LabOut])))]
async fn my_labs(user: Learner, State(app): State<App>) -> Answer<Json<Vec<LabOut>>> {
    Ok(Json(labs::mine(&app.db, user.id).await?))
}

#[utoipa::path(put, path = "/labs/{lab_id}/extend", tag = "labs", responses((status = 200, body = LabOut), (status = 400), (status = 404)))]
async fn extend_lab(
    user: Learner,
    State(app): State<App>,
    Path(lab_id): Path<Uuid>,
    Json(data): Json<LabExtendIn>,
) -> Answer<Json<LabOut>> {
    Ok(Json(app.labs.extend(&user, lab_id, data.minutes()).await?))
}

macro_rules! actions {
    ($($(#[$doc:meta])* $name:ident, $path:literal, $permission:ident, $method:ident -> $answer:ident;)*) => {$(
        $(#[$doc])*
        #[utoipa::path(post, path = $path, tag = "labs", responses((status = 200, body = $answer), (status = 404), (status = 409), (status = 503)))]
        async fn $name(user: Can<to::$permission>, State(app): State<App>, Path(lab_id): Path<Uuid>) -> Answer<Json<$answer>> {
            Ok(Json(finish(&app, &user, move |app, actor| async move { app.labs.$method(&actor, lab_id).await }).await?))
        }
    )*};
}
actions! {
    /// Stops the machine and keeps it.
    stop_lab, "/labs/{lab_id}/stop", LabLaunch, stop -> LabOut;
    /// Replaces the machine by a new one with a new flag.
    reset_lab, "/labs/{lab_id}/reset", LabLaunch, reset -> LabOut;
    /// Ends the lab before its time.
    expire_lab, "/labs/{lab_id}/expire", LabLaunch, expire -> LabOut;
    /// Removes the machine of any person.
    terminate_lab, "/admin/labs/{lab_id}/terminate", LabAdmin, terminate -> LabAdminOut;
}

/// What the provider says about the machine. The fields depend on the provider.
#[utoipa::path(get, path = "/labs/{lab_id}/status", tag = "labs", responses((status = 200, body = Object), (status = 404)))]
async fn lab_status(
    user: Learner,
    State(app): State<App>,
    Path(lab_id): Path<Uuid>,
) -> Answer<Json<Map<String, Value>>> {
    Ok(Json(app.labs.status(&user, lab_id).await?))
}

#[derive(Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
struct LogQuery {
    /// The number of lines, moved into the range 0 to 5000.
    #[param(default = 100)]
    tail: Option<i64>,
}
impl Validate for LogQuery {}

#[utoipa::path(get, path = "/labs/{lab_id}/logs", tag = "labs", params(LogQuery), responses((status = 200, body = Object), (status = 404)))]
async fn lab_logs(
    user: Learner,
    State(app): State<App>,
    Path(lab_id): Path<Uuid>,
    Query(q): Query<LogQuery>,
) -> Answer<Json<Value>> {
    let tail = u32::try_from(q.tail.unwrap_or(100).clamp(0, 5000))?;
    Ok(Json(app.labs.logs(&user, lab_id, tail).await?))
}

#[derive(Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
struct LabQuery {
    status_filter: Option<String>,
    user_id: Option<Uuid>,
    #[param(minimum = 1, maximum = 200, default = 50)]
    limit: Option<i64>,
    #[param(minimum = 0, default = 0)]
    offset: Option<i64>,
}
impl Validate for LabQuery {
    fn validate(&self, v: &mut Violations) {
        super::check_page(v, self.limit, self.offset);
    }
}

#[derive(Serialize, ToSchema)]
struct LabListOut {
    items: Vec<LabAdminOut>,
    total: i64,
    offset: i64,
    limit: i64,
}

#[utoipa::path(get, path = "/admin/labs", tag = "labs", params(LabQuery), responses((status = 200, body = LabListOut)))]
async fn admin_list_labs(
    _: Can<to::LabAdmin>,
    State(app): State<App>,
    Query(q): Query<LabQuery>,
) -> Answer<Json<LabListOut>> {
    let (limit, offset) = (q.limit.unwrap_or(50), q.offset.unwrap_or(0));
    let status = q.status_filter.as_deref().filter(|status| !status.is_empty());
    let (items, total) = labs::list(&app.db, status, q.user_id, limit, offset).await?;
    Ok(Json(LabListOut { items, total, offset, limit }))
}

const FRAMES: u32 = 60;

fn event(lab: &Lab) -> Event {
    let data = json!({
        "id": lab.id, "status": lab.status, "connection_hint": lab.connection_hint,
        "error_message": lab.error_message, "expires_at": lab.expires_at,
    });
    Event::default().data(data.to_string())
}

/// The state of a lab, once a second, until it no longer changes by itself or a minute has passed.
#[utoipa::path(get, path = "/labs/{lab_id}/events", tag = "labs", responses((status = 200, body = Object, content_type = "text/event-stream"), (status = 404)))]
async fn lab_events(
    user: Learner,
    State(app): State<App>,
    Path(lab_id): Path<Uuid>,
) -> Answer<([(&'static str, &'static str); 2], Sse<impl Stream<Item = std::result::Result<Event, Infallible>>>)> {
    let first = app.labs.accessible(&user, lab_id).await?;
    let events = stream::unfold((Some(first), 0), move |(known, sent)| {
        let app = app.clone();
        async move {
            let lab = match known {
                Some(lab) => lab,
                None if sent == FRAMES => return None,
                None => {
                    let mut stopping = app.stopping.clone();
                    tokio::select! {
                        () = tokio::time::sleep(Duration::from_secs(1)) => {}
                        _ = stopping.wait_for(|stop| *stop) => return None,
                    }
                    labs::get(&app.db, lab_id).await.ok()?
                }
            };
            // Nothing follows a settled state.
            let sent = if SETTLED.contains(&lab.status.as_str()) { FRAMES } else { sent + 1 };
            Some((Ok(event(&lab)), (None, sent)))
        }
    });
    Ok(([("cache-control", "no-cache"), ("x-accel-buffering", "no")], Sse::new(events)))
}
