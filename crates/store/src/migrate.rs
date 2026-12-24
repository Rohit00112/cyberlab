//! Applies the SQL files in `migrations/`. Files are embedded, so a binary always carries its schema.
use crate::db::{Db, Sql};
use cyberlab_domain::{Error, Result};

const MIGRATIONS: [(i32, &str, &str); 5] = [
    (1, "baseline", include_str!("../../../migrations/0001_baseline.sql")),
    (2, "repair_provisioning_jobs", include_str!("../../../migrations/0002_repair_provisioning_jobs.sql")),
    (3, "notification_reads", include_str!("../../../migrations/0003_notification_reads.sql")),
    (4, "reuse_vpn_addresses", include_str!("../../../migrations/0004_reuse_vpn_addresses.sql")),
    (5, "challenge_allow_reset", include_str!("../../../migrations/0005_challenge_allow_reset.sql")),
];

/// The last revision of the Python service. Its schema equals migration 1.
const ALEMBIC_HEAD: &str = "b7a91c2e5f60";
const LOCK: i64 = 730_142_885;

pub const LATEST: i32 = MIGRATIONS[MIGRATIONS.len() - 1].0;

/// Brings the database to the latest version and returns the migrations that ran.
/// Everything happens in one transaction, so a failure changes nothing.
pub async fn run(db: &Db) -> Result<Vec<&'static str>> {
    let mut client = db.get().await?;
    let tx = client.transaction().await?;
    tx.execute("SELECT pg_advisory_xact_lock($1)", &[&LOCK]).await?;
    let has = async |table: &str| -> Result<bool> {
        Ok(tx.query_one("SELECT to_regclass($1) IS NOT NULL", &[&table]).await?.try_get(0)?)
    };
    let mut current = 0;
    if has("schema_migrations").await? {
        current = tx.query_one("SELECT coalesce(max(version), 0) FROM schema_migrations", &[]).await?.try_get(0)?;
    } else {
        tx.batch_execute(
            "CREATE TABLE schema_migrations (
                 version    integer     PRIMARY KEY,
                 name       text        NOT NULL,
                 applied_at timestamptz NOT NULL DEFAULT now()
             )",
        )
        .await?;
        if has("alembic_version").await? {
            let revisions: Vec<String> = tx.column("SELECT version_num FROM alembic_version", &[]).await?;
            if revisions != [ALEMBIC_HEAD] {
                return Err(Error::internal(format!(
                    "The database is at Alembic revision {revisions:?}. Upgrade it to {ALEMBIC_HEAD} with the last Python release first."
                )));
            }
            tx.execute("INSERT INTO schema_migrations (version, name) VALUES (1, 'baseline')", &[]).await?;
            current = 1;
        } else if has("users").await? {
            return Err(Error::internal("The database has tables but no migration history. Refusing to change it."));
        }
    }
    if current > LATEST {
        return Err(Error::internal(format!(
            "The database is at version {current}, but this program knows only {LATEST}."
        )));
    }
    let mut applied = Vec::new();
    for (version, name, sql) in MIGRATIONS.iter().filter(|(version, ..)| *version > current) {
        tx.batch_execute(sql)
            .await
            .map_err(|e| Error::internal(format!("Migration {version}_{name} failed")).because(e))?;
        tx.execute("INSERT INTO schema_migrations (version, name) VALUES ($1, $2)", &[version, name]).await?;
        applied.push(*name);
    }
    tx.commit().await?;
    Ok(applied)
}

/// Fails unless the schema is the one this program was built for.
pub async fn check(db: &Db) -> Result<()> {
    let client = db.get().await?;
    let version: i32 = client
        .scalar("SELECT coalesce(max(version), 0) FROM schema_migrations", &[])
        .await
        .map_err(|e| Error::unavailable("The database is not migrated").because(e))?;
    // A newer schema is accepted: migrations only add, so the previous release keeps working during an upgrade.
    if version < LATEST { Err(Error::unavailable("The database is not migrated")) } else { Ok(()) }
}
