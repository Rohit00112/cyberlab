//! The one place where an error becomes an HTTP answer: `{"detail": …}`, as the website expects.
use axum::http::{HeaderValue, StatusCode, header::WWW_AUTHENTICATE};
use axum::response::{IntoResponse, Response};
use cyberlab_domain::{Error, Kind};
use serde_json::{Value, json};

pub struct Failure(pub Error);
pub type Answer<T> = Result<T, Failure>;

impl<E: Into<Error>> From<E> for Failure {
    fn from(error: E) -> Self {
        Self(error.into())
    }
}

pub fn status(kind: Kind) -> StatusCode {
    match kind {
        Kind::BadRequest => StatusCode::BAD_REQUEST,
        Kind::Unauthorized => StatusCode::UNAUTHORIZED,
        Kind::Forbidden => StatusCode::FORBIDDEN,
        Kind::NotFound => StatusCode::NOT_FOUND,
        Kind::Conflict => StatusCode::CONFLICT,
        Kind::Gone => StatusCode::GONE,
        Kind::Invalid => StatusCode::UNPROCESSABLE_ENTITY,
        Kind::TooMany => StatusCode::TOO_MANY_REQUESTS,
        Kind::Unavailable => StatusCode::SERVICE_UNAVAILABLE,
        Kind::Internal => StatusCode::INTERNAL_SERVER_ERROR,
    }
}

pub fn answer(status: StatusCode, detail: impl Into<Value>) -> Response {
    (status, axum::Json(json!({"detail": detail.into()}))).into_response()
}

impl IntoResponse for Failure {
    fn into_response(self) -> Response {
        let error = self.0;
        let detail: Value = if error.violations.is_empty() {
            error.detail.as_ref().into()
        } else {
            let entry = |v: &cyberlab_domain::validate::Violation| json!({"type": v.kind, "loc": v.loc, "msg": v.msg});
            error.violations.iter().map(entry).collect()
        };
        match error.kind {
            Kind::Internal => tracing::error!(?error, "request failed"),
            Kind::Unavailable => tracing::warn!(?error, "request failed"),
            _ if error.source.is_some() => tracing::info!(?error, "request refused"),
            _ => {}
        }
        let mut response = answer(status(error.kind), detail);
        if error.kind == Kind::Unauthorized {
            response.headers_mut().insert(WWW_AUTHENTICATE, HeaderValue::from_static("Bearer"));
        }
        response
    }
}
