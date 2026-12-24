//! WireGuard access. Without a configured gate, development shows a preview and production refuses.
use crate::auth::{Can, to};
use crate::error::Answer;
use crate::extract::{Json, Query};
use crate::state::App;
use axum::extract::State;
use axum::http::StatusCode;
use axum::http::header::{CACHE_CONTROL, CONTENT_DISPOSITION, CONTENT_TYPE};
use axum::response::IntoResponse;
use cyberlab_domain::vpn::{self as rules, VPNPeerRegisterIn};
use cyberlab_domain::{Error, Result, Validate};
use cyberlab_store::Actor;
use cyberlab_store::vpn::{self, VPNPeerOut};
use serde::{Deserialize, Serialize};
use utoipa::{IntoParams, ToSchema};
use utoipa_axum::{router::OpenApiRouter, routes};

type Learner = Can<to::ChallengeView>;

pub fn routes() -> OpenApiRouter<App> {
    OpenApiRouter::new()
        .routes(routes!(get_peer, register_peer, revoke_peer))
        .routes(routes!(get_config))
        .routes(routes!(download_config))
}

/// Production must never hand out access that no server knows.
fn ensure_available(app: &App) -> Result<()> {
    if app.settings.is_production() && app.wireguard.is_none() {
        return Err(Error::unavailable("WireGuard server peer controller is not configured in production."));
    }
    Ok(())
}

/// The endpoint and the public key of the server.
fn server(app: &App) -> Result<(&str, &str)> {
    let settings = &app.settings.wireguard;
    if !rules::valid_endpoint(&settings.endpoint) {
        return Err(Error::unavailable("Invalid or missing WireGuard server endpoint"));
    }
    if !rules::valid_public_key(&settings.server_public_key) {
        return Err(Error::unavailable("Invalid WireGuard server public key"));
    }
    Ok((&settings.endpoint, &settings.server_public_key))
}

#[utoipa::path(get, path = "/vpn/peer", tag = "vpn", responses((status = 200, body = Option<VPNPeerOut>)))]
async fn get_peer(user: Learner, State(app): State<App>) -> Answer<Json<Option<VPNPeerOut>>> {
    ensure_available(&app)?;
    Ok(Json(vpn::active(&app.db, user.id).await?))
}

#[utoipa::path(post, path = "/vpn/peer", tag = "vpn", responses((status = 200, body = VPNPeerOut), (status = 409)))]
async fn register_peer(
    user: Learner,
    State(app): State<App>,
    Json(data): Json<VPNPeerRegisterIn>,
) -> Answer<Json<VPNPeerOut>> {
    ensure_available(&app)?;
    if app.wireguard.is_some() {
        server(&app)?;
    }
    let key = match data.client_public_key {
        Some(key) if rules::valid_public_key(&key) => key,
        Some(_) => return Err(Error::invalid("Invalid WireGuard client public key").into()),
        None if app.wireguard.is_some() => {
            let text = "Register a client-generated public key or download a generated config.";
            return Err(Error::invalid(text).into());
        }
        None => rules::generate_keypair().1,
    };
    Ok(Json(vpn::register(&app.db, &user, app.wireguard.as_ref(), Some(&key)).await?.0))
}

#[utoipa::path(delete, path = "/vpn/peer", tag = "vpn", responses((status = 204)))]
async fn revoke_peer(user: Learner, State(app): State<App>) -> Answer<StatusCode> {
    ensure_available(&app)?;
    vpn::revoke(&app.db, &user, app.wireguard.as_ref()).await?;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
struct ConfigQuery {
    /// Refused: a private key cannot be computed from a public key.
    public_key: Option<String>,
}
impl Validate for ConfigQuery {}

#[derive(Serialize, ToSchema)]
struct VPNConfigOut {
    config_text: String,
    allocated_ip: String,
    server_endpoint: String,
    server_public_key: String,
    allowed_ips: String,
    dns: Option<String>,
}

/// Creates a key pair and registers it. The private key exists only in this answer.
async fn create_config(app: &App, actor: &Actor, query: &ConfigQuery) -> Result<VPNConfigOut> {
    ensure_available(app)?;
    let (endpoint, server_key) = server(app)?;
    if query.public_key.is_some() {
        return Err(Error::conflict("A client private key cannot be recovered from a supplied public key."));
    }
    let lost = "The existing peer's private key cannot be recovered; revoke and register anew.";
    if vpn::active(&app.db, actor.id).await?.is_some() {
        return Err(Error::conflict(lost));
    }
    let (private_key, public_key) = rules::generate_keypair();
    let gate = app.wireguard.as_ref();
    let (peer, new) = vpn::register(&app.db, actor, gate, Some(&public_key)).await?;
    if !new {
        return Err(Error::conflict(lost));
    }
    let config_text = rules::client_config(&private_key, &peer.allocated_ip, server_key, endpoint, gate.is_some());
    Ok(VPNConfigOut {
        config_text,
        allocated_ip: peer.allocated_ip,
        server_endpoint: endpoint.to_owned(),
        server_public_key: server_key.to_owned(),
        allowed_ips: rules::ALLOWED_SUBNETS.join(", "),
        dns: None,
    })
}

#[utoipa::path(get, path = "/vpn/config", tag = "vpn", params(ConfigQuery), responses((status = 200, body = VPNConfigOut), (status = 409), (status = 503)))]
async fn get_config(user: Learner, State(app): State<App>, Query(q): Query<ConfigQuery>) -> Answer<impl IntoResponse> {
    Ok(([(CACHE_CONTROL, "no-store")], Json(create_config(&app, &user, &q).await?)))
}

#[utoipa::path(get, path = "/vpn/download", tag = "vpn", params(ConfigQuery), responses((status = 200, body = String, content_type = "application/x-wireguard-profile"), (status = 409), (status = 503)))]
async fn download_config(
    user: Learner,
    State(app): State<App>,
    Query(q): Query<ConfigQuery>,
) -> Answer<impl IntoResponse> {
    let headers = [
        (CONTENT_TYPE, "application/x-wireguard-profile"),
        (CONTENT_DISPOSITION, "attachment; filename=\"cyberlab-vpn.conf\""),
        (CACHE_CONTROL, "no-store"),
    ];
    Ok((headers, create_config(&app, &user, &q).await?.config_text))
}
