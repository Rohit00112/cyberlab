//! The routes. A handler takes its permission first, so a caller without it learns nothing about the rest.
mod competitions;
mod content;
mod labs;
mod people;
mod practice;
mod research;
mod system;
mod templates;
mod vpn;

use crate::state::App;
use axum::extract::DefaultBodyLimit;
use axum::middleware::from_fn_with_state;
use cyberlab_domain::{Validate, Violations};
use serde::Deserialize;
use std::time::Duration;
use utoipa::openapi::security::{HttpAuthScheme, HttpBuilder, SecurityRequirement, SecurityScheme};
use utoipa::{IntoParams, OpenApi};
use utoipa_axum::router::OpenApiRouter;

/// `limit` up to 200, 50 when absent.
#[derive(Debug, Default, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct Page {
    #[param(minimum = 1, maximum = 200, default = 50)]
    pub limit: Option<i64>,
    #[param(minimum = 0, default = 0)]
    pub offset: Option<i64>,
}

impl Page {
    pub fn limit(&self) -> i64 {
        self.limit.unwrap_or(50)
    }
    pub fn offset(&self) -> i64 {
        self.offset.unwrap_or(0)
    }
}

pub fn check_page(v: &mut Violations, limit: Option<i64>, offset: Option<i64>) {
    limit.inspect(|limit| v.number("limit", limit, 1..=200));
    offset.inspect(|offset| v.number("offset", offset, 0..=i64::from(i32::MAX)));
}

impl Validate for Page {
    fn validate(&self, v: &mut Violations) {
        check_page(v, self.limit, self.offset);
    }
}

/// A request that waits for a lab machine: a Proxmox template may need 15 minutes to start.
const LAB_TIME: Duration = Duration::from_secs(20 * 60);
const TIME: Duration = Duration::from_secs(30);

#[derive(OpenApi)]
#[openapi(info(title = "IIC CyberLab API", description = "Errors have the form `{\"detail\": …}`."))]
struct Document;

/// All routes with their description.
pub fn all() -> (axum::Router<App>, utoipa::openapi::OpenApi) {
    let normal = OpenApiRouter::new()
        .merge(people::routes())
        .merge(practice::routes())
        .merge(content::routes())
        .merge(competitions::routes())
        .merge(research::routes())
        .merge(templates::routes())
        .merge(vpn::routes())
        .merge(labs::quick())
        .merge(system::routes())
        .layer(from_fn_with_state(TIME, crate::observe::deadline));
    let slow = labs::slow().layer(from_fn_with_state(LAB_TIME, crate::observe::deadline));
    // Streams end by themselves.
    let api = normal.merge(slow).merge(labs::stream()).merge(people::stream());
    let router = OpenApiRouter::with_openapi(Document::openapi()).nest("/api/v1", api).merge(system::metrics_route());
    let (router, mut document) = router.split_for_parts();
    let bearer = SecurityScheme::Http(HttpBuilder::new().scheme(HttpAuthScheme::Bearer).bearer_format("JWT").build());
    document.components.get_or_insert_default().add_security_scheme("bearer", bearer);
    document.security = Some(vec![SecurityRequirement::new("bearer", [] as [&str; 0])]);
    (router.layer(DefaultBodyLimit::max(1024 * 1024)), document)
}
