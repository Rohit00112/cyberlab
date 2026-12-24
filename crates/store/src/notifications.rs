//! Notifications and announcements.
use crate::audit::Actor;
use crate::db::{Db, Sql, record};
use chrono::{DateTime, Utc};
use cyberlab_domain::content::AnnouncementCreate;
use cyberlab_domain::{Error, Result};
use serde::Serialize;
use utoipa::ToSchema;
use uuid::Uuid;

record! {
    pub struct NotificationOut {
        pub id: Uuid,
        /// Absent for a broadcast.
        pub user_id: Option<Uuid>,
        pub title: String,
        pub body: String,
        pub link: Option<String>,
        pub is_read: bool,
        pub source: String,
        pub created_at: DateTime<Utc>,
    }
    pub struct AnnouncementOut {
        pub id: Uuid,
        pub title: String,
        pub body: String,
        pub author_id: Option<Uuid>,
        pub target: String,
        pub created_at: DateTime<Utc>,
    }
}

#[derive(Debug, Serialize, ToSchema)]
pub struct NotificationListOut {
    pub items: Vec<NotificationOut>,
    pub unread_count: i64,
}

/// `$1` is the reader. A broadcast has its read state in `notification_reads`.
const SELECT: &str = "
    SELECT n.id, n.user_id, n.title, n.body, n.link, n.source, n.created_at,
           CASE WHEN n.user_id IS NULL THEN r.user_id IS NOT NULL ELSE n.is_read END AS is_read
    FROM notifications n LEFT JOIN notification_reads r ON r.notification_id = n.id AND r.user_id = $1
    WHERE (n.user_id = $1 OR n.user_id IS NULL)";

pub(crate) async fn notify(
    tx: &impl Sql,
    user_id: Option<Uuid>,
    title: &str,
    body: &str,
    link: Option<&str>,
    source: &str,
) -> Result<()> {
    let title: String = title.chars().take(200).collect();
    tx.run(
        "INSERT INTO notifications (id, user_id, title, body, link, source)
         VALUES (gen_random_uuid(), $1, $2, $3, $4, $5)",
        &[&user_id, &title, &body, &link, &source],
    )
    .await?;
    Ok(())
}

pub async fn list(db: &Db, user_id: Uuid, limit: i64) -> Result<NotificationListOut> {
    let client = db.get().await?;
    let unread_count =
        client.scalar(&format!("SELECT count(*) FROM ({SELECT}) mine WHERE NOT is_read"), &[&user_id]).await?;
    let items =
        client.rows(&format!("{SELECT} ORDER BY n.created_at DESC, n.id LIMIT $2"), &[&user_id, &limit]).await?;
    Ok(NotificationListOut { items, unread_count })
}

pub async fn mark_read(db: &Db, user_id: Uuid, id: Uuid) -> Result<NotificationOut> {
    let mut client = db.get().await?;
    let tx = client.transaction().await?;
    tx.run("UPDATE notifications SET is_read = true WHERE id = $1 AND user_id = $2", &[&id, &user_id]).await?;
    tx.run(
        "INSERT INTO notification_reads (notification_id, user_id)
         SELECT id, $2 FROM notifications WHERE id = $1 AND user_id IS NULL ON CONFLICT DO NOTHING",
        &[&id, &user_id],
    )
    .await?;
    let read = tx
        .opt(&format!("{SELECT} AND n.id = $2"), &[&user_id, &id])
        .await?
        .ok_or_else(|| Error::not_found("Notification not found"))?;
    tx.commit().await?;
    Ok(read)
}

/// Rows created at or after `since`, for live delivery. Rows can become visible slightly out of
/// order, so the caller asks for an overlapping window and drops what it has already sent.
pub async fn since(db: &Db, since: DateTime<Utc>) -> Result<Vec<NotificationOut>> {
    Ok(db
        .get()
        .await?
        .rows(
            "SELECT id, user_id, title, body, link, false AS is_read, source, created_at
             FROM notifications WHERE created_at >= $1 ORDER BY created_at, id LIMIT 1000",
            &[&since],
        )
        .await?)
}

/// The database clock, which stamps `created_at`.
pub async fn now(db: &Db) -> Result<DateTime<Utc>> {
    Ok(db.get().await?.scalar("SELECT clock_timestamp()", &[]).await?)
}

pub async fn announce(db: &Db, actor: &Actor, data: AnnouncementCreate) -> Result<AnnouncementOut> {
    let mut client = db.get().await?;
    let tx = client.transaction().await?;
    let created = tx
        .one(
            "INSERT INTO announcements (id, title, body, author_id, target)
             VALUES (gen_random_uuid(), $1, $2, $3, $4) RETURNING *",
            &[&data.title, &data.body, &actor.id, &data.target],
        )
        .await?;
    notify(&tx, None, &data.title, &data.body, Some("/announcements"), "announcement").await?;
    tx.commit().await?;
    Ok(created)
}

pub async fn announcements(db: &Db, limit: i64) -> Result<Vec<AnnouncementOut>> {
    Ok(db
        .get()
        .await?
        .rows(
            "SELECT id, title, body, author_id, target, created_at FROM announcements
             ORDER BY created_at DESC, id LIMIT $1",
            &[&limit],
        )
        .await?)
}
