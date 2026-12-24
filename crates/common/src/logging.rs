//! JSON log lines on standard output.
use tracing_subscriber::EnvFilter;

/// `level` is a name such as `INFO`, or a filter such as `info,cyberlab_api=debug`.
pub fn init(level: &str) {
    let filter =
        EnvFilter::try_new(level.to_lowercase().replace("warning", "warn")).unwrap_or_else(|_| EnvFilter::new("info"));
    // A second call (in tests) keeps the first subscriber.
    let _ = tracing_subscriber::fmt()
        .json()
        .flatten_event(true)
        .with_current_span(true)
        .with_span_list(false)
        .with_env_filter(filter)
        .try_init();
}
