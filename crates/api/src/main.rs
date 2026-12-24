use cyberlab_common::{Settings, check, logging};
use std::process::ExitCode;
use tokio::net::TcpListener;
use tokio::signal::unix::{SignalKind, signal};

async fn run() -> Result<(), String> {
    let settings = Settings::from_env()?;
    logging::init(&settings.log_level);
    if settings.is_production() {
        let problems = check::verify(|name| std::env::var(name).ok());
        if !problems.is_empty() {
            return Err(format!("the settings are not safe for production:\n  {}", problems.join("\n  ")));
        }
    }
    let text = |error: std::io::Error| error.to_string();
    let db = cyberlab_store::connect(&settings).map_err(|error| format!("{error:?}"))?;
    let listener = TcpListener::bind(("0.0.0.0", settings.port)).await.map_err(text)?;
    tracing::info!(port = settings.port, "listening");
    let mut terminate = signal(SignalKind::terminate()).map_err(text)?;
    let stop = async move {
        tokio::select! {
            _ = terminate.recv() => {}
            _ = tokio::signal::ctrl_c() => {}
        }
    };
    cyberlab_api::serve(settings, db, listener, stop).await.map_err(|error| format!("{error:?}"))
}

#[tokio::main]
async fn main() -> ExitCode {
    match run().await {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("cyberlab-api: {error}");
            ExitCode::FAILURE
        }
    }
}
