//! The audit log, and who caused an entry.
use crate::db::{Db, Js, Sql, record};
use chrono::{DateTime, Utc};
use cyberlab_domain::{Error, Permission, Result, permissions};
use serde_json::{Map, Value};
use tokio_postgres::types::Json;
use uuid::Uuid;

/// The signed-in person behind a request.
#[derive(Debug, Clone)]
pub struct Actor {
    pub id: Uuid,
    pub roles: Vec<String>,
    pub ip: Option<String>,
}

impl Actor {
    pub fn can(&self, permission: Permission) -> bool {
        permissions::allows(&self.roles, permission)
    }
    pub fn require(&self, permission: Permission) -> Result<()> {
        if self.can(permission) { Ok(()) } else { Err(Error::forbidden("Forbidden")) }
    }
    pub async fn audit(&self, tx: &impl Sql, event: &str, target: &str, details: Option<Value>) -> Result<()> {
        write(tx, event, Some(self.id), Some(target), self.ip.as_deref(), details).await
    }
}

pub async fn write(
    tx: &impl Sql,
    event: &str,
    user_id: Option<Uuid>,
    target: Option<&str>,
    ip: Option<&str>,
    details: Option<Value>,
) -> Result<()> {
    let target = target.map(|t| t.chars().take(120).collect::<String>());
    tx.run(
        "INSERT INTO audit_logs (id, event, user_id, target_id, ip_address, details)
         VALUES (gen_random_uuid(), $1, $2, $3, $4, $5)",
        &[&event, &user_id, &target, &ip, &details.map(Json)],
    )
    .await?;
    Ok(())
}

record! {
    pub struct AuditLogOut {
        pub id: Uuid,
        pub event: String,
        pub user_id: Option<Uuid>,
        pub display_name: Option<String>,
        pub target_id: Option<String>,
        pub ip_address: Option<String>,
        #[schema(value_type = Option<Object>)]
        pub details: Option<Js<Map<String, Value>>>,
        pub created_at: DateTime<Utc>,
    }
}

pub async fn list(db: &Db, event: Option<&str>, limit: i64, offset: i64) -> Result<(Vec<AuditLogOut>, i64)> {
    let client = db.get().await?;
    let total =
        client.scalar("SELECT count(*) FROM audit_logs WHERE $1::text IS NULL OR event = $1", &[&event]).await?;
    let items = client
        .rows(
            "SELECT a.id, a.event, a.user_id, u.display_name, a.target_id, a.ip_address, a.details, a.created_at
             FROM audit_logs a LEFT JOIN users u ON u.id = a.user_id
             WHERE $1::text IS NULL OR a.event = $1
             ORDER BY a.created_at DESC, a.id LIMIT $2 OFFSET $3",
            &[&event, &limit, &offset],
        )
        .await?;
    Ok((items, total))
}
