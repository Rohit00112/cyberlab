//! Machines that exist only in memory, for tests and for work on the website without Docker.
use crate::provider::{Created, NewMachine, Provider, Result, fail, object};
use async_trait::async_trait;
use serde_json::{Map, Value, json};
use std::collections::HashMap;
use std::sync::{Mutex, MutexGuard, PoisonError};

struct Machine {
    name: String,
    image: String,
    network: String,
    running: bool,
}

#[derive(Default)]
pub struct Fake {
    machines: Mutex<HashMap<String, Machine>>,
}

impl Fake {
    fn machines(&self) -> MutexGuard<'_, HashMap<String, Machine>> {
        self.machines.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

#[async_trait]
impl Provider for Fake {
    async fn ping(&self) -> bool {
        true
    }
    async fn ensure_network(&self, _: &str) -> Result<()> {
        Ok(())
    }
    /// The image `fail` lets tests see a provider failure.
    async fn create(&self, new: &NewMachine<'_>) -> Result<Created> {
        if new.image == "fail" {
            return fail("The fake provider was asked to fail");
        }
        let provider_ref = format!("fake-{}", &uuid::Uuid::new_v4().simple().to_string()[..12]);
        let mut machines = self.machines();
        let ip = format!("10.99.0.{}", machines.len() % 250 + 2);
        let machine =
            Machine { name: new.name.into(), image: new.image.into(), network: new.network.into(), running: true };
        machines.insert(provider_ref.clone(), machine);
        Ok(Created { provider_ref, ip })
    }
    async fn stop(&self, provider_ref: &str) -> Result<()> {
        // The worker and the API each have their own memory, so an unknown machine is normal.
        if let Some(machine) = self.machines().get_mut(provider_ref) {
            machine.running = false;
        }
        Ok(())
    }
    async fn remove(&self, provider_ref: &str) -> Result<()> {
        self.machines().remove(provider_ref);
        Ok(())
    }
    async fn status(&self, provider_ref: &str) -> Map<String, Value> {
        object(match self.machines().get(provider_ref) {
            None => json!({"error": "not found"}),
            Some(m) => json!({
                "status": if m.running { "running" } else { "stopped" }, "running": m.running,
                "name": m.name, "image": m.image, "network": m.network,
            }),
        })
    }
    async fn logs(&self, provider_ref: &str, _: u32) -> String {
        match self.machines().get(provider_ref) {
            None => "[lab not found]".into(),
            Some(m) => format!("[fake] Started {} from {} on {}", m.name, m.image, m.network),
        }
    }
}
