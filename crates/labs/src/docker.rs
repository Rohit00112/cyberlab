//! Containers through the Docker Engine API on a Unix socket. Production talks to `cyberlab-docker-gate`,
//! which accepts exactly the requests made here.
use crate::provider::{Created, NewMachine, Provider, ProviderError, Result, fail, object};
use async_trait::async_trait;
use bytes::Bytes;
use cyberlab_common::settings::LabSettings;
use cyberlab_domain::flags;
use http_body_util::{BodyExt, Full, Limited};
use hyper::{Method, Request};
use hyper_util::rt::TokioIo;
use serde_json::{Map, Value, json};
use std::path::PathBuf;
use std::time::Duration;
use tokio::net::UnixStream;
use tokio::time::timeout;

const MAX_ANSWER: usize = 4 * 1024 * 1024;

pub struct Docker {
    socket: PathBuf,
    limits: Map<String, Value>,
}

struct Answer {
    status: u16,
    body: Bytes,
}

impl Answer {
    fn json(&self) -> Value {
        serde_json::from_slice(&self.body).unwrap_or(Value::Null)
    }
}

impl Docker {
    pub fn new(settings: &LabSettings, production: bool) -> Self {
        let mut limits = Map::new();
        if settings.cpu_limit > 0.0 {
            limits.insert("NanoCpus".into(), json!((settings.cpu_limit * 1e9) as i64));
        }
        if settings.memory_limit_mb > 0 {
            let bytes = settings.memory_limit_mb * 1024 * 1024;
            limits.insert("Memory".into(), json!(bytes));
            limits.insert("MemorySwap".into(), json!(bytes));
        }
        if settings.pids_limit > 0 {
            limits.insert("PidsLimit".into(), json!(settings.pids_limit));
        }
        Self { socket: socket(&settings.docker_socket, production), limits }
    }

    async fn request(&self, method: Method, path: &str, body: Option<&Value>) -> Result<Answer> {
        let unavailable =
            |reason: &dyn std::fmt::Display| ProviderError::new(format!("Docker socket unavailable: {reason}"));
        let stream = timeout(Duration::from_secs(5), UnixStream::connect(&self.socket))
            .await
            .map_err(|e| unavailable(&e))?
            .map_err(|e| unavailable(&e))?;
        let request = Request::builder()
            .method(method)
            .uri(path)
            .header("host", "docker")
            .header("content-type", "application/json")
            .body(Full::new(Bytes::from(body.map(Value::to_string).unwrap_or_default())))
            .map_err(|e| ProviderError::new(format!("Invalid Docker request: {e}")))?;
        let exchange = async {
            let (mut sender, connection) = hyper::client::conn::http1::handshake(TokioIo::new(stream)).await?;
            let connection = tokio::spawn(connection);
            let response = sender.send_request(request).await?;
            let status = response.status().as_u16();
            let body = Limited::new(response.into_body(), MAX_ANSWER).collect().await?.to_bytes();
            connection.abort();
            Ok::<_, Box<dyn std::error::Error + Send + Sync>>(Answer { status, body })
        };
        // Stopping a container takes a few seconds; every other call is fast.
        match timeout(Duration::from_secs(30), exchange).await {
            Err(_) => fail("Docker did not answer in time"),
            Ok(result) => result.map_err(|e| ProviderError::new(format!("Docker request failed: {e}"))),
        }
    }

    async fn inspect(&self, id: &str) -> Result<Answer> {
        self.request(Method::GET, &format!("/v1.44/containers/{id}/json"), None).await
    }

    async fn start(&self, id: &str, new: &NewMachine<'_>) -> Result<String> {
        let started = self.request(Method::POST, &format!("/v1.44/containers/{id}/start"), None).await?;
        if !matches!(started.status, 204 | 304) {
            return fail(format!("container start failed: status {}", started.status));
        }
        let details = self.inspect(id).await?.json();
        match details["NetworkSettings"]["Networks"][new.network]["IPAddress"].as_str() {
            Some(ip) if !ip.is_empty() => Ok(ip.to_owned()),
            _ => fail(format!("container {} has no address on {}", new.name, new.network)),
        }
    }
}

/// Production uses only the configured gate. Docker Desktop keeps its socket in the home directory.
fn socket(configured: &str, production: bool) -> PathBuf {
    let configured = PathBuf::from(configured);
    if production || configured.exists() {
        return configured;
    }
    std::env::var_os("HOME")
        .map(|home| PathBuf::from(home).join(".docker/run/docker.sock"))
        .filter(|desktop| desktop.exists())
        .unwrap_or(configured)
}

#[async_trait]
impl Provider for Docker {
    async fn ping(&self) -> bool {
        self.request(Method::GET, "/_ping", None).await.is_ok_and(|answer| answer.status == 200)
    }

    async fn ensure_network(&self, name: &str) -> Result<()> {
        let found = self.request(Method::GET, &format!("/v1.44/networks/{name}"), None).await?;
        match found.status {
            200 if found.json()["Internal"] == true => return Ok(()),
            200 => {
                return fail(format!(
                    "Docker network '{name}' is not internal; refusing to attach an untrusted challenge environment"
                ));
            }
            404 => {}
            status => return fail(format!("Docker network lookup failed: status {status}")),
        }
        let network = json!({"Name": name, "Driver": "bridge", "Internal": true});
        match self.request(Method::POST, "/v1.44/networks/create", Some(&network)).await?.status {
            201 => Ok(()),
            // Another request created it in between. It is checked like any existing network.
            409 => match self.request(Method::GET, &format!("/v1.44/networks/{name}"), None).await? {
                answer if answer.status == 200 && answer.json()["Internal"] == true => Ok(()),
                _ => fail(format!("Docker network '{name}' could not be verified")),
            },
            status => fail(format!("failed to create network {name}: status {status}")),
        }
    }

    async fn create(&self, new: &NewMachine<'_>) -> Result<Created> {
        let mut host = self.limits.clone();
        host.insert("NetworkMode".into(), json!(new.network));
        let container = json!({
            "Image": new.image,
            "Cmd": flags::container_command(new.flag_path, new.flag),
            "Tty": true,
            "AttachStdout": false,
            "Labels": {"iic.cyberlab.managed": "true"},
            "HostConfig": host,
        });
        let path = format!("/v1.44/containers/create?name={}", new.name);
        let created = self.request(Method::POST, &path, Some(&container)).await?;
        if created.status != 201 {
            return fail(format!("container create: Docker Engine returned status {}", created.status));
        }
        let created = created.json();
        let id = created["Id"].as_str().filter(|id| !id.is_empty());
        let id = id.ok_or_else(|| ProviderError::new("Docker container creation did not return an ID"))?;
        match self.start(id, new).await {
            Ok(ip) => Ok(Created { provider_ref: id.to_owned(), ip }),
            Err(error) => match self.remove(id).await {
                Ok(()) => Err(error),
                Err(cleanup) => fail(format!("{error}; the container could not be removed: {cleanup}"))
                    .map_err(|e: ProviderError| e.left_behind(id)),
            },
        }
    }

    async fn stop(&self, id: &str) -> Result<()> {
        match self.request(Method::POST, &format!("/v1.44/containers/{id}/stop?t=2"), None).await?.status {
            // 304: already stopped. 404: the container no longer exists.
            204 | 304 | 404 => Ok(()),
            status => fail(format!("container stop failed: status {status}")),
        }
    }

    async fn remove(&self, id: &str) -> Result<()> {
        match self.request(Method::DELETE, &format!("/v1.44/containers/{id}?force=1&v=1"), None).await?.status {
            204 | 404 => Ok(()),
            status => fail(format!("container remove failed: status {status}")),
        }
    }

    async fn status(&self, id: &str) -> Map<String, Value> {
        object(match self.inspect(id).await {
            Err(error) => json!({"error": error.message}),
            Ok(answer) if answer.status != 200 => json!({"error": format!("inspect failed: status {}", answer.status)}),
            Ok(answer) => {
                let state = &answer.json()["State"];
                json!({
                    "status": state["Status"].as_str().unwrap_or("unknown"),
                    "running": state["Running"] == true,
                    "started_at": state["StartedAt"], "finished_at": state["FinishedAt"],
                    "exit_code": state["ExitCode"], "pid": state["Pid"],
                })
            }
        })
    }

    async fn logs(&self, id: &str, tail: u32) -> String {
        let path = format!("/v1.44/containers/{id}/logs?stdout=1&stderr=1&tail={}", tail.min(5000));
        match self.request(Method::GET, &path, None).await {
            Ok(answer) if answer.status == 200 => String::from_utf8_lossy(&answer.body).into_owned(),
            Ok(answer) => format!("[logs unavailable: status {}]", answer.status),
            Err(error) => format!("[logs unavailable: {error}]"),
        }
    }
}
