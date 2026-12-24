//! Creates queued labs and does the regular clean-up. Jobs are rows in the database, claimed with a
//! lock, so several workers can run at the same time.
use cyberlab_common::{Settings, logging};
use cyberlab_domain::Result;
use cyberlab_labs::{Labs, wireguard::WireguardGate};
use cyberlab_store::{Db, competitions, vpn};
use std::process::ExitCode;
use std::sync::Arc;
use std::time::Duration;
use tokio::signal::unix::{SignalKind, signal};
use tokio::sync::watch;
use tokio::time::sleep;

/// Labs created at the same time by one worker.
const SLOTS: usize = 2;
const IDLE: Duration = Duration::from_secs(1);
const SWEEP: Duration = Duration::from_secs(60);

/// Waits for `pause`. Returns false when the process must stop.
async fn wait(stopping: &mut watch::Receiver<bool>, pause: Duration) -> bool {
    tokio::select! {
        () = sleep(pause) => true,
        _ = stopping.wait_for(|stop| *stop) => false,
    }
}

async fn jobs(labs: Arc<Labs>, mut stopping: watch::Receiver<bool>) {
    while !*stopping.borrow() {
        let pause = match labs.work().await {
            Ok(true) => continue,
            Ok(false) => IDLE,
            Err(error) => {
                tracing::error!(?error, "the job queue is not available");
                IDLE * 10
            }
        };
        if !wait(&mut stopping, pause).await {
            return;
        }
    }
}

fn report(what: &str, result: Result<usize>) {
    match result {
        Ok(0) => {}
        Ok(changed) => tracing::info!(changed, "{what}"),
        Err(error) => tracing::error!(?error, "{what} failed"),
    }
}

async fn sweeps(labs: Arc<Labs>, db: Db, gate: Option<WireguardGate>, mut stopping: watch::Receiver<bool>) {
    loop {
        report("lab clean-up", labs.sweep().await);
        report("competition phases", competitions::advance_due(&db).await);
        if let Some(gate) = &gate {
            report("VPN routes", vpn::reconcile(&db, gate).await);
        }
        if !wait(&mut stopping, SWEEP).await {
            return;
        }
    }
}

async fn run() -> std::result::Result<(), String> {
    let settings = Settings::from_env()?;
    logging::init(&settings.log_level);
    let text = |error: cyberlab_domain::Error| format!("{error:?}");
    let db = cyberlab_store::connect(&settings).map_err(text)?;
    let labs = Arc::new(Labs::new(db.clone(), &settings).map_err(text)?);
    let gate = WireguardGate::new(&settings.wireguard);
    let (stopper, stopping) = watch::channel(false);
    let mut tasks = tokio::task::JoinSet::new();
    for _ in 0..SLOTS {
        tasks.spawn(jobs(labs.clone(), stopping.clone()));
    }
    tasks.spawn(sweeps(labs, db, gate, stopping));
    tracing::info!(slots = SLOTS, provider = settings.labs.provider, "worker started");
    let mut terminate = signal(SignalKind::terminate()).map_err(|error| error.to_string())?;
    tokio::select! {
        _ = terminate.recv() => {}
        _ = tokio::signal::ctrl_c() => {}
        // The tasks end only when asked to, so this one failed. A restart is the way out.
        _ = tasks.join_next() => return Err("a background task ended unexpectedly".into()),
    }
    tracing::info!("stopping; a lab in progress is finished first");
    let _ = stopper.send(true);
    while tasks.join_next().await.is_some() {}
    Ok(())
}

#[tokio::main]
async fn main() -> ExitCode {
    match run().await {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("cyberlab-worker: {error}");
            ExitCode::FAILURE
        }
    }
}
