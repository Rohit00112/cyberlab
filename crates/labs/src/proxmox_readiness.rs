//! Tells an operator whether Proxmox is ready for labs, and tests it with one disposable machine.
use super::{Proxmox, encode, truthy, vmid};
use crate::provider::{NewMachine, Provider, ProviderError, Result as ProviderResult};
use cyberlab_common::Settings;
use cyberlab_domain::flags;
use cyberlab_domain::text::random_hex;
use serde_json::Value;
use std::collections::BTreeSet;

type Outcome = Result<(), String>;

#[derive(Default)]
struct Report {
    failed: bool,
}

impl Report {
    fn add<T>(&mut self, label: &str, result: ProviderResult<(String, T)>) -> Option<T> {
        match result {
            Ok((detail, value)) => {
                println!("[  OK] {label:<12} {detail}");
                Some(value)
            }
            Err(error) => {
                self.failed = true;
                println!("[FAIL] {label:<12} {error}");
                None
            }
        }
    }
}

fn wrong<T>(message: String) -> ProviderResult<T> {
    Err(ProviderError::new(message))
}

/// Finds `name` in a list, or names what is there instead.
fn pick<'a>(list: &'a Value, key: &str, name: &str) -> ProviderResult<&'a Value> {
    let items = list.as_array().map(Vec::as_slice).unwrap_or_default();
    let shown = |item: &Value| item[key].as_str().map(str::to_owned).unwrap_or_else(|| item[key].to_string());
    items.iter().find(|item| shown(item) == name).ok_or_else(|| {
        let present: Vec<String> = items.iter().map(shown).collect();
        ProviderError::new(format!("'{name}' not found (present: {})", present.join(", ")))
    })
}

impl Proxmox {
    /// The rights of the token itself. A token does not inherit the rights of its user.
    async fn rights(&self, path: &str, required: &[&str]) -> ProviderResult<(String, ())> {
        let answer = self.get(&format!("/access/permissions?path={}", encode(path))).await?;
        let missing: Vec<&str> = required.iter().copied().filter(|right| !truthy(&answer[path][*right])).collect();
        if missing.is_empty() {
            Ok((format!("{path}: required privileges granted"), ()))
        } else {
            wrong(format!("{path}: missing {}", missing.join(", ")))
        }
    }

    async fn report(&self, template: &str) -> bool {
        let mut report = Report::default();
        let version = self.get("/version").await;
        let version = version.map(|v| (format!("reachable, PVE {}", v["version"].as_str().unwrap_or("?")), ()));
        if report.add("auth", version).is_none() {
            return false;
        }
        let node = async {
            let nodes = self.get("/nodes").await?;
            let status = pick(&nodes, "node", &self.node)?["status"].as_str().unwrap_or("unknown").to_owned();
            if status == "online" { Ok((format!("'{}' is online", self.node), ())) } else { wrong(status) }
        };
        report.add("node", node.await);
        let source = async {
            self.check_source(vmid(template)?).await?;
            Ok((format!("template {template} and storage '{}' can be used", self.storage), ()))
        };
        report.add("template", source.await);

        let networks: Vec<&String> = if self.pool.is_empty() { vec![&self.shared] } else { self.pool.iter().collect() };
        let mut bridges = BTreeSet::new();
        for network in networks {
            let zone = async {
                self.ensure_network(network).await?;
                if self.pool.is_empty() && !self.shared_is_vnet {
                    return Ok((format!("bridge '{network}'"), "localnetwork".to_owned()));
                }
                let vnet = self.get(&format!("/cluster/sdn/vnets/{}", encode(network))).await?;
                let zone = vnet["zone"].as_str().unwrap_or_default().to_owned();
                Ok((format!("VNet '{network}' in zone '{zone}'"), zone))
            };
            if let Some(zone) = report.add("network", zone.await) {
                bridges.insert((zone, network.clone()));
            }
        }
        // Proxmox also checks the networks that a clone takes over from its template.
        let inherited = async {
            let config = self.node_get(&format!("/qemu/{}/config", vmid(template)?)).await?;
            let cards = config.as_object().into_iter().flatten().filter(|(key, _)| {
                key.strip_prefix("net").is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()))
            });
            let options = cards.filter_map(|(_, value)| value.as_str()).flat_map(|value| value.split(','));
            let names: Vec<String> =
                options.filter_map(|option| Some(option.strip_prefix("bridge=")?.to_owned())).collect();
            Ok((format!("the template uses: {}", names.join(", ")), names))
        };
        for name in report.add("template-net", inherited.await).unwrap_or_default() {
            if !bridges.iter().any(|(_, known)| *known == name) {
                bridges.insert(("localnetwork".into(), name));
            }
        }
        let next = async {
            let id = self.next_id().await?;
            Ok((format!("next free VMID is {id}"), id))
        };
        if let Some(id) = report.add("next-id", next.await) {
            let rights = [
                "VM.Allocate",
                "VM.Config.CPU",
                "VM.Config.Memory",
                "VM.Config.Network",
                "VM.PowerMgmt",
                "VM.GuestAgent.Unrestricted",
            ];
            report.add("rights", self.rights(&format!("/vms/{id}"), &rights).await);
        }
        report.add("rights", self.rights(&format!("/vms/{template}"), &["VM.Clone"]).await);
        report.add("rights", self.rights(&format!("/storage/{}", self.storage), &["Datastore.AllocateSpace"]).await);
        for (zone, bridge) in bridges {
            report.add("rights", self.rights(&format!("/sdn/zones/{zone}/{bridge}"), &["SDN.Use"]).await);
        }
        !report.failed
    }

    async fn machine(&self, id: &str) -> ProviderResult<Option<String>> {
        let machines = self.node_get("/qemu").await?;
        if !machines.is_array() {
            return wrong("cannot read the machine list".into());
        }
        Ok(pick(&machines, "vmid", id).ok().map(|item| item["name"].as_str().unwrap_or_default().to_owned()))
    }

    /// Removes the test machine, but never a machine with another name.
    async fn clean_up(&self, id: &str, name: &str) -> ProviderResult<()> {
        match self.machine(id).await? {
            None => return Ok(()),
            Some(found) if found != name => return wrong(format!("VMID {id} is '{found}', not our test machine")),
            Some(_) => {}
        }
        self.remove(id).await?;
        if self.machine(id).await?.is_some() { wrong(format!("VMID {id} still exists")) } else { Ok(()) }
    }
}

fn open(settings: &Settings) -> Result<Proxmox, String> {
    if settings.labs.provider != "proxmox" {
        return Err(format!("LAB_PROVIDER is {:?}. Set it to proxmox for this command.", settings.labs.provider));
    }
    Proxmox::new(&settings.labs.proxmox, settings.is_production()).map_err(|error| error.to_string())
}

pub async fn check(settings: &Settings) -> Outcome {
    let proxmox = open(settings)?;
    if proxmox.report(&settings.labs.image).await {
        println!("\nproxmox: ready.");
        Ok(())
    } else {
        Err("\nproxmox: not ready. Resolve every FAIL row above.".into())
    }
}

/// Creates one machine with a random name, compares its flag and removes it.
pub async fn smoke(settings: &Settings, vnet: Option<&str>) -> Outcome {
    check(settings).await?;
    let proxmox = open(settings)?;
    let network = match (proxmox.pool.is_empty(), vnet) {
        (true, None) => proxmox.shared.clone(),
        (true, Some(_)) => return Err("--vnet is only valid with PROXMOX_SDN_VNET_POOL".into()),
        (false, Some(vnet)) if proxmox.pool.iter().any(|known| known == vnet) => vnet.to_owned(),
        (false, _) => return Err("Name one network of the pool with --vnet".into()),
    };
    let nonce = random_hex(4);
    let (name, path) = (format!("cyberlab-smoke-{nonce}"), format!("/tmp/cyberlab-smoke-{nonce}.flag"));
    let flag = flags::for_lab();
    println!("smoke: creating {name} from template {}", settings.labs.image);
    let machine =
        NewMachine { name: &name, image: &settings.labs.image, network: &network, flag_path: &path, flag: &flag };
    // `create` reads the flag back from the machine before it answers.
    let (id, problem) = match proxmox.create(&machine).await {
        Ok(created) => {
            let status = proxmox.status(&created.provider_ref).await;
            let runs = status.get("status").is_some_and(|status| status == "running");
            println!("smoke: flag confirmed, address {}", created.ip);
            (Some(created.provider_ref), (!runs).then(|| "the machine does not run".to_owned()))
        }
        Err(error) => (error.provider_ref.clone(), Some(error.to_string())),
    };
    if let Some(id) = id {
        proxmox
            .clean_up(&id, &name)
            .await
            .map_err(|error| format!("smoke: clean-up failed: {error}\nREMOVE BY HAND: VMID {id} ({name})"))?;
        println!("smoke: VMID {id} is removed");
    } else {
        println!("smoke: check by hand that no machine named {name} was left behind");
    }
    problem.map_or(Ok(()), |problem| Err(format!("smoke: failed: {problem}")))
}
