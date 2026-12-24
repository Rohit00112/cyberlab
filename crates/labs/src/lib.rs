//! Lab operations: the order of database changes and provider calls. A machine that cannot be
//! recorded is removed again, and a lab is never shown as ended while its machine still runs.
pub mod docker;
pub mod fake;
pub mod libvirt;
pub mod provider;
pub mod proxmox;
pub mod wireguard;

use cyberlab_common::Settings;
use cyberlab_common::settings::LabSettings;
use cyberlab_domain::labs::{self as rules, LabConfig, Limits, Machine, Reach};
use cyberlab_domain::{Error, Result, flags};
use cyberlab_store::labs::{self as store, End, Environment, Kept, Lab, LabOut, Launch, LaunchRequest, Origin};
use cyberlab_store::{Actor, Db};
use provider::{NewMachine, Provider, ProviderError};
use serde_json::{Map, Value, json};
use uuid::Uuid;

pub struct Labs {
    db: Db,
    settings: LabSettings,
    vnet_pool: Vec<String>,
    docker: docker::Docker,
    libvirt: libvirt::Libvirt,
    fake: fake::Fake,
    /// The reason is kept, so that a wrong Proxmox setting is visible when a lab needs it.
    proxmox: Result<proxmox::Proxmox, String>,
}

fn unavailable(what: &'static str) -> impl Fn(ProviderError) -> Error {
    move |error| Error::unavailable(what).because(error)
}

impl Labs {
    pub fn new(db: Db, settings: &Settings) -> Result<Self> {
        let production = settings.is_production();
        let labs = settings.labs.clone();
        let vnet_pool = if labs.provider == "proxmox" {
            rules::vnet_pool(&labs.proxmox.sdn_vnet_pool)
                .map_err(|reason| Error::internal(format!("PROXMOX_SDN_VNET_POOL: {reason}")))?
        } else {
            Vec::new()
        };
        if production && labs.provider == "fake" {
            return Err(Error::internal("LAB_PROVIDER=fake is only for development and tests"));
        }
        let labs = Self {
            db,
            vnet_pool,
            docker: docker::Docker::new(&labs, production),
            libvirt: libvirt::Libvirt::new(&labs.libvirt_uri),
            fake: fake::Fake::default(),
            proxmox: proxmox::Proxmox::new(&labs.proxmox, production).map_err(|e| e.message),
            settings: labs,
        };
        if let Err(error) = labs.provider(&labs.settings.provider) {
            tracing::error!(%error, "the configured lab provider cannot be used");
        }
        Ok(labs)
    }

    /// An existing lab is always handled by the provider that created it.
    fn provider(&self, name: &str) -> provider::Result<&dyn Provider> {
        match name {
            "docker" => Ok(&self.docker),
            "proxmox" => self.proxmox.as_ref().map(|p| p as &dyn Provider).map_err(ProviderError::new),
            "libvirt" | "kvm" | "qemu" => Ok(&self.libvirt),
            "fake" => Ok(&self.fake),
            _ => Err(ProviderError::new(format!("Unsupported lab provider: '{name}'"))),
        }
    }

    fn limits(&self) -> Limits<'_> {
        Limits {
            image: &self.settings.image,
            default_minutes: self.settings.default_expiry_minutes,
            max_minutes: self.settings.max_expiry_minutes,
            max_instances: self.settings.max_instances_per_user,
        }
    }

    /// Whether the configured provider answers.
    pub async fn ping(&self) -> bool {
        match self.provider(&self.settings.provider) {
            Ok(provider) => provider.ping().await,
            Err(_) => false,
        }
    }

    pub async fn launch(
        &self,
        actor: &Actor,
        challenge_id: Uuid,
        queue: bool,
        idempotency_key: Option<&str>,
    ) -> Result<LabOut> {
        let request = LaunchRequest {
            challenge_id,
            provider: &self.settings.provider,
            vnet_pool: &self.vnet_pool,
            limits: self.limits(),
            queue,
            idempotency_key,
        };
        match store::launch(&self.db, actor, &request).await? {
            Launch::Existing { lab_id, job_id } | Launch::New { lab_id, job_id: job_id @ Some(_), .. } => {
                store::show(&self.db, lab_id, job_id).await
            }
            Launch::New { lab_id, config, .. } => {
                let lab = store::get(&self.db, lab_id).await?;
                self.provision(&lab, &config, &Origin::Launch(actor)).await?;
                store::show(&self.db, lab_id, None).await
            }
        }
    }

    /// Runs the oldest waiting job. Returns false when there is none.
    pub async fn work(&self) -> Result<bool> {
        let Some((job, lab, config)) = store::claim_job(&self.db).await? else { return Ok(false) };
        match self.provision(&lab, &config, &Origin::Job(job)).await {
            Ok(()) => tracing::info!(%job, lab = %lab.id, "lab is running"),
            // The failure is recorded with the lab, so the worker goes on.
            Err(error) => tracing::error!(%job, lab = %lab.id, ?error, "lab could not be created"),
        }
        Ok(true)
    }

    async fn provision(&self, lab: &Lab, config: &LabConfig, origin: &Origin<'_>) -> Result<()> {
        let error = match self.build(lab, config, origin).await {
            Ok(()) => return Ok(()),
            Err(error) => error,
        };
        let kept = match &error.provider_ref {
            Some(left) => self.discard(left).await,
            None => None,
        };
        let mut message = error.message.clone();
        if let Some(kept) = &kept {
            message = format!("{message}; machine {} could not be removed", kept.provider_ref);
        }
        store::fail(&self.db, lab, &message, kept.as_ref(), origin).await?;
        let text = format!("Lab provisioning failed — infrastructure unavailable: {message}");
        Err(Error::unavailable(text).because(error))
    }

    /// Creates the machine and records it. An error names the machine that must be removed.
    async fn build(&self, lab: &Lab, config: &LabConfig, origin: &Origin<'_>) -> provider::Result<()> {
        let database = |error: Error| {
            tracing::error!(?error, lab = %lab.id, "lab state could not be saved");
            ProviderError::new("the lab state could not be saved")
        };
        let provider = self.provider(&self.settings.provider)?;
        let own_network = rules::network_name(lab.user_id);
        let network = lab.network_name.as_deref().unwrap_or(&own_network);
        provider.ensure_network(network).await?;
        if !matches!(origin, Origin::Reset(_))
            && !store::advance(&self.db, lab.id, "provisioning", "starting").await.map_err(database)?
        {
            return Err(ProviderError::new("the lab was changed by another request"));
        }
        let flag = flags::for_lab();
        let name = lab.container_name.clone().unwrap_or_else(|| rules::machine_name(lab.user_id, lab.id));
        let machine =
            NewMachine { name: &name, image: &config.image, network, flag_path: &config.flag_path, flag: &flag };
        let created = provider.create(&machine).await?;
        let hint = rules::connection_hint(
            self.reach(),
            &Machine {
                name: &name,
                network,
                ip: &created.ip,
                flag_path: &config.flag_path,
                minutes: config.expiry_minutes,
            },
        );
        let environment = Environment {
            provider: self.settings.provider.clone(),
            provider_ref: created.provider_ref.clone(),
            name: name.clone(),
            flag_hash: flags::hash(&flag),
            flag_path: config.flag_path.clone(),
            hint,
            minutes: config.expiry_minutes,
        };
        match store::complete(&self.db, lab, &environment, origin).await {
            Ok(true) => Ok(()),
            Ok(false) => {
                Err(ProviderError::new("the lab was changed by another request").left_behind(&created.provider_ref))
            }
            Err(error) => {
                // The change may be stored although the answer was lost.
                let stored = store::get(&self.db, lab.id).await;
                if stored.is_ok_and(|l| l.is("running") && l.provider_ref.as_ref() == Some(&created.provider_ref)) {
                    return Ok(());
                }
                Err(database(error).left_behind(&created.provider_ref))
            }
        }
    }

    fn reach(&self) -> Reach<'_> {
        let proxmox = &self.settings.proxmox;
        match self.settings.provider.as_str() {
            "proxmox" if !self.vnet_pool.is_empty() => Reach::StagingOwn,
            "proxmox" if !proxmox.sdn_vnet.is_empty() => Reach::StagingShared(&proxmox.sdn_vnet),
            "proxmox" => Reach::StagingShared(&proxmox.bridge),
            "libvirt" | "kvm" | "qemu" => Reach::VirtualMachine,
            _ => Reach::Container,
        }
    }

    /// Removes a machine that no lab uses. Returns it when that fails.
    async fn discard(&self, provider_ref: &str) -> Option<Kept> {
        let name = &self.settings.provider;
        let removed = match self.provider(name) {
            Ok(provider) => provider.remove(provider_ref).await,
            Err(error) => Err(error),
        };
        let error = removed.err()?;
        tracing::error!(provider = %name, provider_ref, %error, "a machine is left behind and needs manual removal");
        Some(Kept { provider: name.clone(), provider_ref: provider_ref.to_owned() })
    }

    pub async fn reset(&self, actor: &Actor, id: Uuid) -> Result<LabOut> {
        let failed = || Error::unavailable("Lab reset failed — infrastructure or persistence unavailable");
        let (lab, config) = store::begin_reset(&self.db, actor, id, &self.limits()).await?;
        let origin = Origin::Reset(actor);
        if let Some(old) = &lab.provider_ref {
            let removed = match self.provider(&lab.provider) {
                Ok(provider) => provider.remove(old).await,
                Err(error) => Err(error),
            };
            if let Err(error) = removed {
                let kept = Kept { provider: lab.provider.clone(), provider_ref: old.clone() };
                store::fail(&self.db, &lab, &error.message, Some(&kept), &origin).await?;
                return Err(failed().because(error));
            }
        }
        self.provision(&lab, &config, &origin).await.map_err(|error| match error.source {
            Some(source) => failed().because(source),
            None => error,
        })?;
        store::show(&self.db, id, None).await
    }

    async fn stop_machine(&self, lab: &Lab) -> Result<()> {
        if !lab.is("running") {
            return Ok(());
        }
        let failed = unavailable("Unable to stop lab environment");
        let machine = lab.provider_ref.as_deref();
        let machine = machine.ok_or_else(|| Error::unavailable("Lab provider reference is missing"))?;
        self.provider(&lab.provider).map_err(&failed)?.stop(machine).await.map_err(&failed)
    }

    pub async fn stop(&self, actor: &Actor, id: Uuid) -> Result<LabOut> {
        let lab = self.accessible(actor, id).await?;
        self.stop_machine(&lab).await?;
        store::stopped(&self.db, actor, id, lab.provider_ref.as_deref()).await?;
        store::show(&self.db, id, None).await
    }

    pub async fn extend(&self, actor: &Actor, id: Uuid, minutes: i64) -> Result<LabOut> {
        store::extend(&self.db, actor, id, minutes, self.settings.max_expiry_minutes).await?;
        store::show(&self.db, id, None).await
    }

    pub async fn expire(&self, actor: &Actor, id: Uuid) -> Result<LabOut> {
        let lab = self.accessible(actor, id).await?;
        End::Expire.check(&lab)?;
        self.stop_machine(&lab).await?;
        store::ended(&self.db, actor, id, lab.provider_ref.as_deref(), End::Expire).await?;
        store::show(&self.db, id, None).await
    }

    /// Expires active labs belonging to a student after they solve or reset a challenge.
    /// Infrastructure failures are logged so an already-committed database action still succeeds.
    pub async fn close_for_challenge(&self, actor: &Actor, challenge_id: Uuid) -> usize {
        self.close_for_user_challenge(actor, actor.id, challenge_id).await
    }

    pub async fn close_for_user_challenge(&self, actor: &Actor, user_id: Uuid, challenge_id: Uuid) -> usize {
        let active = match store::active_for_challenge(&self.db, user_id, challenge_id).await {
            Ok(labs) => labs,
            Err(error) => {
                tracing::warn!(%challenge_id, %user_id, ?error, "could not list active labs to close");
                return 0;
            }
        };
        let mut closed = 0;
        for lab in active {
            match self.expire(actor, lab.id).await {
                Ok(_) => closed += 1,
                Err(error) => tracing::warn!(lab = %lab.id, ?error, "could not close lab"),
            }
        }
        closed
    }

    pub async fn close_all_for_challenge(&self, actor: &Actor, challenge_id: Uuid) -> usize {
        let active = match store::active_all_for_challenge(&self.db, challenge_id).await {
            Ok(labs) => labs,
            Err(error) => {
                tracing::warn!(%challenge_id, ?error, "could not list active labs for challenge reset");
                return 0;
            }
        };
        let mut closed = 0;
        for lab in active {
            match self.expire(actor, lab.id).await {
                Ok(_) => closed += 1,
                Err(error) => tracing::warn!(lab = %lab.id, ?error, "could not close lab after challenge reset"),
            }
        }
        closed
    }

    /// Stops and removes the machine, whatever state the lab is in.
    pub async fn terminate(&self, actor: &Actor, id: Uuid) -> Result<store::LabAdminOut> {
        actor.require(cyberlab_domain::Permission::LabAdmin)?;
        let lab = store::get(&self.db, id).await?;
        End::Terminate.check(&lab)?;
        if let Some(machine) = &lab.provider_ref {
            let failed = unavailable("Unable to terminate lab environment");
            self.provider(&lab.provider).map_err(&failed)?.remove(machine).await.map_err(&failed)?;
        }
        store::ended(&self.db, actor, id, lab.provider_ref.as_deref(), End::Terminate).await?;
        store::show_admin(&self.db, id).await
    }

    pub async fn accessible(&self, actor: &Actor, id: Uuid) -> Result<Lab> {
        let lab = store::get(&self.db, id).await?;
        lab.check_access(actor)?;
        Ok(lab)
    }

    pub async fn status(&self, actor: &Actor, id: Uuid) -> Result<Map<String, Value>> {
        let lab = self.accessible(actor, id).await?;
        let Some(machine) = &lab.provider_ref else {
            let nothing = json!({"status": lab.status, "detail": "no provider ref", "provider": lab.provider});
            return Ok(provider::object(nothing));
        };
        let mut status = match self.provider(&lab.provider) {
            Ok(provider) => provider.status(machine).await,
            Err(error) => provider::object(json!({"error": error.message})),
        };
        status.insert("lab_id".into(), json!(lab.id));
        status.insert("provider".into(), json!(lab.provider));
        Ok(status)
    }

    pub async fn logs(&self, actor: &Actor, id: Uuid, tail: u32) -> Result<Value> {
        let lab = self.accessible(actor, id).await?;
        let Some(machine) = &lab.provider_ref else {
            return Ok(json!({"logs": "", "detail": "no provider ref"}));
        };
        let logs = match self.provider(&lab.provider) {
            Ok(provider) => provider.logs(machine, tail).await,
            Err(error) => format!("[logs unavailable: {error}]"),
        };
        Ok(json!({"lab_id": lab.id, "provider": lab.provider, "logs": logs}))
    }

    pub async fn open_terminal(&self, lab: &Lab) -> Result<docker::TerminalSession> {
        if lab.provider != "docker" {
            return Err(Error::bad_request("Web terminal is only supported for Docker labs"));
        }
        let machine =
            lab.provider_ref.as_deref().ok_or_else(|| Error::unavailable("Lab provider reference is missing"))?;
        self.docker.open_terminal(machine).await.map_err(unavailable("Unable to open lab terminal"))
    }

    pub async fn resize_terminal(&self, exec_id: &str, cols: u16, rows: u16) -> Result<()> {
        self.docker.resize_terminal(exec_id, cols, rows).await.map_err(unavailable("Unable to resize lab terminal"))
    }

    /// Ends overdue labs, fails stuck ones, and removes old stopped/expired/failed machines.
    /// Returns how many changed. A machine that cannot be stopped or removed is tried again next time.
    pub async fn sweep(&self) -> Result<usize> {
        let mut changed = store::time_out(&self.db, self.settings.provisioning_timeout_minutes).await?;
        for lab in store::overdue(&self.db).await? {
            match self.stop_machine(&lab).await {
                Ok(()) => changed += usize::from(store::expired(&self.db, &lab).await?),
                Err(error) => tracing::warn!(lab = %lab.id, ?error, "an overdue lab could not be stopped"),
            }
        }
        if self.settings.gc_after_hours > 0 {
            for lab in store::reapable(&self.db, self.settings.gc_after_hours).await? {
                let Some(machine) = lab.provider_ref.as_deref() else { continue };
                let removed = match self.provider(&lab.provider) {
                    Ok(provider) => provider.remove(machine).await,
                    Err(error) => Err(error),
                };
                if let Err(error) = removed {
                    tracing::warn!(lab = %lab.id, ?error, "an old lab machine could not be removed");
                    continue;
                }
                if store::reaped(&self.db, &lab).await? {
                    changed += 1;
                    if lab.provider == "docker"
                        && let Some(network) = lab.network_name.as_deref()
                        && !store::network_in_use(&self.db, network).await?
                        && let Err(error) = self.docker.remove_network(network).await
                    {
                        tracing::warn!(network, ?error, "an unused Docker lab network could not be removed");
                    }
                }
            }
        }
        Ok(changed)
    }
}
