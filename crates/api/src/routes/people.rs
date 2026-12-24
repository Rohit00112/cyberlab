//! The signed-in person, user administration, the audit log and notifications.
use crate::auth::{Can, User, to};
use crate::error::Answer;
use crate::extract::{Json, Path, Query};
use crate::state::App;
use axum::extract::State;
use axum::http::StatusCode;
use axum::response::sse::{Event, KeepAlive, Sse};
use chrono::Utc;
use cyberlab_domain::content::{AdminUserUpdate, AnnouncementCreate};
use cyberlab_domain::{Validate, Violations, permissions};
use cyberlab_store::audit::{self, AuditLogOut};
use cyberlab_store::notifications::{self, AnnouncementOut, NotificationListOut, NotificationOut};
use cyberlab_store::users::{self, AdminUserOut, StudentPortfolioOut, UserProfile};
use futures_util::{Stream, stream};
use serde::{Deserialize, Serialize};
use std::convert::Infallible;
use std::time::Duration;
use tokio::sync::broadcast::error::RecvError;
use utoipa::{IntoParams, ToSchema};
use utoipa_axum::{router::OpenApiRouter, routes};
use uuid::Uuid;

pub fn routes() -> OpenApiRouter<App> {
    OpenApiRouter::new()
        .routes(routes!(me))
        .routes(routes!(logout))
        .routes(routes!(audit_logs))
        .routes(routes!(my_profile))
        .routes(routes!(portfolio))
        .routes(routes!(list_users))
        .routes(routes!(update_user))
        .routes(routes!(list_notifications))
        .routes(routes!(read_notification))
        .routes(routes!(list_announcements, create_announcement))
}

pub fn stream() -> OpenApiRouter<App> {
    OpenApiRouter::new().routes(routes!(notification_stream))
}

#[derive(Serialize, ToSchema)]
struct CurrentUser {
    id: Uuid,
    keycloak_sub: String,
    email: Option<String>,
    display_name: Option<String>,
    roles: Vec<String>,
    /// For hiding controls only. The API checks every request itself.
    permissions: Vec<&'static str>,
}

#[utoipa::path(get, path = "/auth/me", tag = "auth", responses((status = 200, body = CurrentUser)))]
async fn me(user: User) -> Json<CurrentUser> {
    Json(CurrentUser {
        id: user.actor.id,
        keycloak_sub: user.subject,
        email: user.email,
        display_name: user.display_name,
        permissions: permissions::expand(&user.actor.roles),
        roles: user.actor.roles,
    })
}

#[derive(Serialize, ToSchema)]
struct Done {
    status: &'static str,
}

/// Records the sign-out. The website ends the Keycloak session itself.
#[utoipa::path(post, path = "/auth/logout", tag = "auth", responses((status = 200, body = Done)))]
async fn logout(user: User, State(app): State<App>) -> Answer<Json<Done>> {
    users::signed_out(&app.db, &user.actor).await?;
    Ok(Json(Done { status: "ok" }))
}

#[derive(Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
struct AuditQuery {
    #[param(max_length = 64)]
    event: Option<String>,
    #[param(minimum = 1, maximum = 200, default = 50)]
    limit: Option<i64>,
    #[param(minimum = 0, default = 0)]
    offset: Option<i64>,
}
impl Validate for AuditQuery {
    fn validate(&self, v: &mut Violations) {
        self.event.as_ref().inspect(|event| v.length("event", event, 0..=64));
        super::check_page(v, self.limit, self.offset);
    }
}

#[utoipa::path(get, path = "/audit/logs", tag = "audit", params(AuditQuery), responses((status = 200, body = [AuditLogOut])))]
async fn audit_logs(
    _: Can<to::AuditView>,
    State(app): State<App>,
    Query(q): Query<AuditQuery>,
) -> Answer<Json<Vec<AuditLogOut>>> {
    let (limit, offset) = (q.limit.unwrap_or(50), q.offset.unwrap_or(0));
    Ok(Json(audit::list(&app.db, q.event.as_deref(), limit, offset).await?.0))
}

#[utoipa::path(get, path = "/users/me", tag = "users", responses((status = 200, body = UserProfile)))]
async fn my_profile(user: Can<to::ChallengeView>, State(app): State<App>) -> Answer<Json<UserProfile>> {
    Ok(Json(users::profile(&app.db, &user).await?))
}

/// A public page that proves the results of a student.
#[utoipa::path(get, path = "/users/{user_id}/portfolio", tag = "users", security(()), responses((status = 200, body = StudentPortfolioOut), (status = 404)))]
async fn portfolio(State(app): State<App>, Path(user_id): Path<Uuid>) -> Answer<Json<StudentPortfolioOut>> {
    Ok(Json(users::portfolio(&app.db, user_id).await?))
}

#[derive(Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
struct UserQuery {
    #[param(max_length = 64)]
    role: Option<String>,
    /// A part of the name or the email address.
    #[param(max_length = 120)]
    q: Option<String>,
    #[param(minimum = 1, maximum = 200, default = 50)]
    limit: Option<i64>,
    #[param(minimum = 0, default = 0)]
    offset: Option<i64>,
}
impl Validate for UserQuery {
    fn validate(&self, v: &mut Violations) {
        self.role.as_ref().inspect(|role| v.length("role", role, 0..=64));
        self.q.as_ref().inspect(|q| v.length("q", q, 0..=120));
        super::check_page(v, self.limit, self.offset);
    }
}

#[utoipa::path(get, path = "/users", tag = "users", params(UserQuery), responses((status = 200, body = [AdminUserOut])))]
async fn list_users(
    _: Can<to::UserView>,
    State(app): State<App>,
    Query(q): Query<UserQuery>,
) -> Answer<Json<Vec<AdminUserOut>>> {
    let (limit, offset) = (q.limit.unwrap_or(50), q.offset.unwrap_or(0));
    Ok(Json(users::list(&app.db, q.role.as_deref(), q.q.as_deref(), limit, offset).await?))
}

#[utoipa::path(patch, path = "/users/{user_id}", tag = "users", responses((status = 200, body = AdminUserOut), (status = 404)))]
async fn update_user(
    actor: Can<to::UserManage>,
    State(app): State<App>,
    Path(user_id): Path<Uuid>,
    Json(data): Json<AdminUserUpdate>,
) -> Answer<Json<AdminUserOut>> {
    Ok(Json(users::update(&app.db, &actor, user_id, data).await?))
}

/// Any number is accepted; the answer has 1 to 200 entries.
#[derive(Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
struct Newest {
    #[param(default = 50)]
    limit: Option<i64>,
}
impl Validate for Newest {}
impl Newest {
    fn limit(&self) -> i64 {
        self.limit.unwrap_or(50).clamp(1, 200)
    }
}

/// Own notifications and broadcasts, newest first.
#[utoipa::path(get, path = "/notifications", tag = "notifications", params(Newest), responses((status = 200, body = NotificationListOut)))]
async fn list_notifications(
    user: Can<to::ChallengeView>,
    State(app): State<App>,
    Query(q): Query<Newest>,
) -> Answer<Json<NotificationListOut>> {
    Ok(Json(notifications::list(&app.db, user.id, q.limit()).await?))
}

#[utoipa::path(post, path = "/notifications/{notification_id}/read", tag = "notifications", responses((status = 200, body = NotificationOut), (status = 404)))]
async fn read_notification(
    user: Can<to::ChallengeView>,
    State(app): State<App>,
    Path(notification_id): Path<Uuid>,
) -> Answer<Json<NotificationOut>> {
    Ok(Json(notifications::mark_read(&app.db, user.id, notification_id).await?))
}

/// New notifications as server-sent events named `notification`. The stream ends with the access
/// token, so the reader connects again with a new one.
#[utoipa::path(get, path = "/notifications/stream", tag = "notifications", responses((status = 200, body = NotificationOut, content_type = "text/event-stream")))]
async fn notification_stream(
    user: Can<to::ChallengeView>,
    State(app): State<App>,
) -> ([(&'static str, &'static str); 2], Sse<impl Stream<Item = Result<Event, Infallible>>>) {
    let left = (user.0.token_ends - Utc::now()).to_std().unwrap_or(Duration::ZERO);
    let ends = tokio::time::Instant::now() + left;
    let start = (app.live.subscribe(), app.stopping.clone(), user.id);
    let connected = stream::once(async { Ok(Event::default().event("connected").data("{}")) });
    let news = stream::unfold(start, move |(mut rows, mut stopping, reader)| async move {
        loop {
            let row = tokio::select! {
                row = rows.recv() => row,
                () = tokio::time::sleep_until(ends) => return None,
                _ = stopping.wait_for(|stop| *stop) => return None,
            };
            match row {
                Ok(row) if row.user_id.is_none_or(|owner| owner == reader) => {
                    let data = serde_json::to_string(&*row).ok()?;
                    let event = Event::default().event("notification").data(data);
                    return Some((Ok(event), (rows, stopping, reader)));
                }
                // A slow reader missed some rows. The list shows them on the next page load.
                Ok(_) | Err(RecvError::Lagged(_)) => {}
                Err(RecvError::Closed) => return None,
            }
        }
    });
    let events = futures_util::StreamExt::chain(connected, news);
    let alive = KeepAlive::new().interval(Duration::from_secs(30)).text("keepalive");
    ([("cache-control", "no-cache"), ("x-accel-buffering", "no")], Sse::new(events).keep_alive(alive))
}

#[utoipa::path(get, path = "/announcements", tag = "notifications", params(Newest), responses((status = 200, body = [AnnouncementOut])))]
async fn list_announcements(
    _: Can<to::ChallengeView>,
    State(app): State<App>,
    Query(q): Query<Newest>,
) -> Answer<Json<Vec<AnnouncementOut>>> {
    Ok(Json(notifications::announcements(&app.db, q.limit()).await?))
}

/// Publishes an announcement and notifies everybody.
#[utoipa::path(post, path = "/announcements", tag = "notifications", responses((status = 201, body = AnnouncementOut)))]
async fn create_announcement(
    user: Can<to::CompetitionManage>,
    State(app): State<App>,
    Json(data): Json<AnnouncementCreate>,
) -> Answer<(StatusCode, Json<AnnouncementOut>)> {
    Ok((StatusCode::CREATED, Json(notifications::announce(&app.db, &user, data).await?)))
}
