//! WireGuard peers. The database is the ledger; a [`PeerServer`] applies it to the real interface.
use crate::audit::{self, Actor};
use crate::db::{Db, Js, Sql, record};
use chrono::{DateTime, TimeDelta, Utc};
use cyberlab_domain::{Error, Result, vpn as rules};
use std::future::Future;
use tokio_postgres::types::Json;
use uuid::Uuid;

/// One change of the interface at a time, across all processes.
const LOCK: i64 = 417_382_991;

record! {
    pub struct VPNPeerOut {
        pub id: Uuid,
        pub user_id: Uuid,
        pub public_key: String,
        pub allocated_ip: String,
        pub is_active: bool,
        #[schema(value_type = Option<Vec<String>>)]
        pub allowed_subnets: Js<Option<Vec<String>>>,
        pub expires_at: Option<DateTime<Utc>>,
        pub created_at: DateTime<Utc>,
    }
}

/// The WireGuard interface.
pub trait PeerServer: Sync {
    fn install(&self, public_key: &str, ip: &str) -> impl Future<Output = Result<()>> + Send;
    fn remove(&self, public_key: &str, ip: &str) -> impl Future<Output = Result<()>> + Send;
}

const ACTIVE: &str = "SELECT * FROM vpn_peers WHERE user_id = $1 AND is_active ORDER BY created_at LIMIT 1";

fn expired(peer: &VPNPeerOut) -> bool {
    peer.expires_at.is_some_and(|at| at <= Utc::now())
}

pub async fn active(db: &Db, user_id: Uuid) -> Result<Option<VPNPeerOut>> {
    let peer: Option<VPNPeerOut> = db.get().await?.opt(ACTIVE, &[&user_id]).await?;
    Ok(peer.filter(|peer| !expired(peer)))
}

/// Returns the active peer or registers `public_key`. The flag tells whether the peer is new.
/// Without a server this only writes the ledger, which is a development preview.
pub async fn register(
    db: &Db,
    actor: &Actor,
    server: Option<&impl PeerServer>,
    public_key: Option<&str>,
) -> Result<(VPNPeerOut, bool)> {
    let mut client = db.get().await?;
    let tx = client.transaction().await?;
    tx.execute("SELECT pg_advisory_xact_lock($1)", &[&LOCK]).await?;
    if let Some(peer) = tx.opt::<VPNPeerOut>(ACTIVE, &[&actor.id]).await? {
        if let Some(server) = server {
            if public_key.is_some_and(|key| key != peer.public_key) {
                return Err(Error::conflict("An active VPN peer already exists for another key; revoke it first."));
            }
            if expired(&peer) {
                return Err(Error::conflict("VPN peer expired; revoke it first."));
            }
            // The interface may have restarted since the peer was installed.
            server.install(&peer.public_key, &peer.allocated_ip).await?;
        }
        return Ok((peer, false));
    }
    let public_key = public_key.ok_or_else(|| Error::internal("A new peer needs a public key"))?;
    let taken: bool = tx
        .scalar("SELECT EXISTS (SELECT 1 FROM vpn_peers WHERE public_key = $1 AND is_active)", &[&public_key])
        .await?;
    if taken {
        return Err(Error::conflict("This public key is already registered."));
    }
    // An address that was never used comes first, so a revoked one rests as long as possible.
    let used: Vec<String> = tx.column("SELECT allocated_ip FROM vpn_peers", &[]).await?;
    let ip = match rules::free_address(&used) {
        Ok(ip) => ip,
        Err(_) => rules::free_address(&tx.column("SELECT allocated_ip FROM vpn_peers WHERE is_active", &[]).await?)?,
    };
    let peer = tx
        .one(
            "INSERT INTO vpn_peers (id, user_id, public_key, allocated_ip, is_active, allowed_subnets, expires_at)
             VALUES (gen_random_uuid(), $1, $2, $3, true, $4, $5) RETURNING *",
            &[
                &actor.id,
                &public_key,
                &ip,
                &Json(rules::ALLOWED_SUBNETS),
                &(Utc::now() + TimeDelta::days(rules::PEER_DAYS)),
            ],
        )
        .await?;
    actor.audit(&tx, "vpn.peer_create", &ip, None).await?;
    if let Some(server) = server {
        server.install(public_key, &ip).await?;
    }
    if let Err(error) = tx.commit().await {
        // The ledger did not accept the peer, so it must not stay on the interface.
        if let Some(server) = server {
            server.remove(public_key, &ip).await?;
        }
        return Err(error.into());
    }
    Ok((peer, true))
}

pub async fn revoke(db: &Db, actor: &Actor, server: Option<&impl PeerServer>) -> Result<()> {
    let mut client = db.get().await?;
    let tx = client.transaction().await?;
    tx.execute("SELECT pg_advisory_xact_lock($1)", &[&LOCK]).await?;
    let peers: Vec<VPNPeerOut> = tx
        .rows("UPDATE vpn_peers SET is_active = false WHERE user_id = $1 AND is_active RETURNING *", &[&actor.id])
        .await?;
    if let Some(server) = server {
        for peer in &peers {
            server.remove(&peer.public_key, &peer.allocated_ip).await?;
        }
    }
    actor.audit(&tx, "vpn.peer_revoke", &actor.id.to_string(), None).await?;
    tx.commit().await?;
    Ok(())
}

/// Installs every active peer again and removes the expired ones. Returns how many were checked.
pub async fn reconcile(db: &Db, server: &impl PeerServer) -> Result<usize> {
    let mut client = db.get().await?;
    let tx = client.transaction().await?;
    tx.execute("SELECT pg_advisory_xact_lock($1)", &[&LOCK]).await?;
    let peers: Vec<VPNPeerOut> = tx.rows("SELECT * FROM vpn_peers WHERE is_active ORDER BY created_at", &[]).await?;
    for peer in &peers {
        if expired(peer) {
            server.remove(&peer.public_key, &peer.allocated_ip).await?;
            tx.run("UPDATE vpn_peers SET is_active = false WHERE id = $1", &[&peer.id]).await?;
            audit::write(&tx, "vpn.peer_expire", Some(peer.user_id), Some(&peer.allocated_ip), None, None).await?;
        } else {
            server.install(&peer.public_key, &peer.allocated_ip).await?;
        }
    }
    tx.commit().await?;
    Ok(peers.len())
}
