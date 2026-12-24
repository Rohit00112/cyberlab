use cyberlab_gates::{docker, listen};
use std::path::PathBuf;
use std::process::ExitCode;

fn path(name: &str, default: &str) -> PathBuf {
    std::env::var_os(name).filter(|value| !value.is_empty()).map_or_else(|| default.into(), PathBuf::from)
}

#[tokio::main(flavor = "current_thread")]
async fn main() -> ExitCode {
    let control = path("DOCKER_CONTROL_SOCKET", "/run/cyberlab-docker-control/docker.sock");
    if std::env::args().nth(1).as_deref() == Some("health") {
        return if docker::healthy(control).await { ExitCode::SUCCESS } else { ExitCode::FAILURE };
    }
    // Every program that has this folder may use the gate. The folder is shared with the API and the worker only.
    let result = match listen(&control, 0o666, None).await {
        Ok(listener) => docker::serve(listener, path("DOCKER_ENGINE_SOCKET", "/var/run/docker.sock")).await,
        Err(error) => Err(error),
    };
    result.map_or_else(
        |error| {
            eprintln!("cyberlab-docker-gate: {error}");
            ExitCode::FAILURE
        },
        |()| ExitCode::SUCCESS,
    )
}
