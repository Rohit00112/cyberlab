//! Virtual machines on Proxmox VE. For staging only: until access rules between the networks of
//! different people are verified, production refuses this provider.
use crate::provider::{Created, NewMachine, Provider, ProviderError, Result, fail, object};
use async_trait::async_trait;
use cyberlab_common::settings::ProxmoxSettings;
use cyberlab_domain::labs::{Subnet, identifier, pool_subnet, valid_vnet, vnet_pool};
use reqwest::{Client, Method, header};
use serde_json::{Map, Value, json};
use std::fmt::Write;
use std::future::Future;
use std::net::{IpAddr, Ipv6Addr};
use std::time::Duration;
use tokio::time::{Instant, sleep};

const TASK_TIME: Duration = Duration::from_secs(120);

pub struct Proxmox {
    http: Client,
    endpoint: String,
    node: String,
    storage: String,
    /// The one network for everybody, when there is no pool.
    shared: String,
    shared_is_vnet: bool,
    pool: Vec<String>,
    agent_wait: Duration,
    /// Pause between two questions about the same thing.
    pause: Duration,
}

fn encode(text: &str) -> String {
    text.bytes().fold(String::new(), |mut out, byte| {
        if byte.is_ascii_alphanumeric() || b"-_.~".contains(&byte) {
            out.push(byte.into());
        } else {
            let _ = write!(out, "%{byte:02X}");
        }
        out
    })
}

/// Proxmox writes true as `1`, `"1"` or `true`.
fn truthy(value: &Value) -> bool {
    *value == 1 || *value == "1" || *value == true
}

/// A machine number is part of privileged paths, so it is checked every time.
fn vmid(value: &str) -> Result<&str> {
    let valid = (3..=9).contains(&value.len()) && !value.starts_with('0') && value.bytes().all(|b| b.is_ascii_digit());
    if valid { Ok(value) } else { fail("Proxmox VMID must be a numeric identifier >= 100") }
}

impl Proxmox {
    pub fn new(settings: &ProxmoxSettings, production: bool) -> Result<Self> {
        if production {
            return fail(
                "Proxmox shared bridge/VNet is staging-only; per-student SDN isolation and VPN/firewall enforcement \
                 are required for production",
            );
        }
        let endpoint = settings.endpoint.trim_end_matches('/').to_owned();
        if endpoint.strip_prefix("https://").is_none_or(str::is_empty) {
            return fail("Proxmox API endpoint must use HTTPS");
        }
        Self::build(settings, endpoint)
    }

    fn build(settings: &ProxmoxSettings, endpoint: String) -> Result<Self> {
        let pool = vnet_pool(&settings.sdn_vnet_pool).map_err(ProviderError::new)?;
        let vnet = &settings.sdn_vnet;
        if !pool.is_empty() && !vnet.is_empty() {
            return fail("Proxmox SDN pool and shared staging VNet cannot both be enabled");
        }
        if !identifier(&settings.node, 63, "_.-") {
            return fail("Invalid Proxmox node name");
        }
        if !vnet.is_empty() && !valid_vnet(vnet) {
            return fail("Invalid Proxmox SDN VNet name");
        }
        let shared = if vnet.is_empty() { &settings.bridge } else { vnet };
        if !identifier(shared, 63, "_.:-") {
            return fail("Invalid Proxmox bridge name");
        }
        if !identifier(&settings.storage, 63, "_.-") {
            return fail("Invalid Proxmox storage identifier");
        }
        if !(30..=900).contains(&settings.agent_wait_seconds) {
            return fail("Proxmox agent wait must be 30..900 seconds");
        }
        let token = format!("PVEAPIToken={}={}", settings.user, settings.token_uuid.expose());
        let mut token = header::HeaderValue::from_str(&token)
            .map_err(|_| ProviderError::new("Proxmox API token contains invalid characters"))?;
        token.set_sensitive(true);
        let http = Client::builder()
            .timeout(Duration::from_secs(30))
            .redirect(reqwest::redirect::Policy::none())
            .tls_danger_accept_invalid_certs(!settings.verify_ssl)
            // Used where only the IPv6 route to the host works.
            .local_address(settings.force_ipv6.then_some(IpAddr::V6(Ipv6Addr::UNSPECIFIED)))
            .default_headers([(header::AUTHORIZATION, token)].into_iter().collect())
            .build()
            .map_err(|e| ProviderError::new(format!("Proxmox client could not be created: {e}")))?;
        Ok(Self {
            http,
            endpoint,
            node: settings.node.clone(),
            storage: settings.storage.clone(),
            shared: shared.clone(),
            shared_is_vnet: !vnet.is_empty(),
            pool,
            agent_wait: Duration::from_secs(settings.agent_wait_seconds),
            pause: Duration::from_secs(2),
        })
    }

    async fn call(&self, method: Method, path: &str, body: Option<Value>) -> Result<Value> {
        let what = format!("Proxmox API {method} {path}");
        let mut request = self.http.request(method, format!("{}/api2/json{path}", self.endpoint));
        if let Some(body) = &body {
            request = request.json(body);
        }
        // The error of the client would repeat the address, which is not for students.
        let response =
            request.send().await.map_err(|e| ProviderError::new(format!("{what} unreachable: {}", e.without_url())))?;
        let status = response.status();
        if status.is_redirection() {
            return fail(format!(
                "{what} unexpected redirect {}; the resource id is probably invalid",
                status.as_u16()
            ));
        }
        let text = response
            .text()
            .await
            .map_err(|e| ProviderError::new(format!("{what} was interrupted: {}", e.without_url())))?;
        if !status.is_success() {
            let text: String = text.chars().take(500).collect();
            return fail(format!("{what} failed: {} {text}", status.as_u16()));
        }
        let mut answer: Value = serde_json::from_str(&text)
            .map_err(|_| ProviderError::new(format!("{what} returned a non-JSON body ({})", status.as_u16())))?;
        Ok(answer.get_mut("data").map(Value::take).unwrap_or(Value::Null))
    }

    async fn get(&self, path: &str) -> Result<Value> {
        self.call(Method::GET, path, None).await
    }
    async fn node(&self, method: Method, path: &str, body: Option<Value>) -> Result<Value> {
        self.call(method, &format!("/nodes/{}{path}", self.node), body).await
    }
    async fn node_get(&self, path: &str) -> Result<Value> {
        self.node(Method::GET, path, None).await
    }

    /// Runs a change and waits until Proxmox confirms that its task succeeded.
    async fn task(&self, method: Method, path: &str, body: Option<Value>) -> Result<()> {
        let answer = self.node(method, path, body).await?;
        let upid = answer.as_str().filter(|id| {
            id.len() <= 505
                && id.strip_prefix("UPID:").is_some_and(|rest| {
                    !rest.is_empty() && rest.chars().all(|c| c.is_ascii_alphanumeric() || ":@!._-".contains(c))
                })
        });
        let Some(upid) = upid else { return fail("Proxmox did not return a valid task UPID") };
        let path = format!("/tasks/{}/status", encode(upid));
        let deadline = Instant::now() + TASK_TIME;
        loop {
            let task = self.node_get(&path).await?;
            match task["status"].as_str() {
                Some("stopped") if task["exitstatus"] == "OK" => return Ok(()),
                Some("stopped") => {
                    return fail(format!("Proxmox task failed: {}", task["exitstatus"].as_str().unwrap_or("unknown")));
                }
                Some("running") => {}
                _ => return fail("Proxmox task status response is invalid"),
            }
            if Instant::now() >= deadline {
                return fail("Proxmox task did not finish before the deadline");
            }
            sleep(self.pause / 2).await;
        }
    }

    async fn until<T, F: Future<Output = Result<T>>>(&self, deadline: Instant, attempt: impl Fn() -> F) -> Result<T> {
        loop {
            match attempt().await {
                Ok(value) => return Ok(value),
                Err(error) if Instant::now() >= deadline => return Err(error),
                Err(_) => sleep(self.pause).await,
            }
        }
    }

    /// Writes the flag through the guest agent, then reads it back.
    async fn write_flag(&self, id: &str, new: &NewMachine<'_>) -> Result<()> {
        let agent = format!("/qemu/{id}/agent");
        let deadline = Instant::now() + self.agent_wait;
        // The system in the machine needs time to start after Proxmox accepted the start.
        let ping = format!("{agent}/ping");
        self.until(deadline, || self.node(Method::POST, &ping, None)).await.map_err(|error| {
            let seconds = self.agent_wait.as_secs();
            ProviderError::new(format!(
                "Guest flag initialization exceeded {seconds} seconds; last agent error: {error}"
            ))
        })?;
        let content = format!("{}\n", new.flag);
        let body = json!({"file": new.flag_path, "content": content});
        self.node(Method::POST, &format!("{agent}/file-write"), Some(body)).await?;
        let read = self.node_get(&format!("{agent}/file-read?file={}", encode(new.flag_path))).await?;
        if read["content"] != content {
            return fail("Guest flag read-back did not match");
        }
        Ok(())
    }

    async fn next_id(&self) -> Result<String> {
        let next = self.get("/cluster/nextid").await?;
        let next = next.as_str().map(str::to_owned).unwrap_or_else(|| next.to_string());
        vmid(&next).map(str::to_owned)
    }

    /// Requires that an operator created and applied this network.
    async fn require_vnet(&self, vnet: &str) -> Result<()> {
        let check = async {
            let definition = self.get(&format!("/cluster/sdn/vnets/{}", encode(vnet))).await?;
            let zone = definition["zone"].as_str().filter(|zone| identifier(zone, 32, "_-"));
            let Some(zone) = zone.filter(|_| definition["vnet"] == vnet) else {
                return fail("SDN VNet definition is missing or invalid");
            };
            let any = |list: Value, test: &dyn Fn(&Value) -> bool| {
                list.as_array().is_some_and(|items| items.iter().any(test))
            };
            let zones = self.node_get("/sdn/zones").await?;
            if !any(zones, &|item| item["zone"] == zone && item["status"] == "available") {
                return fail("SDN zone is not available on this node");
            }
            let bridges = self.node_get(&format!("/sdn/zones/{}/bridges", encode(zone))).await?;
            if !any(bridges, &|item| item["name"] == vnet) {
                return fail("SDN VNet bridge is not active in its zone");
            }
            // A later change of any network in the pool could overlap with this one.
            let mut seen: Vec<(&str, Subnet)> = Vec::new();
            for member in &self.pool {
                let rows = self.get(&format!("/cluster/sdn/vnets/{}/subnets", encode(member))).await?;
                let subnet = pool_subnet(&rows).map_err(|reason| {
                    ProviderError::new(format!("SDN pool member '{member}' has an invalid subnet: {reason}"))
                })?;
                if let Some((other, _)) = seen.iter().find(|(_, other)| other.overlaps(&subnet)) {
                    return fail(format!("SDN pool subnet overlap: '{member}' and '{other}'"));
                }
                seen.push((member, subnet));
            }
            Ok(())
        };
        check.await.map_err(|error: ProviderError| {
            tracing::warn!(vnet, %error, "Proxmox network check failed");
            ProviderError::new(format!(
                "Proxmox SDN VNet '{vnet}' is not configured and applied on node '{}'; refuse to provision",
                self.node
            ))
        })
    }

    /// An ordinary stopped machine or a store for ISO files can be read, but not used for a clone.
    async fn check_source(&self, template: &str) -> Result<()> {
        let machines = self.node_get("/qemu").await?;
        let machines =
            machines.as_array().ok_or_else(|| ProviderError::new("Cannot verify Proxmox VM template inventory"))?;
        let is_template = |item: &&Value| {
            item["vmid"].as_str().map(str::to_owned).unwrap_or_else(|| item["vmid"].to_string()) == template
        };
        if !machines.iter().find(is_template).is_some_and(|item| truthy(&item["template"])) {
            return fail(format!("Proxmox VMID {template} is not an available VM template"));
        }
        let storage = self.node_get(&format!("/storage/{}/status", encode(&self.storage))).await?;
        if !truthy(&storage["active"]) {
            return fail(format!("Proxmox storage '{}' is not active", self.storage));
        }
        if !storage["content"].as_str().is_some_and(|c| c.split(',').any(|kind| kind.trim() == "images")) {
            return fail(format!("Proxmox storage '{}' cannot hold VM disk images", self.storage));
        }
        Ok(())
    }

    async fn configure(&self, id: &str, bridge: &str, new: &NewMachine<'_>) -> Result<()> {
        let network = json!({"net0": format!("virtio,bridge={bridge}")});
        self.node(Method::PUT, &format!("/qemu/{id}/config"), Some(network)).await?;
        self.task(Method::POST, &format!("/qemu/{id}/status/start"), None).await?;
        self.write_flag(id, new).await
    }

    async fn address(&self, id: &str) -> Option<String> {
        let path = format!("/qemu/{id}/agent/network-get-interfaces");
        for attempt in 0..10 {
            if attempt > 0 {
                sleep(self.pause).await;
            }
            let Ok(answer) = self.node_get(&path).await else { continue };
            let cards = answer["result"].as_array().or(answer.as_array()).cloned().unwrap_or_default();
            let mut addresses = cards.iter().filter_map(|card| card["ip-addresses"].as_array()).flatten();
            let found = addresses.find(|a| {
                a["ip-address-type"] == "ipv4" && a["ip-address"].as_str().is_some_and(|ip| !ip.starts_with("127."))
            });
            if let Some(ip) = found.and_then(|a| a["ip-address"].as_str()) {
                return Some(ip.to_owned());
            }
        }
        None
    }
}

#[async_trait]
impl Provider for Proxmox {
    async fn ping(&self) -> bool {
        self.node_get("/status").await.is_ok()
    }

    async fn ensure_network(&self, name: &str) -> Result<()> {
        if !self.pool.is_empty() {
            if !self.pool.iter().any(|vnet| vnet == name) {
                return fail("Requested Proxmox SDN VNet is not in the approved pool");
            }
            return self.require_vnet(name).await;
        }
        if self.shared_is_vnet {
            return self.require_vnet(&self.shared).await;
        }
        self.node_get(&format!("/network/{}", encode(&self.shared))).await.map(drop).map_err(|error| {
            tracing::warn!(%error, "Proxmox bridge check failed");
            ProviderError::new(format!(
                "Proxmox bridge '{}' on node '{}' is unavailable; configure it before provisioning",
                self.shared, self.node
            ))
        })
    }

    /// `image` is the number of a machine template.
    async fn create(&self, new: &NewMachine<'_>) -> Result<Created> {
        let template = vmid(new.image)?;
        self.ensure_network(new.network).await?;
        let next = self.next_id().await?;
        let id = next.as_str();
        self.check_source(template).await?;
        let number: u32 = id.parse().map_err(|_| ProviderError::new("Proxmox returned an invalid VMID"))?;
        let clone = json!({"newid": number, "name": new.name, "full": 1, "storage": self.storage});
        self.task(Method::POST, &format!("/qemu/{template}/clone"), Some(clone)).await?;
        let bridge = if self.pool.is_empty() { &self.shared } else { new.network };
        if let Err(error) = self.configure(id, bridge, new).await {
            // The number is handed out for deletion only when it still belongs to this lab.
            let config = self.node_get(&format!("/qemu/{id}/config")).await;
            return Err(match config {
                Ok(config) if config["name"] == new.name => error.left_behind(id),
                _ => error,
            });
        }
        let ip = self.address(id).await.unwrap_or_else(|| "pending".into());
        Ok(Created { provider_ref: next.clone(), ip })
    }

    async fn stop(&self, id: &str) -> Result<()> {
        self.task(Method::POST, &format!("/qemu/{}/status/stop", vmid(id)?), None).await
    }

    async fn remove(&self, id: &str) -> Result<()> {
        if let Err(error) = self.stop(id).await
            && self.status(id).await.get("status").is_none_or(|status| status != "stopped")
        {
            return fail(format!("Cannot remove VM {id}: stop was not confirmed: {error}"));
        }
        self.task(Method::DELETE, &format!("/qemu/{}", vmid(id)?), None).await
    }

    async fn status(&self, id: &str) -> Map<String, Value> {
        let answer = match vmid(id) {
            Ok(id) => self.node_get(&format!("/qemu/{id}/status/current")).await,
            Err(error) => Err(error),
        };
        object(match answer {
            Err(error) => json!({"error": error.message}),
            Ok(vm) => json!({
                "status": vm["status"].as_str().unwrap_or("unknown"), "running": vm["status"] == "running",
                "cpu": vm["cpu"], "mem": vm["mem"], "maxmem": vm["maxmem"], "uptime": vm["uptime"], "pid": vm["pid"],
            }),
        })
    }

    async fn logs(&self, id: &str, tail: u32) -> String {
        let read = async {
            let agent = format!("/qemu/{}/agent", vmid(id)?);
            let command = json!({"command": ["tail", "-n", tail.min(5000).to_string(), "/var/log/syslog"]});
            let started = self.node(Method::POST, &format!("{agent}/exec"), Some(command)).await?;
            let Some(pid) = started["pid"].as_i64() else { return fail("no process") };
            sleep(self.pause).await;
            self.node_get(&format!("{agent}/exec-status?pid={pid}")).await
        };
        match read.await {
            Ok(result) => result["out-data"].as_str().unwrap_or("[no output]").to_owned(),
            Err(_) => "[logs unavailable: guest agent not responding]".into(),
        }
    }
}

#[path = "proxmox_readiness.rs"]
pub mod readiness;

#[cfg(test)]
#[path = "proxmox_tests.rs"]
mod tests;
