//! Lab rows and provisioning jobs. No provider is called here; every change of state is guarded by
//! the state the caller expects, so two processes can never both act on the same lab.
use crate::audit::{self, Actor};
use crate::db::{Db, Js, Sql, record};
use chrono::{DateTime, TimeDelta, Utc};
use cyberlab_domain::labs::{self as rules, ACTIVE, BUSY, LabConfig, Limits};
use cyberlab_domain::{Error, Permission, Result};
use serde_json::{Map, Value, json};
use tokio_postgres::types::Json;
use uuid::Uuid;

/// One reservation of a Proxmox network at a time, across all processes.
const POOL_LOCK: i64 = 521_874_190;

record! {
    pub struct LabOut {
        pub id: Uuid,
        pub challenge_id: Uuid,
        pub challenge_title: Option<String>,
        pub challenge_slug: Option<String>,
        pub status: String,
        pub connection_hint: Option<String>,
        pub network_name: Option<String>,
        pub container_name: Option<String>,
        pub expires_at: Option<DateTime<Utc>>,
        pub created_at: DateTime<Utc>,
        pub updated_at: DateTime<Utc>,
        pub error_message: Option<String>,
        pub job_id: Option<Uuid>,
        pub time_remaining_seconds: Option<i32>,
    }
    pub struct LabAdminOut {
        pub id: Uuid,
        pub challenge_id: Uuid,
        pub challenge_title: Option<String>,
        pub challenge_slug: Option<String>,
        pub status: String,
        pub connection_hint: Option<String>,
        pub network_name: Option<String>,
        pub container_name: Option<String>,
        pub expires_at: Option<DateTime<Utc>>,
        pub created_at: DateTime<Utc>,
        pub updated_at: DateTime<Utc>,
        pub error_message: Option<String>,
        pub job_id: Option<Uuid>,
        pub time_remaining_seconds: Option<i32>,
        pub user_id: Uuid,
        pub user_display_name: Option<String>,
        pub user_email: Option<String>,
    }
    /// The internal view of a lab, with the handle of its machine.
    pub struct Lab {
        pub id: Uuid,
        pub user_id: Uuid,
        pub challenge_id: Uuid,
        pub status: String,
        pub provider: String,
        pub provider_ref: Option<String>,
        pub network_name: Option<String>,
        pub container_name: Option<String>,
        pub connection_hint: Option<String>,
        pub error_message: Option<String>,
        pub expires_at: Option<DateTime<Utc>>,
    }
}

const OUT: &str = "l.id, l.challenge_id, c.title AS challenge_title, c.slug AS challenge_slug, l.status,
    l.connection_hint, l.network_name, l.container_name, l.expires_at, l.created_at, l.updated_at, l.error_message";
const JOINS: &str = "FROM lab_instances l LEFT JOIN challenges c ON c.id = l.challenge_id
    LEFT JOIN users u ON u.id = l.user_id";
const LAB: &str =
    "SELECT id, user_id, challenge_id, status, provider, COALESCE(provider_ref, container_id) AS provider_ref,
    network_name, container_name, connection_hint, error_message, expires_at FROM lab_instances";

fn out(filter: &str) -> String {
    format!(
        "SELECT {OUT}, $2::uuid AS job_id,
                greatest(0, floor(extract(epoch FROM l.expires_at - now())))::int AS time_remaining_seconds
         {JOINS} WHERE {filter}"
    )
}

fn missing() -> Error {
    Error::not_found("Lab not found")
}

impl Lab {
    pub fn check_access(&self, actor: &Actor) -> Result<()> {
        if self.user_id == actor.id { Ok(()) } else { actor.require(Permission::LabAdmin) }
    }
    pub fn is(&self, status: &str) -> bool {
        self.status == status
    }
}

pub async fn get(db: &Db, id: Uuid) -> Result<Lab> {
    db.get().await?.opt(&format!("{LAB} WHERE id = $1"), &[&id]).await?.ok_or_else(missing)
}

pub async fn show(db: &Db, id: Uuid, job_id: Option<Uuid>) -> Result<LabOut> {
    db.get().await?.opt(&out("l.id = $1"), &[&id, &job_id]).await?.ok_or_else(missing)
}

pub async fn mine(db: &Db, user_id: Uuid) -> Result<Vec<LabOut>> {
    let sql = format!("{} ORDER BY l.created_at DESC, l.id", out("l.user_id = $1"));
    Ok(db.get().await?.rows(&sql, &[&user_id, &None::<Uuid>]).await?)
}

fn admin(filter: &str) -> String {
    format!(
        "SELECT {OUT}, NULL::uuid AS job_id, NULL::int AS time_remaining_seconds, l.user_id,
                u.display_name AS user_display_name, u.email AS user_email {JOINS} WHERE {filter}"
    )
}

pub async fn show_admin(db: &Db, id: Uuid) -> Result<LabAdminOut> {
    db.get().await?.opt(&admin("l.id = $1"), &[&id]).await?.ok_or_else(missing)
}

pub async fn list(
    db: &Db,
    status: Option<&str>,
    user_id: Option<Uuid>,
    limit: i64,
    offset: i64,
) -> Result<(Vec<LabAdminOut>, i64)> {
    let client = db.get().await?;
    let filter = "($1::text IS NULL OR l.status = $1) AND ($2::uuid IS NULL OR l.user_id = $2)";
    let total =
        client.scalar(&format!("SELECT count(*) FROM lab_instances l WHERE {filter}"), &[&status, &user_id]).await?;
    let items = client
        .rows(
            &format!("{} ORDER BY l.created_at DESC, l.id LIMIT $3 OFFSET $4", admin(filter)),
            &[&status, &user_id, &limit, &offset],
        )
        .await?;
    Ok((items, total))
}

/// How many labs are in each state.
pub async fn counts(db: &Db) -> Result<Vec<(String, i64)>> {
    Ok(db.get().await?.rows("SELECT status, count(*) FROM lab_instances GROUP BY status", &[]).await?)
}

/// The effective configuration of a challenge, or an error when it has no lab.
pub async fn config(db: &impl Sql, challenge_id: Uuid, limits: &Limits<'_>) -> Result<LabConfig> {
    type Row = (Option<String>, Js<Map<String, Value>>, Option<String>);
    let row = db
        .opt::<Row>(
            "SELECT c.environment_type, c.lab_config, CASE WHEN v.config_snapshot IS NULL THEN NULL
                    ELSE COALESCE(NULLIF(v.image_ref, ''), NULLIF(v.config_snapshot ->> 'base_image', '')) END
             FROM challenges c LEFT JOIN machine_template_versions v ON v.id = c.template_version_id WHERE c.id = $1",
            &[&challenge_id],
        )
        .await?;
    let (kind, config, image) = row.ok_or_else(|| Error::not_found("Challenge not found"))?;
    if !kind.as_deref().is_some_and(cyberlab_domain::challenges::has_lab) {
        return Err(Error::bad_request("This challenge does not provide a lab environment."));
    }
    Ok(LabConfig::resolve(&config.0, image.as_deref(), limits))
}

pub enum Launch {
    /// The person already has an active lab for this challenge.
    Existing {
        lab_id: Uuid,
        job_id: Option<Uuid>,
    },
    New {
        lab_id: Uuid,
        job_id: Option<Uuid>,
        config: LabConfig,
    },
}

pub struct LaunchRequest<'a> {
    pub challenge_id: Uuid,
    pub provider: &'a str,
    /// Proxmox networks prepared by an operator; empty for every other setup.
    pub vnet_pool: &'a [String],
    pub limits: Limits<'a>,
    /// A queued lab is created by the worker.
    pub queue: bool,
    pub idempotency_key: Option<&'a str>,
}

async fn is_solved(tx: &impl Sql, user_id: Uuid, challenge_id: Uuid) -> Result<bool> {
    Ok(tx
        .scalar(
            "SELECT EXISTS (SELECT 1 FROM submissions WHERE user_id = $1 AND challenge_id = $2 AND is_correct)",
            &[&user_id, &challenge_id],
        )
        .await?)
}

pub async fn active_for_challenge(db: &Db, user_id: Uuid, challenge_id: Uuid) -> Result<Vec<Lab>> {
    let sql = format!("{LAB} WHERE user_id = $1 AND challenge_id = $2 AND status = ANY($3)");
    Ok(db.get().await?.rows(&sql, &[&user_id, &challenge_id, &&ACTIVE[..]]).await?)
}

pub async fn active_all_for_challenge(db: &Db, challenge_id: Uuid) -> Result<Vec<Lab>> {
    let sql = format!("{LAB} WHERE challenge_id = $1 AND status = ANY($2)");
    Ok(db.get().await?.rows(&sql, &[&challenge_id, &&ACTIVE[..]]).await?)
}

pub async fn launch(db: &Db, actor: &Actor, request: &LaunchRequest<'_>) -> Result<Launch> {
    let mut client = db.get().await?;
    let tx = client.transaction().await?;
    let slug: Option<String> = tx
        .column("SELECT slug FROM challenges WHERE id = $1 AND status = 'published'", &[&request.challenge_id])
        .await?
        .pop();
    let slug = slug.ok_or_else(|| Error::not_found("Challenge not found"))?;
    let config = config(&tx, request.challenge_id, &request.limits).await?;
    // Launches of one person run one after another, so the limit cannot be passed by parallel requests.
    if tx.run("SELECT 1 FROM users WHERE id = $1 FOR UPDATE", &[&actor.id]).await? == 0 {
        return Err(Error::forbidden("User not found"));
    }
    if is_solved(&tx, actor.id, request.challenge_id).await? {
        return Err(Error::conflict("Challenge already solved — lab is closed"));
    }
    let active: Vec<(Uuid, Uuid)> = tx
        .rows(
            "SELECT id, challenge_id FROM lab_instances WHERE user_id = $1 AND status = ANY($2)",
            &[&actor.id, &&ACTIVE[..]],
        )
        .await?;
    if let Some((lab_id, _)) = active.iter().find(|(_, challenge)| *challenge == request.challenge_id) {
        let job_id = tx
            .column(
                "SELECT id FROM provisioning_jobs WHERE lab_instance_id = $1 ORDER BY created_at DESC LIMIT 1",
                &[lab_id],
            )
            .await?
            .pop();
        return Ok(Launch::Existing { lab_id: *lab_id, job_id });
    }
    if active.len() as i64 >= config.max_instances {
        return Err(rules::limit_reached(config.max_instances));
    }
    let network = reserve_network(&tx, actor.id, request.vnet_pool).await?;
    let lab_id: Uuid = tx
        .scalar(
            "INSERT INTO lab_instances (id, user_id, challenge_id, status, network_name, provider)
             VALUES (gen_random_uuid(), $1, $2, $3, $4, $5) RETURNING id",
            &[
                &actor.id,
                &request.challenge_id,
                &if request.queue { "queued" } else { "provisioning" },
                &network,
                &request.provider,
            ],
        )
        .await?;
    let mut job_id = None;
    if request.queue {
        // The lab and its job appear together, so a queued lab always has a job.
        job_id = Some(
            tx.scalar(
                "INSERT INTO provisioning_jobs (id, lab_instance_id, user_id, challenge_id, idempotency_key, config)
                 VALUES (gen_random_uuid(), $1, $2, $3, $4, $5) RETURNING id",
                &[&lab_id, &actor.id, &request.challenge_id, &request.idempotency_key, &Json(&config)],
            )
            .await?,
        );
        actor.audit(&tx, "lab.launch_queued", &slug, None).await?;
    }
    tx.commit().await?;
    Ok(Launch::New { lab_id, job_id, config })
}

/// Reserves a prepared network for one person for good. Stopping a lab does not release it: only an
/// operator can prove that no machine, route or VPN rule still uses the network.
async fn reserve_network(tx: &impl Sql, user_id: Uuid, pool: &[String]) -> Result<String> {
    if pool.is_empty() {
        return Ok(rules::network_name(user_id));
    }
    tx.run("SELECT pg_advisory_xact_lock($1)", &[&POOL_LOCK]).await?;
    let lease = async |vnet: &str, owner: Uuid, event: &str| -> Result<()> {
        tx.run("INSERT INTO proxmox_sdn_leases (vnet, user_id) VALUES ($1, $2)", &[&vnet, &owner]).await?;
        let details = json!({"owner_user_id": owner});
        audit::write(tx, event, Some(owner), Some(vnet), None, Some(details)).await
    };
    let mut owners: std::collections::HashMap<String, Uuid> = tx
        .rows::<(String, Uuid)>("SELECT vnet, user_id FROM proxmox_sdn_leases WHERE vnet = ANY($1)", &[&pool])
        .await?
        .into_iter()
        .collect();
    let history: Vec<(String, Uuid)> = tx
        .rows("SELECT DISTINCT network_name, user_id FROM lab_instances WHERE network_name = ANY($1)", &[&pool])
        .await?;
    for (vnet, owner) in history {
        match owners.get(&vnet) {
            Some(known) if *known != owner => {
                return Err(Error::unavailable("Conflicting historical SDN VNet assignments"));
            }
            Some(_) => {}
            None => {
                lease(&vnet, owner, "proxmox.sdn.backfill").await?;
                owners.insert(vnet, owner);
            }
        }
    }
    let mut own = pool.iter().filter(|vnet| owners.get(*vnet) == Some(&user_id));
    match (own.next(), own.next()) {
        (Some(vnet), None) => return Ok(vnet.clone()),
        (Some(_), Some(_)) => return Err(Error::unavailable("Ambiguous SDN VNet assignment")),
        _ => {}
    }
    let free = pool.iter().find(|vnet| !owners.contains_key(*vnet));
    let free = free.ok_or_else(|| Error::unavailable("No unassigned staging SDN VNet available"))?;
    lease(free, user_id, "proxmox.sdn.reserve").await?;
    Ok(free.clone())
}

/// Moves a lab from one state to the next. Returns false when another process changed it first.
pub async fn advance(db: &Db, id: Uuid, from: &str, to: &str) -> Result<bool> {
    let sql = "UPDATE lab_instances SET status = $3, updated_at = now() WHERE id = $1 AND status = $2";
    Ok(db.get().await?.run(sql, &[&id, &from, &to]).await? == 1)
}

/// A machine that was created and holds its flag.
pub struct Environment {
    pub provider: String,
    pub provider_ref: String,
    pub name: String,
    pub flag_hash: String,
    pub flag_path: String,
    pub hint: String,
    pub minutes: i64,
}

/// Who asked for the machine, which decides the audit entry.
pub enum Origin<'a> {
    Launch(&'a Actor),
    Job(Uuid),
    Reset(&'a Actor),
}

impl Origin<'_> {
    fn expected_state(&self) -> &'static str {
        if matches!(self, Self::Reset(_)) { "resetting" } else { "starting" }
    }
}

/// Records a running machine. Returns false when the lab is no longer waiting for it; the caller
/// must then remove the machine.
pub async fn complete(db: &Db, lab: &Lab, environment: &Environment, origin: &Origin<'_>) -> Result<bool> {
    let mut client = db.get().await?;
    let tx = client.transaction().await?;
    if let Origin::Job(job) = origin {
        let sql = "UPDATE provisioning_jobs SET status = 'completed', completed_at = now(), updated_at = now()
                   WHERE id = $1 AND status = 'running'";
        if tx.run(sql, &[job]).await? == 0 {
            return Ok(false);
        }
    }
    let e = environment;
    let changed = tx
        .run(
            "UPDATE lab_instances SET status = 'running', provider = $3, provider_ref = $4::text, container_id = left($4::text, 128),
                    container_name = $5, flag_hash = $6, flag_path = $7, connection_hint = $8, error_message = NULL,
                    expires_at = now() + make_interval(mins => $9::int), updated_at = now()
             WHERE id = $1 AND status = $2",
            &[
                &lab.id, &origin.expected_state(), &e.provider, &e.provider_ref, &e.name, &e.flag_hash, &e.flag_path,
                &e.hint, &i32::try_from(e.minutes)?,
            ],
        )
        .await?;
    if changed == 0 {
        return Ok(false);
    }
    let target = lab.id.to_string();
    match origin {
        Origin::Launch(actor) => {
            let slug: String = tx.scalar("SELECT slug FROM challenges WHERE id = $1", &[&lab.challenge_id]).await?;
            actor.audit(&tx, "lab.launch", &slug, None).await?;
        }
        Origin::Reset(actor) => actor.audit(&tx, "lab.reset", &target, None).await?,
        Origin::Job(_) => {
            audit::write(&tx, "lab.provisioning.complete", Some(lab.user_id), Some(&target), None, None).await?;
        }
    }
    tx.commit().await?;
    Ok(true)
}

/// A machine that could not be removed. It stays on record for an administrator.
pub struct Kept {
    pub provider: String,
    pub provider_ref: String,
}

pub async fn fail(db: &Db, lab: &Lab, message: &str, kept: Option<&Kept>, origin: &Origin<'_>) -> Result<bool> {
    let mut client = db.get().await?;
    let tx = client.transaction().await?;
    let message: String = message.chars().take(4096).collect();
    let states: &[&str] =
        if matches!(origin, Origin::Reset(_)) { &["resetting"] } else { &["provisioning", "starting"] };
    let changed = tx
        .run(
            "UPDATE lab_instances SET status = 'failed', error_message = $3, provider_ref = $4::text,
                    container_id = left($4::text, 128), provider = COALESCE($5, provider), updated_at = now()
             WHERE id = $1 AND status = ANY($2)",
            &[&lab.id, &states, &message, &kept.map(|k| &k.provider_ref), &kept.map(|k| &k.provider)],
        )
        .await?;
    if changed == 0 {
        return Ok(false);
    }
    let target = lab.id.to_string();
    let details = Some(json!({"cleanup_failed": kept.is_some()}));
    match origin {
        Origin::Job(job) => {
            tx.run(
                "UPDATE provisioning_jobs SET status = 'failed', error_message = $2, completed_at = now(),
                        updated_at = now() WHERE id = $1",
                &[job, &message],
            )
            .await?;
            audit::write(&tx, "lab.provisioning.failure", Some(lab.user_id), Some(&target), None, details).await?;
        }
        Origin::Launch(actor) => actor.audit(&tx, "lab.provisioning.failure", &target, details).await?,
        Origin::Reset(actor) => actor.audit(&tx, "lab.reset.failure", &target, details).await?,
    }
    tx.commit().await?;
    Ok(true)
}

/// Takes the oldest waiting job. A lab that left the queue in the meantime ends its job.
pub async fn claim_job(db: &Db) -> Result<Option<(Uuid, Lab, LabConfig)>> {
    let mut client = db.get().await?;
    let tx = client.transaction().await?;
    let job: Option<(Uuid, Uuid, Uuid, Option<Json<LabConfig>>)> = tx
        .opt(
            "UPDATE provisioning_jobs SET status = 'running', started_at = now(), updated_at = now()
             WHERE id = (SELECT id FROM provisioning_jobs WHERE status = 'pending'
                         ORDER BY created_at LIMIT 1 FOR UPDATE SKIP LOCKED)
             RETURNING id, lab_instance_id, user_id, config",
            &[],
        )
        .await?;
    let Some((job_id, lab_id, user_id, config)) = job else { return Ok(None) };
    let lab: Option<Lab> = tx.opt(&format!("{LAB} WHERE id = $1 FOR UPDATE"), &[&lab_id]).await?;
    let target = lab_id.to_string();
    let claimed = match (lab, config) {
        (Some(lab), Some(config)) if lab.is("queued") => {
            tx.run("UPDATE lab_instances SET status = 'provisioning', updated_at = now() WHERE id = $1", &[&lab_id])
                .await?;
            audit::write(&tx, "lab.provisioning.claim", Some(user_id), Some(&target), None, None).await?;
            Some((job_id, lab, config.0))
        }
        _ => {
            tx.run(
                "UPDATE provisioning_jobs SET status = 'failed', completed_at = now(),
                        error_message = 'Lab is no longer queued for provisioning' WHERE id = $1",
                &[&job_id],
            )
            .await?;
            audit::write(&tx, "lab.provisioning.reject", Some(user_id), Some(&target), None, None).await?;
            None
        }
    };
    tx.commit().await?;
    Ok(claimed)
}

async fn locked(tx: &impl Sql, id: Uuid, actor: &Actor) -> Result<Lab> {
    let lab: Lab = tx.opt(&format!("{LAB} WHERE id = $1 FOR UPDATE"), &[&id]).await?.ok_or_else(missing)?;
    lab.check_access(actor)?;
    Ok(lab)
}

/// Records that the machine `expected_ref` was stopped.
pub async fn stopped(db: &Db, actor: &Actor, id: Uuid, expected_ref: Option<&str>) -> Result<()> {
    let mut client = db.get().await?;
    let tx = client.transaction().await?;
    let lab = locked(&tx, id, actor).await?;
    match lab.status.as_str() {
        "stopped" => return Ok(()),
        "running" if lab.provider_ref.as_deref() == expected_ref => {}
        "running" => return Err(Error::conflict("Lab provider changed during stop; retry")),
        status => return Err(Error::conflict(format!("Cannot stop lab in status '{status}'"))),
    }
    tx.run("UPDATE lab_instances SET status = 'stopped', updated_at = now() WHERE id = $1", &[&id]).await?;
    actor.audit(&tx, "lab.stop", &id.to_string(), None).await?;
    tx.commit().await?;
    Ok(())
}

pub async fn extend(db: &Db, actor: &Actor, id: Uuid, minutes: i64, max_minutes: i64) -> Result<()> {
    let mut client = db.get().await?;
    let tx = client.transaction().await?;
    let lab = locked(&tx, id, actor).await?;
    if !lab.is("running") {
        let status = lab.status;
        return Err(Error::bad_request(format!("Cannot extend lab in status '{status}' (must be running)")));
    }
    if lab.expires_at.is_some_and(|at| at < Utc::now()) {
        return Err(Error::bad_request("Cannot extend an already expired lab. Please reset or relaunch."));
    }
    // The end never moves back, even if the lab already ran past the maximum after a reset.
    tx.run(
        "UPDATE lab_instances SET updated_at = now(), expires_at = greatest(expires_at, least(
             COALESCE(expires_at, now()) + make_interval(mins => $2::int), created_at + make_interval(mins => $3::int)))
         WHERE id = $1",
        &[&id, &i32::try_from(minutes)?, &i32::try_from(max_minutes)?],
    )
    .await?;
    actor.audit(&tx, "lab.extend", &id.to_string(), None).await?;
    tx.commit().await?;
    Ok(())
}

/// Claims a lab for a reset, so that its machine can be replaced.
pub async fn begin_reset(db: &Db, actor: &Actor, id: Uuid, limits: &Limits<'_>) -> Result<(Lab, LabConfig)> {
    let mut client = db.get().await?;
    let tx = client.transaction().await?;
    // The same order of locks as a launch: first the person, then the lab.
    tx.run("SELECT 1 FROM users WHERE id = (SELECT user_id FROM lab_instances WHERE id = $1) FOR UPDATE", &[&id])
        .await?;
    let lab = locked(&tx, id, actor).await?;
    let config = config(&tx, lab.challenge_id, limits).await?;
    if is_solved(&tx, lab.user_id, lab.challenge_id).await? {
        return Err(Error::conflict("Challenge already solved — lab is closed"));
    }
    if lab.is("running") && lab.provider_ref.is_none() {
        return Err(Error::unavailable("Lab provider reference is missing"));
    }
    if !["running", "stopped", "expired"].contains(&lab.status.as_str()) {
        return Err(Error::conflict(format!("Lab state changed during reset: '{}'", lab.status)));
    }
    // A stopped lab becomes active again, so it counts like a launch.
    if !lab.is("running") {
        let active: i64 = tx
            .scalar(
                "SELECT count(*) FROM lab_instances WHERE user_id = $1 AND (status = ANY($2) OR status = 'resetting')",
                &[&lab.user_id, &&ACTIVE[..]],
            )
            .await?;
        if active >= config.max_instances {
            return Err(rules::limit_reached(config.max_instances));
        }
    }
    tx.run("UPDATE lab_instances SET status = 'resetting', updated_at = now() WHERE id = $1", &[&id]).await?;
    actor.audit(&tx, "lab.reset.begin", &id.to_string(), None).await?;
    tx.commit().await?;
    Ok((lab, config))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum End {
    /// The machine was stopped.
    Expire,
    /// The machine was stopped and removed.
    Terminate,
}

impl End {
    pub fn name(self) -> &'static str {
        if self == Self::Expire { "expire" } else { "terminate" }
    }
    /// Another process may still be creating or replacing the machine.
    pub fn check(self, lab: &Lab) -> Result<()> {
        if BUSY.contains(&lab.status.as_str()) {
            return Err(Error::conflict(format!("Cannot {} lab in status '{}'", self.name(), lab.status)));
        }
        if lab.is("running") && lab.provider_ref.is_none() {
            return Err(Error::unavailable("Lab provider reference is missing"));
        }
        Ok(())
    }
}

/// Records the end of a lab after its machine `expected_ref` was stopped or removed.
pub async fn ended(db: &Db, actor: &Actor, id: Uuid, expected_ref: Option<&str>, end: End) -> Result<()> {
    let mut client = db.get().await?;
    let tx = client.transaction().await?;
    let lab = locked(&tx, id, actor).await?;
    if lab.provider_ref.as_deref() != expected_ref {
        return Err(Error::conflict(format!("Lab provider changed during {}; retry", end.name())));
    }
    if lab.is("expired") && end == End::Expire {
        return Ok(());
    }
    end.check(&lab)?;
    if !lab.is("expired") {
        tx.run("UPDATE lab_instances SET status = 'expired', updated_at = now() WHERE id = $1", &[&id]).await?;
        // A queued lab must not be started by the worker any more.
        tx.run(
            "UPDATE provisioning_jobs SET status = 'failed', completed_at = now(), updated_at = now(),
                    error_message = 'Lab was ended before it started' WHERE lab_instance_id = $1 AND status = 'pending'",
            &[&id],
        )
        .await?;
    }
    if end == End::Terminate {
        // The machine is gone, so its handle must not be used again.
        tx.run("UPDATE lab_instances SET provider_ref = NULL, container_id = NULL WHERE id = $1", &[&id]).await?;
    }
    actor.audit(&tx, &format!("lab.{}", end.name()), &id.to_string(), None).await?;
    tx.commit().await?;
    Ok(())
}

/// Running labs whose time is over and whose machine is known. A running lab without a handle cannot
/// be proven stopped, so it stays visible for an operator.
pub async fn overdue(db: &Db) -> Result<Vec<Lab>> {
    let sql = format!(
        "{LAB} WHERE status = 'running' AND expires_at < now() AND COALESCE(provider_ref, container_id) IS NOT NULL"
    );
    Ok(db.get().await?.rows(&sql, &[]).await?)
}

/// Records the automatic end of a lab after its machine was stopped.
pub async fn expired(db: &Db, lab: &Lab) -> Result<bool> {
    let mut client = db.get().await?;
    let tx = client.transaction().await?;
    let changed = tx
        .run(
            "UPDATE lab_instances SET status = 'expired', updated_at = now()
             WHERE id = $1 AND status = 'running' AND expires_at < now() AND COALESCE(provider_ref, container_id) = $2",
            &[&lab.id, &lab.provider_ref],
        )
        .await?;
    if changed == 1 {
        audit::write(&tx, "lab.expire_auto", Some(lab.user_id), Some(&lab.id.to_string()), None, None).await?;
    }
    tx.commit().await?;
    Ok(changed == 1)
}

/// Fails labs whose creation or reset never finished, for example because a process stopped.
/// Waiting in the queue does not count: the time runs from the last change of state.
pub async fn time_out(db: &Db, minutes: i64) -> Result<usize> {
    const MESSAGE: &str = "Provisioning timed out.";
    let mut client = db.get().await?;
    let tx = client.transaction().await?;
    let since = Utc::now() - TimeDelta::minutes(minutes);
    let stuck: Vec<(Uuid, Uuid)> = tx
        .rows(
            "UPDATE lab_instances SET status = 'failed', error_message = $2, updated_at = now()
             WHERE id IN (SELECT id FROM lab_instances WHERE status IN ('provisioning', 'starting', 'resetting')
                          AND updated_at < $1 FOR UPDATE SKIP LOCKED)
             RETURNING id, user_id",
            &[&since, &MESSAGE],
        )
        .await?;
    for (lab_id, user_id) in &stuck {
        let job: Option<Uuid> = tx
            .column(
                "UPDATE provisioning_jobs SET status = 'failed', completed_at = now(), updated_at = now(),
                        error_message = $2 WHERE lab_instance_id = $1 AND status = 'running' RETURNING id",
                &[lab_id, &MESSAGE],
            )
            .await?
            .pop();
        let details = job.map(|job| json!({"job_id": job}));
        audit::write(&tx, "lab.provisioning_timeout", Some(*user_id), Some(&lab_id.to_string()), None, details).await?;
    }
    tx.commit().await?;
    Ok(stuck.len())
}

/// Stopped, expired or failed labs whose machines are old enough to be deleted automatically.
pub async fn reapable(db: &Db, hours: i64) -> Result<Vec<Lab>> {
    let sql = format!(
        "{LAB} WHERE status IN ('stopped', 'expired', 'failed')
                AND updated_at < now() - make_interval(hours => $1::int)
                AND COALESCE(provider_ref, container_id) IS NOT NULL"
    );
    Ok(db.get().await?.rows(&sql, &[&i32::try_from(hours)?]).await?)
}

/// Records the automatic removal of a stopped, expired or failed lab's machine.
pub async fn reaped(db: &Db, lab: &Lab) -> Result<bool> {
    let mut client = db.get().await?;
    let tx = client.transaction().await?;
    let changed = tx
        .run(
            "UPDATE lab_instances SET status = 'terminated', provider_ref = NULL, container_id = NULL, updated_at = now()
             WHERE id = $1 AND status IN ('stopped', 'expired', 'failed')
               AND COALESCE(provider_ref, container_id) = $2",
            &[&lab.id, &lab.provider_ref],
        )
        .await?;
    if changed == 1 {
        audit::write(&tx, "lab.reap_auto", Some(lab.user_id), Some(&lab.id.to_string()), None, None).await?;
    }
    tx.commit().await?;
    Ok(changed == 1)
}

/// Whether any lab still has a machine or active lease on `network`.
pub async fn network_in_use(db: &Db, network: &str) -> Result<bool> {
    Ok(db
        .get()
        .await?
        .scalar(
            "SELECT EXISTS (
                 SELECT 1 FROM lab_instances
                 WHERE network_name = $1 AND (status = ANY($2) OR COALESCE(provider_ref, container_id) IS NOT NULL)
             )",
            &[&network, &&ACTIVE[..]],
        )
        .await?)
}
