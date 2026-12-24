//! Who is calling: verifies Keycloak access tokens and derives permissions from their roles.
use crate::error::Failure;
use crate::state::App;
use axum::extract::{ConnectInfo, FromRequestParts, OptionalFromRequestParts};
use axum::http::header::AUTHORIZATION;
use axum::http::request::Parts;
use chrono::{DateTime, Utc};
use cyberlab_common::Settings;
use cyberlab_domain::{Error, Kind, Permission, Result};
use cyberlab_store::{Actor, users};
use jsonwebtoken::jwk::JwkSet;
use jsonwebtoken::{Algorithm, DecodingKey, Validation, decode, decode_header};
use serde::Deserialize;
use std::marker::PhantomData;
use std::net::SocketAddr;
use std::ops::Deref;
use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::sync::RwLock;

const KEYS_LIVE: Duration = Duration::from_secs(300);
/// A wrong token may trigger a new download of the keys, but not more often than this.
const KEYS_REST: Duration = Duration::from_secs(10);
const AUDIENCES: [&str; 3] = ["api", "web", "account"];

struct Keys {
    set: JwkSet,
    loaded: Instant,
}

pub struct Verifier {
    http: reqwest::Client,
    issuer: String,
    discovery: String,
    internal: String,
    validation: Validation,
    keys: RwLock<Option<Arc<Keys>>>,
}

#[derive(Deserialize)]
struct Discovery {
    jwks_uri: String,
}

#[derive(Deserialize, Default)]
struct Access {
    #[serde(default)]
    roles: Vec<String>,
}

#[derive(Deserialize)]
#[serde(untagged)]
enum Audience {
    One(String),
    Many(Vec<String>),
}

#[derive(Deserialize)]
struct Claims {
    sub: String,
    exp: i64,
    aud: Option<Audience>,
    email: Option<String>,
    name: Option<String>,
    preferred_username: Option<String>,
    #[serde(default)]
    realm_access: Access,
}

impl Verifier {
    pub fn new(settings: &Settings) -> Result<Self> {
        let mut validation = Validation::new(Algorithm::RS256);
        validation.leeway = 0;
        validation.validate_nbf = true;
        // Checked below, because a token without an audience is accepted.
        validation.validate_aud = false;
        validation.set_issuer(&[&settings.oidc_issuer_url]);
        validation.set_required_spec_claims(&["exp", "iss", "sub"]);
        let discovery = settings.oidc_well_known_url.clone();
        Ok(Self {
            http: reqwest::Client::builder().timeout(Duration::from_secs(5)).build()?,
            issuer: settings.oidc_issuer_url.trim_end_matches('/').to_owned(),
            internal: discovery.trim_end_matches("/.well-known/openid-configuration").to_owned(),
            discovery,
            validation,
            keys: RwLock::new(None),
        })
    }

    async fn load(&self) -> Result<JwkSet> {
        let discovery: Discovery = self.http.get(&self.discovery).send().await?.error_for_status()?.json().await?;
        // Keycloak names its public address, which is not always reachable from here.
        let url = discovery.jwks_uri.replace(&self.issuer, &self.internal);
        Ok(self.http.get(url).send().await?.error_for_status()?.json().await?)
    }

    async fn keys(&self, max_age: Duration) -> Result<Arc<Keys>> {
        let fresh = |keys: &Option<Arc<Keys>>| keys.as_ref().filter(|k| k.loaded.elapsed() < max_age).cloned();
        if let Some(keys) = fresh(&*self.keys.read().await) {
            return Ok(keys);
        }
        // The lock is held during the download, so parallel requests wait for one download.
        let mut slot = self.keys.write().await;
        if let Some(keys) = fresh(&slot) {
            return Ok(keys);
        }
        let keys = Arc::new(Keys { set: self.load().await?, loaded: Instant::now() });
        *slot = Some(keys.clone());
        Ok(keys)
    }

    fn check(&self, token: &str, keys: &JwkSet) -> Result<Claims> {
        let id = decode_header(token)?.kid;
        let known = id.and_then(|id| keys.find(&id));
        let key = known.or(keys.keys.first()).ok_or_else(|| Error::internal("the identity provider has no keys"))?;
        let claims = decode::<Claims>(token, &DecodingKey::from_jwk(key)?, &self.validation)?.claims;
        let accepted = match &claims.aud {
            None => false,
            Some(Audience::One(name)) => AUDIENCES.contains(&name.as_str()),
            Some(Audience::Many(names)) => names.iter().any(|name| AUDIENCES.contains(&name.as_str())),
        };
        if accepted { Ok(claims) } else { Err(Error::unauthorized("Unexpected token audience")) }
    }

    async fn verify(&self, token: &str) -> Result<Claims> {
        let claims = match self.check(token, &self.keys(KEYS_LIVE).await?.set) {
            Ok(claims) => Ok(claims),
            // The identity provider may have changed its keys.
            Err(_) => self.check(token, &self.keys(KEYS_REST).await?.set),
        };
        claims.map_err(|error| Error::unauthorized("Invalid token").because(format!("{error:?}")))
    }
}

pub struct User {
    pub actor: Actor,
    pub subject: String,
    pub email: Option<String>,
    pub display_name: Option<String>,
    pub token_ends: DateTime<Utc>,
}

/// The address of the caller. Behind our proxy the last entry is the one the proxy added.
fn address(parts: &Parts, app: &App) -> Option<String> {
    if app.settings.trust_proxy_headers {
        let last = parts.headers.get_all("x-forwarded-for").iter().next_back().and_then(|value| value.to_str().ok());
        if let Some(ip) = last.and_then(|list| list.rsplit(',').next()?.trim().parse::<std::net::IpAddr>().ok()) {
            return Some(ip.to_string());
        }
    }
    parts.extensions.get::<ConnectInfo<SocketAddr>>().map(|info| info.0.ip().to_string())
}

impl FromRequestParts<App> for User {
    type Rejection = Failure;
    async fn from_request_parts(parts: &mut Parts, app: &App) -> Result<Self, Failure> {
        let header = parts.headers.get(AUTHORIZATION).and_then(|value| value.to_str().ok());
        let token = header
            .and_then(|value| value.split_once(' '))
            .filter(|(scheme, _)| scheme.eq_ignore_ascii_case("bearer"))
            .map(|(_, token)| token.trim())
            .filter(|token| !token.is_empty())
            .ok_or_else(|| Error::unauthorized("Not authenticated"))?;
        let claims = app.verifier.verify(token).await?;
        let mut roles = claims.realm_access.roles;
        roles.sort_unstable();
        roles.dedup();
        let identity = users::Identity {
            subject: claims.sub,
            email: claims.email,
            name: claims.name.or(claims.preferred_username),
            roles,
        };
        let local = users::sync(&app.db, &identity).await?;
        if !local.is_active {
            return Err(Error::forbidden("Account suspended — contact an administrator").into());
        }
        Ok(Self {
            actor: Actor { id: local.id, roles: identity.roles, ip: address(parts, app) },
            subject: identity.subject,
            email: local.email,
            display_name: local.display_name,
            token_ends: DateTime::from_timestamp(claims.exp, 0).unwrap_or_default(),
        })
    }
}

/// For public pages: nobody, or somebody with a valid token.
impl OptionalFromRequestParts<App> for User {
    type Rejection = Failure;
    async fn from_request_parts(parts: &mut Parts, app: &App) -> Result<Option<Self>, Failure> {
        match <Self as FromRequestParts<App>>::from_request_parts(parts, app).await {
            Ok(user) => Ok(Some(user)),
            Err(Failure(error)) if error.kind == Kind::Unauthorized => Ok(None),
            Err(error) => Err(error),
        }
    }
}

/// A caller with a permission. Name it before the other arguments, so that it is checked first.
pub struct Can<P>(pub User, PhantomData<P>);

pub trait Needs: Send {
    const PERMISSION: Permission;
}

macro_rules! needs {
    ($($name:ident),* $(,)?) => {
        /// One type for each permission that a route can ask for.
        pub mod to {
            $(pub struct $name;
            impl super::Needs for $name {
                const PERMISSION: super::Permission = super::Permission::$name;
            })*
        }
    };
}
needs! {
    ChallengeView, ChallengeCreate, ChallengeEdit, ChallengePublish, ChallengeAttempt, SubmissionCreate,
    SubmissionReview, AnalyticsView, AnalyticsResearch, AuditView, LabLaunch, LabAdmin, CompetitionCreate,
    CompetitionManage, SkillView, SkillManage, BadgeView, BadgeManage, PathManage, UserView, UserManage,
}

impl<P> Deref for Can<P> {
    type Target = Actor;
    fn deref(&self) -> &Actor {
        &self.0.actor
    }
}

impl<P: Needs> FromRequestParts<App> for Can<P> {
    type Rejection = Failure;
    async fn from_request_parts(parts: &mut Parts, app: &App) -> Result<Self, Failure> {
        let user = <User as FromRequestParts<App>>::from_request_parts(parts, app).await?;
        user.actor.require(P::PERMISSION)?;
        Ok(Self(user, PhantomData))
    }
}
