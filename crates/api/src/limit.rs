//! Limits how often one person may do something. Counted in Redis, so all processes share the count,
//! with an in-memory fallback when Redis is unavailable.
use cyberlab_domain::{Error, Result};
use redis::aio::ConnectionManager;
use std::collections::HashMap;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use tokio::sync::Mutex;
use tokio::time::timeout;
use uuid::Uuid;

const WAIT: Duration = Duration::from_millis(500);
const PAUSE: Duration = Duration::from_secs(5);
const MAX_FALLBACK_ENTRIES: usize = 1024;

enum Link {
    Closed,
    Open(ConnectionManager),
    /// Redis did not answer. It is not asked again before this time.
    Resting(Instant),
}

pub struct Limiter {
    url: String,
    link: Mutex<Link>,
    fallback: Mutex<HashMap<(Uuid, String, u64), i64>>,
}

impl Limiter {
    pub fn new(url: &str) -> Self {
        Self { url: url.to_owned(), link: Mutex::new(Link::Closed), fallback: Mutex::new(HashMap::new()) }
    }

    /// Uses Redis when reachable, and falls back to a per-process counter while Redis is down.
    pub async fn check(&self, user: Uuid, scope: &str, limit: i64, seconds: u64) -> Result<()> {
        let count = match self.count(user, scope, seconds).await {
            Some(count) => count,
            None => self.fallback_count(user, scope, seconds).await,
        };
        if count > limit { Err(Error::too_many("Too many requests — please slow down.")) } else { Ok(()) }
    }

    async fn fallback_count(&self, user: Uuid, scope: &str, seconds: u64) -> i64 {
        let window = SystemTime::now().duration_since(UNIX_EPOCH).ok().map_or(0, |d| d.as_secs() / seconds.max(1));
        let mut counts = self.fallback.lock().await;
        if counts.len() >= MAX_FALLBACK_ENTRIES {
            counts.retain(|(_, _, w), _| *w >= window);
        }
        let entry = counts.entry((user, scope.to_owned(), window)).or_insert(0);
        *entry += 1;
        *entry
    }

    async fn count(&self, user: Uuid, scope: &str, seconds: u64) -> Option<i64> {
        let mut connection = self.connection().await?;
        let window = SystemTime::now().duration_since(UNIX_EPOCH).ok()?.as_secs() / seconds;
        let key = format!("cyberlab:rl:user:{user}:{scope}:{window}");
        let mut pipe = redis::pipe();
        pipe.atomic().incr(&key, 1).expire(&key, i64::try_from(seconds * 2).ok()?).ignore();
        let problem = match timeout(WAIT, pipe.query_async::<(i64,)>(&mut connection)).await {
            Ok(Ok((count,))) => return Some(count),
            Ok(Err(error)) => error.to_string(),
            Err(late) => late.to_string(),
        };
        self.rest(&problem).await;
        None
    }

    async fn connection(&self) -> Option<ConnectionManager> {
        let mut link = self.link.lock().await;
        match &*link {
            Link::Open(connection) => return Some(connection.clone()),
            Link::Resting(until) if Instant::now() < *until => return None,
            _ => {}
        }
        let open = async { ConnectionManager::new(redis::Client::open(self.url.as_str())?).await };
        let problem = match timeout(WAIT, open).await {
            Ok(Ok(connection)) => {
                *link = Link::Open(connection.clone());
                return Some(connection);
            }
            Ok(Err(error)) => error.to_string(),
            Err(late) => late.to_string(),
        };
        drop(link);
        self.rest(&problem).await;
        None
    }

    async fn rest(&self, problem: &str) {
        tracing::warn!(problem, "Redis is not available, using in-memory rate-limit fallback");
        *self.link.lock().await = Link::Resting(Instant::now() + PAUSE);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use cyberlab_domain::Kind;

    #[tokio::test]
    async fn fallback_limits_requests_when_redis_is_unavailable() {
        let limiter = Limiter::new("redis://127.0.0.1:1/0");
        let user = Uuid::new_v4();
        for _ in 0..10 {
            assert!(limiter.check(user, "submissions.submit", 10, 60).await.is_ok());
        }
        let err = limiter.check(user, "submissions.submit", 10, 60).await.err();
        assert_eq!(err.map(|e| e.kind), Some(Kind::TooMany));
    }
}
