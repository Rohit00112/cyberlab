//! Path, query and body values. A wrong value is answered with 422 and the place of the problem.
use crate::error::Failure;
use axum::body::Bytes;
use axum::extract::{FromRequest, FromRequestParts, RawPathParams, Request};
use axum::http::StatusCode;
use axum::http::request::Parts;
use axum::response::{IntoResponse, Response};
use cyberlab_domain::validate::Violation;
use cyberlab_domain::{Error, Validate, Violations};
use serde::de::DeserializeOwned;
use serde_path_to_error::{Path as Place, Segment};

pub struct Path<T>(pub T);
pub struct Query<T>(pub T);
/// A checked request body, or an answer.
pub struct Json<T>(pub T);

impl<T: serde::Serialize> IntoResponse for Json<T> {
    fn into_response(self) -> Response {
        axum::Json(self.0).into_response()
    }
}

fn wrong(loc: Vec<String>, kind: &'static str, msg: impl Into<String>) -> Failure {
    Failure(Error::violations(vec![Violation { loc, msg: msg.into(), kind }]))
}

/// Names the field of a serde problem, in the form `["body", "hints", "0"]`.
fn misfit(origin: &str, place: &Place, message: &str) -> Failure {
    let mut loc = vec![origin.to_owned()];
    loc.extend(place.iter().filter_map(|segment| match segment {
        Segment::Seq { index } => Some(index.to_string()),
        Segment::Map { key } => Some(key.clone()),
        Segment::Enum { .. } | Segment::Unknown => None,
    }));
    // The position in the text says nothing to the reader of a form.
    let message = message.split(" at line ").next().unwrap_or(message);
    if let Some(field) = message.strip_prefix("missing field `").and_then(|rest| rest.split('`').next()) {
        loc.push(field.to_owned());
        return wrong(loc, "missing", "Field required");
    }
    let kind = if message.starts_with("unknown variant") { "enum" } else { "type_error" };
    wrong(loc, kind, message)
}

fn checked<T: Validate>(origin: &str, value: T) -> Result<T, Failure> {
    let mut violations = Violations::default();
    value.validate(&mut violations);
    if violations.0.is_empty() {
        return Ok(value);
    }
    for violation in &mut violations.0 {
        origin.clone_into(&mut violation.loc[0]);
    }
    Err(Failure(Error::violations(violations.0)))
}

impl<S: Send + Sync, T: DeserializeOwned + Send> FromRequestParts<S> for Path<T> {
    type Rejection = Failure;
    async fn from_request_parts(parts: &mut Parts, state: &S) -> Result<Self, Failure> {
        if let Ok(axum::extract::Path(value)) = axum::extract::Path::<T>::from_request_parts(parts, state).await {
            return Ok(Self(value));
        }
        // Almost every value in a path is an ID.
        let params = RawPathParams::from_request_parts(parts, state).await.map_err(Error::from)?;
        let names: Vec<_> = params.iter().map(|(name, value)| (name, uuid::Uuid::parse_str(value).is_ok())).collect();
        let name = names.iter().find(|(_, id)| !id).or(names.last()).map_or("", |(name, _)| *name);
        Err(wrong(vec!["path".into(), name.into()], "value_error", "Input is not valid"))
    }
}

impl<S: Send + Sync, T: DeserializeOwned + Validate> FromRequestParts<S> for Query<T> {
    type Rejection = Failure;
    async fn from_request_parts(parts: &mut Parts, _: &S) -> Result<Self, Failure> {
        let text = parts.uri.query().unwrap_or_default();
        let source = serde_urlencoded::Deserializer::new(form_urlencoded::parse(text.as_bytes()));
        let value = serde_path_to_error::deserialize(source)
            .map_err(|error| misfit("query", error.path(), &error.inner().to_string()))?;
        checked("query", value).map(Self)
    }
}

impl<S: Send + Sync, T: DeserializeOwned + Validate> FromRequest<S> for Json<T> {
    type Rejection = Response;
    async fn from_request(request: Request, state: &S) -> Result<Self, Response> {
        let bytes = Bytes::from_request(request, state).await.map_err(|rejection| {
            let status = rejection.status();
            let text =
                if status == StatusCode::PAYLOAD_TOO_LARGE { "Request body is too large" } else { "Bad request" };
            crate::error::answer(status, text)
        })?;
        parse(&bytes).map(Self).map_err(IntoResponse::into_response)
    }
}

fn parse<T: DeserializeOwned + Validate>(bytes: &[u8]) -> Result<T, Failure> {
    if bytes.is_empty() {
        return Err(wrong(vec!["body".into()], "missing", "Field required"));
    }
    let mut source = serde_json::Deserializer::from_slice(bytes);
    let value = serde_path_to_error::deserialize(&mut source).map_err(|error| {
        if error.inner().is_data() {
            misfit("body", error.path(), &error.inner().to_string())
        } else {
            wrong(vec!["body".into()], "json_invalid", "JSON decode error")
        }
    })?;
    source.end().map_err(|_| wrong(vec!["body".into()], "json_invalid", "JSON decode error"))?;
    checked("body", value)
}
