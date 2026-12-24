use cyberlab_gates::{listen, wireguard::Gate};
use std::path::PathBuf;
use std::process::ExitCode;

/// The user of the API and the worker in the production image.
const CLIENT: u32 = 10001;

fn setting(name: &str, default: &str) -> String {
    std::env::var(name).ok().filter(|value| !value.is_empty()).unwrap_or_else(|| default.to_owned())
}

async fn run() -> Result<(), String> {
    let gate = Gate {
        interface: setting("WG_INTERFACE", "wg0"),
        token: setting("WG_CONTROL_TOKEN", ""),
        program: "/usr/bin/wg".into(),
    };
    let expected_key = setting("WG_EXPECTED_PUBLIC_KEY", "");
    gate.check_interface(&expected_key).await?;
    if std::env::args().nth(1).as_deref() == Some("health") {
        return Ok(());
    }
    let socket = PathBuf::from(setting("WG_CONTROL_SOCKET", "/run/cyberlab-wireguard/control.sock"));
    let listener = listen(&socket, 0o600, Some(CLIENT)).await.map_err(|error| error.to_string())?;
    gate.serve(listener).await.map_err(|error| error.to_string())
}

#[tokio::main(flavor = "current_thread")]
async fn main() -> ExitCode {
    match run().await {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("cyberlab-wireguard-gate: {error}");
            ExitCode::FAILURE
        }
    }
}
