use crate::auth::{Can, to};
use crate::error::Answer;
use crate::extract::{Json, Path, Query};
use crate::state::App;
use axum::extract::State;
use axum::extract::ws::{CloseFrame, Message, WebSocket, WebSocketUpgrade};
use axum::http::header::CACHE_CONTROL;
use axum::http::{HeaderMap, StatusCode};
use axum::response::IntoResponse;
use axum::response::sse::{Event, Sse};
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use bytes::Bytes;
use chrono::Utc;
use cyberlab_domain::labs::{LabExtendIn, SETTLED};
use cyberlab_domain::{Error, Result, Validate, Violations};
use cyberlab_store::db::Js;
use cyberlab_store::labs::{self, Lab, LabAdminOut, LabOut};
use cyberlab_store::{Actor, audit};
use futures_util::{SinkExt, Stream, StreamExt, stream};
use hmac::{Hmac, Mac};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};
use sha2::Sha256;
use std::convert::Infallible;
use std::time::Duration;
use subtle::ConstantTimeEq;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use utoipa::{IntoParams, ToSchema};
use utoipa_axum::{router::OpenApiRouter, routes};
use uuid::Uuid;

type HmacSha256 = Hmac<Sha256>;
const TICKET_SECONDS: i64 = 30;
const TICKET_PREFIX: &[u8] = b"cyberlab-terminal-ticket:";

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
        .routes(routes!(terminal_ticket))
        .routes(routes!(admin_list_labs))
}

pub fn stream() -> OpenApiRouter<App> {
    OpenApiRouter::new().routes(routes!(lab_events)).route("/labs/{lab_id}/terminal", axum::routing::get(lab_terminal))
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

#[derive(Serialize, ToSchema)]
struct TerminalTicketOut {
    ticket: String,
    expires_in_seconds: i64,
}

#[derive(Deserialize)]
struct TerminalQuery {
    ticket: String,
}
impl Validate for TerminalQuery {}

#[derive(Deserialize)]
struct ResizeFrame {
    #[serde(rename = "type")]
    kind: String,
    cols: u16,
    rows: u16,
}

fn sign_ticket(secret: &str, lab_id: Uuid, user_id: Uuid, exp: i64) -> Result<String> {
    let encoded = URL_SAFE_NO_PAD.encode(format!("{lab_id}:{user_id}:{exp}").as_bytes());
    let mut mac =
        HmacSha256::new_from_slice(secret.as_bytes()).map_err(|_| Error::internal("Terminal ticket signing failed"))?;
    mac.update(TICKET_PREFIX);
    mac.update(encoded.as_bytes());
    Ok(format!("{encoded}.{}", hex::encode(mac.finalize().into_bytes())))
}

fn verify_ticket(secret: &str, ticket: &str, expected_lab: Uuid) -> Result<Uuid> {
    let bad = || Error::unauthorized("Invalid or expired terminal ticket");
    let (encoded, sig) = ticket.split_once('.').ok_or_else(bad)?;
    let mut mac =
        HmacSha256::new_from_slice(secret.as_bytes()).map_err(|_| Error::internal("Terminal ticket check failed"))?;
    mac.update(TICKET_PREFIX);
    mac.update(encoded.as_bytes());
    let expected = hex::encode(mac.finalize().into_bytes());
    if !bool::from(sig.as_bytes().ct_eq(expected.as_bytes())) {
        return Err(bad());
    }
    let decoded = URL_SAFE_NO_PAD.decode(encoded.as_bytes()).map_err(|_| bad())?;
    let text = std::str::from_utf8(&decoded).map_err(|_| bad())?;
    let mut parts = text.split(':');
    let (Some(lab), Some(user), Some(exp), None) = (parts.next(), parts.next(), parts.next(), parts.next()) else {
        return Err(bad());
    };
    let lab_id = Uuid::parse_str(lab).map_err(|_| bad())?;
    let user_id = Uuid::parse_str(user).map_err(|_| bad())?;
    let exp = exp.parse::<i64>().map_err(|_| bad())?;
    if lab_id != expected_lab || exp < Utc::now().timestamp() {
        return Err(bad());
    }
    Ok(user_id)
}

fn ensure_terminal_ready(lab: &Lab) -> Result<()> {
    if !lab.is("running") {
        return Err(Error::conflict("Lab must be running to open a terminal"));
    }
    if lab.expires_at.is_some_and(|at| at <= Utc::now()) {
        return Err(Error::conflict("Lab session has expired"));
    }
    if lab.provider != "docker" {
        return Err(Error::bad_request("Web terminal is only supported for Docker labs"));
    }
    if lab.provider_ref.is_none() {
        return Err(Error::unavailable("Lab provider reference is missing"));
    }
    Ok(())
}

/// Mints a short-lived ticket for opening the interactive WebSocket terminal of a running lab.
#[utoipa::path(post, path = "/labs/{lab_id}/terminal/ticket", tag = "labs", responses((status = 200, body = TerminalTicketOut), (status = 400), (status = 404), (status = 409), (status = 503)))]
async fn terminal_ticket(user: Learner, State(app): State<App>, Path(lab_id): Path<Uuid>) -> Answer<impl IntoResponse> {
    let lab = app.labs.accessible(&user, lab_id).await?;
    ensure_terminal_ready(&lab)?;
    let exp = Utc::now().timestamp() + TICKET_SECONDS;
    let ticket = sign_ticket(app.settings.app_secret.expose(), lab_id, user.id, exp)?;
    Ok(([(CACHE_CONTROL, "no-store")], Json(TerminalTicketOut { ticket, expires_in_seconds: TICKET_SECONDS })))
}

async fn lab_terminal(
    State(app): State<App>,
    Path(lab_id): Path<Uuid>,
    Query(q): Query<TerminalQuery>,
    ws: WebSocketUpgrade,
) -> Answer<axum::response::Response> {
    let user_id = verify_ticket(app.settings.app_secret.expose(), &q.ticket, lab_id)?;
    let mut client = app.db.get().await?;
    let row = client
        .query_opt("SELECT is_active, roles FROM users WHERE id = $1", &[&user_id])
        .await
        .map_err(Error::from)?
        .ok_or_else(|| Error::unauthorized("Invalid or expired terminal ticket"))?;
    let is_active: bool = row.try_get(0).map_err(Error::from)?;
    if !is_active {
        return Err(Error::forbidden("Account suspended — contact an administrator").into());
    }
    let roles: Js<Vec<String>> = row.try_get(1).map_err(Error::from)?;
    let actor = Actor { id: user_id, roles: roles.0, ip: None };
    let lab = app.labs.accessible(&actor, lab_id).await?;
    ensure_terminal_ready(&lab)?;
    let tx = client.transaction().await.map_err(Error::from)?;
    audit::write(&tx, "lab.terminal.open", Some(user_id), Some(&lab_id.to_string()), None, None).await?;
    tx.commit().await.map_err(Error::from)?;
    drop(client);

    let session = app.labs.open_terminal(&lab).await?;
    let remaining = lab
        .expires_at
        .map(|at| (at - Utc::now()).to_std().unwrap_or(Duration::ZERO))
        .unwrap_or(Duration::from_secs(4 * 3600));
    let deadline = tokio::time::Instant::now() + remaining;

    Ok(ws.on_upgrade(move |socket| relay_terminal(app, socket, session, deadline)))
}

async fn relay_terminal(
    app: App,
    socket: WebSocket,
    session: cyberlab_labs::docker::TerminalSession,
    deadline: tokio::time::Instant,
) {
    let exec_id = session.exec_id;
    let (mut ws_tx, mut ws_rx) = socket.split();
    if !session.initial.is_empty() && ws_tx.send(Message::Binary(Bytes::from(session.initial))).await.is_err() {
        return;
    }
    let (mut pty_rx, mut pty_tx) = session.stream.into_split();
    let mut stopping = app.stopping.clone();
    let mut buf = [0u8; 4096];
    let close_reason = loop {
        tokio::select! {
            read = pty_rx.read(&mut buf) => match read {
                Ok(0) | Err(_) => break Some("Shell session ended"),
                Ok(n) => {
                    if ws_tx.send(Message::Binary(Bytes::copy_from_slice(&buf[..n]))).await.is_err() {
                        break None;
                    }
                }
            },
            incoming = ws_rx.next() => match incoming {
                Some(Ok(Message::Binary(data))) => {
                    if pty_tx.write_all(&data).await.is_err() {
                        break Some("Shell session ended");
                    }
                }
                Some(Ok(Message::Text(text))) => {
                    if let Ok(frame) = serde_json::from_str::<ResizeFrame>(&text)
                        && frame.kind == "resize"
                    {
                        let _ = app.labs.resize_terminal(&exec_id, frame.cols, frame.rows).await;
                    } else if pty_tx.write_all(text.as_bytes()).await.is_err() {
                        break Some("Shell session ended");
                    }
                }
                Some(Ok(Message::Close(_))) | None => break None,
                Some(Ok(_)) => {}
                Some(Err(_)) => break None,
            },
            _ = async {
                loop {
                    if *stopping.borrow() {
                        break;
                    }
                    if stopping.changed().await.is_err() {
                        break;
                    }
                }
            } => break Some("Server is restarting"),
            () = tokio::time::sleep_until(deadline) => break Some("Lab expired"),
        }
    };
    if let Some(reason) = close_reason {
        let _ = ws_tx.send(Message::Close(Some(CloseFrame { code: 1000, reason: reason.into() }))).await;
    }
    let _ = ws_tx.close().await;
}
