//! What every request handler can use.
use crate::auth::Verifier;
use crate::limit::Limiter;
use crate::live::Live;
use crate::observe::Metrics;
use cyberlab_common::Settings;
use cyberlab_domain::Result;
use cyberlab_labs::{Labs, wireguard::WireguardGate};
use cyberlab_store::Db;
use std::sync::Arc;
use tokio::sync::watch;

pub struct State {
    pub settings: Settings,
    pub db: Db,
    pub labs: Labs,
    pub wireguard: Option<WireguardGate>,
    pub verifier: Verifier,
    pub limiter: Limiter,
    pub live: Live,
    pub metrics: Metrics,
    /// Becomes true when the process must stop, so that open streams end.
    pub stopping: watch::Receiver<bool>,
}

pub type App = Arc<State>;

impl State {
    pub fn new(settings: Settings, db: Db, stopping: watch::Receiver<bool>) -> Result<App> {
        Ok(Arc::new(Self {
            labs: Labs::new(db.clone(), &settings)?,
            wireguard: WireguardGate::new(&settings.wireguard),
            verifier: Verifier::new(&settings)?,
            limiter: Limiter::new(settings.redis_url.expose()),
            live: Live::default(),
            metrics: Metrics::default(),
            settings,
            db,
            stopping,
        }))
    }
}
