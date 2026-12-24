//! Live notifications. Each process asks the database once a second and hands new rows to its open
//! streams, so a notification reaches a person whichever process created it.
use crate::state::App;
use chrono::{TimeDelta, Utc};
use cyberlab_store::notifications::{self, NotificationOut};
use std::collections::HashMap;
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::broadcast;
use uuid::Uuid;

/// A row becomes visible when its transaction ends, which can be later than its timestamp.
const OVERLAP: TimeDelta = TimeDelta::seconds(10);

pub struct Live(broadcast::Sender<Arc<NotificationOut>>);

impl Default for Live {
    fn default() -> Self {
        Self(broadcast::channel(1024).0)
    }
}

impl Live {
    pub fn subscribe(&self) -> broadcast::Receiver<Arc<NotificationOut>> {
        self.0.subscribe()
    }
}

pub async fn run(app: App) {
    let mut stopping = app.stopping.clone();
    let mut sent: HashMap<Uuid, chrono::DateTime<Utc>> = HashMap::new();
    let mut start = None;
    let mut healthy = true;
    loop {
        tokio::select! {
            _ = stopping.wait_for(|stop| *stop) => return,
            () = tokio::time::sleep(Duration::from_secs(1)) => {}
        }
        let next = async {
            let now = notifications::now(&app.db).await?;
            // Rows from before the start of this process are not news.
            let since = start.get_or_insert(now).to_owned().max(now - OVERLAP);
            Ok::<_, cyberlab_domain::Error>((since, notifications::since(&app.db, since).await?))
        };
        match next.await {
            Ok((since, rows)) => {
                healthy = true;
                for row in rows {
                    if sent.insert(row.id, row.created_at).is_none() {
                        // An error only means that nobody is listening.
                        let _ = app.live.0.send(Arc::new(row));
                    }
                }
                sent.retain(|_, created| *created >= since);
            }
            Err(error) if healthy => {
                healthy = false;
                tracing::warn!(?error, "live notifications are paused");
            }
            Err(_) => {}
        }
    }
}
