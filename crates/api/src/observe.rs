//! Request IDs, one log line for each request, and Prometheus metrics.
use crate::error::answer;
use crate::state::App;
use axum::body::Body;
use axum::extract::{MatchedPath, Request, State};
use axum::http::{HeaderValue, StatusCode, header::CONTENT_TYPE};
use axum::middleware::Next;
use axum::response::{IntoResponse, Response};
use cyberlab_domain::labs::STATUSES;
use std::collections::BTreeMap;
use std::fmt::Write;
use std::sync::atomic::{AtomicI64, Ordering};
use std::sync::{Mutex, PoisonError};
use std::time::{Duration, Instant};
use tracing::Instrument;

const BUCKETS: [f64; 11] = [0.005, 0.01, 0.025, 0.05, 0.1, 0.25, 0.5, 1.0, 2.5, 5.0, 10.0];
const HEADER: &str = "x-request-id";

#[derive(Default)]
struct Series {
    buckets: [u64; BUCKETS.len()],
    count: u64,
    seconds: f64,
}

#[derive(Default)]
pub struct Metrics {
    series: Mutex<BTreeMap<(String, String, u16), Series>>,
    active: AtomicI64,
}

impl Metrics {
    fn record(&self, method: &str, route: &str, status: u16, seconds: f64) {
        let mut all = self.series.lock().unwrap_or_else(PoisonError::into_inner);
        let series = all.entry((method.to_owned(), route.to_owned(), status)).or_default();
        series.count += 1;
        series.seconds += seconds;
        for (count, limit) in series.buckets.iter_mut().zip(BUCKETS) {
            *count += u64::from(seconds <= limit);
        }
    }

    pub fn render(&self, labs: Option<&[(String, i64)]>) -> String {
        let mut out = String::from(
            "# HELP cyberlab_http_requests_total HTTP requests by method, route and status.\n\
             # TYPE cyberlab_http_requests_total counter\n",
        );
        let all = self.series.lock().unwrap_or_else(PoisonError::into_inner);
        let labels = |(method, route, status): &(String, String, u16)| {
            format!("method=\"{method}\",path=\"{route}\",status=\"{status}\"")
        };
        // Writing to a String cannot fail.
        for (key, series) in &*all {
            let _ = writeln!(out, "cyberlab_http_requests_total{{{}}} {}", labels(key), series.count);
        }
        out.push_str("# TYPE cyberlab_http_request_duration_seconds histogram\n");
        for (key, series) in &*all {
            let name = "cyberlab_http_request_duration_seconds";
            let labels = labels(key);
            for (count, limit) in series.buckets.iter().zip(BUCKETS) {
                let _ = writeln!(out, "{name}_bucket{{{labels},le=\"{limit}\"}} {count}");
            }
            let _ = writeln!(out, "{name}_bucket{{{labels},le=\"+Inf\"}} {}", series.count);
            let _ = writeln!(out, "{name}_sum{{{labels}}} {}", series.seconds);
            let _ = writeln!(out, "{name}_count{{{labels}}} {}", series.count);
        }
        let _ = writeln!(
            out,
            "# TYPE cyberlab_http_requests_active gauge\ncyberlab_http_requests_active {}",
            self.active.load(Ordering::Relaxed)
        );
        // Without an answer from the database, no value is better than a false zero.
        let Some(labs) = labs else { return out };
        let count = |status: &str| labs.iter().find(|(name, _)| name == status).map_or(0, |(_, count)| *count);
        out.push_str("# TYPE cyberlab_lab_instances gauge\n");
        for status in STATUSES {
            let _ = writeln!(out, "cyberlab_lab_instances{{status=\"{status}\"}} {}", count(status));
        }
        let _ = writeln!(
            out,
            "# TYPE cyberlab_lab_provisioning_failures gauge\ncyberlab_lab_provisioning_failures {}",
            count("failed")
        );
        out
    }
}

/// Counts a request until its answer is ready, also when the caller goes away.
struct Active<'a>(&'a AtomicI64);
impl<'a> Active<'a> {
    fn new(counter: &'a AtomicI64) -> Self {
        counter.fetch_add(1, Ordering::Relaxed);
        Self(counter)
    }
}
impl Drop for Active<'_> {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::Relaxed);
    }
}

fn request_id(request: &Request) -> String {
    let given = request.headers().get(HEADER).and_then(|value| value.to_str().ok());
    let safe = |id: &&str| (1..=128).contains(&id.len()) && id.bytes().all(|b| b.is_ascii_graphic());
    given.filter(safe).map(str::to_owned).unwrap_or_else(|| cyberlab_domain::text::random_hex(8))
}

pub async fn observe(State(app): State<App>, request: Request, next: Next) -> Response {
    let started = Instant::now();
    let _active = Active::new(&app.metrics.active);
    let id = request_id(&request);
    let method = request.method().to_string();
    let path = request.uri().path().to_owned();
    // The route, not the address: IDs would create a new series for every person.
    let route = request.extensions().get::<MatchedPath>().map_or("unmatched", MatchedPath::as_str).to_owned();
    let span = tracing::info_span!("request", request_id = %id);
    let mut response = next.run(request).instrument(span.clone()).await;
    let elapsed = started.elapsed();
    let status = response.status().as_u16();
    app.metrics.record(&method, &route, status, elapsed.as_secs_f64());
    span.in_scope(|| {
        let duration_ms = (elapsed.as_secs_f64() * 10_000.0).round() / 10.0;
        tracing::info!(target: "cyberlab::access", method, path, status_code = status, duration_ms, "http_request");
    });
    if let Ok(value) = HeaderValue::from_str(&id) {
        response.headers_mut().insert(HEADER, value);
    }
    response
}

/// Ends a request that takes too long. Its database work is rolled back.
pub async fn deadline(State(limit): State<Duration>, request: Request, next: Next) -> Response {
    match tokio::time::timeout(limit, next.run(request)).await {
        Ok(response) => response,
        Err(_) => {
            tracing::warn!(seconds = limit.as_secs(), "request took too long");
            answer(StatusCode::GATEWAY_TIMEOUT, "The request took too long")
        }
    }
}

/// Errors made by the router or a layer have no JSON body yet.
pub async fn shape(request: Request, next: Next) -> Response {
    let response = next.run(request).await;
    let status = response.status();
    let detail = match status {
        StatusCode::METHOD_NOT_ALLOWED => "Method Not Allowed",
        StatusCode::PAYLOAD_TOO_LARGE => "Request body is too large",
        _ => return response,
    };
    if response.headers().get(CONTENT_TYPE).is_some_and(|value| value == "application/json") {
        return response;
    }
    let (mut parts, _) = response.into_parts();
    parts.headers.remove(axum::http::header::CONTENT_LENGTH);
    parts.headers.insert(CONTENT_TYPE, HeaderValue::from_static("application/json"));
    let body = serde_json::json!({"detail": detail}).to_string();
    Response::from_parts(parts, Body::from(body))
}

pub fn panicked(_: Box<dyn std::any::Any + Send>) -> Response {
    tracing::error!("a request handler panicked");
    answer(StatusCode::INTERNAL_SERVER_ERROR, "Internal server error").into_response()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn buckets_are_cumulative_and_labels_are_routes() {
        let metrics = Metrics::default();
        metrics.record("GET", "/api/v1/labs/{lab_id}/status", 200, 0.03);
        metrics.record("GET", "/api/v1/labs/{lab_id}/status", 200, 20.0);
        let text = metrics.render(Some(&[("failed".into(), 2)]));
        let line = |le: &str, count: u8| {
            format!(
                "seconds_bucket{{method=\"GET\",path=\"/api/v1/labs/{{lab_id}}/status\",status=\"200\",le=\"{le}\"}} \
                 {count}\n"
            )
        };
        assert!(text.contains(&line("0.025", 0)) && text.contains(&line("0.05", 1)) && text.contains(&line("+Inf", 2)));
        assert!(text.contains("cyberlab_lab_provisioning_failures 2\n"));
    }
}
