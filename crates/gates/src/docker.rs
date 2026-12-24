//! The only program in production that can reach the Docker Engine, which means root on the host.
//! It passes on the requests that `cyberlab-labs` makes and refuses everything else.
use bytes::Bytes;
use http_body_util::{BodyExt, Full, Limited};
use hyper::body::Incoming;
use hyper::header::{CONTENT_TYPE, HOST, TRANSFER_ENCODING};
use hyper::service::service_fn;
use hyper::{Method, Request, Response, StatusCode, Version};
use hyper_util::rt::{TokioIo, TokioTimer};
use serde::Deserialize;
use serde_json::{Value, json};
use std::collections::HashMap;
use std::convert::Infallible;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;
use tokio::net::{UnixListener, UnixStream};
use tokio::time::timeout;

const API: &str = "/v1.44";
const LABEL: &str = "iic.cyberlab.managed";
const MAX_BODY: usize = 64 * 1024;
const MAX_HEAD: usize = 8 * 1024;
const MAX_ANSWER: usize = 4 * 1024 * 1024;
const GIB: i64 = 1024 * 1024 * 1024;

/// Why a request is refused. The text goes to the caller, which is our own API.
#[derive(Debug, PartialEq, Eq)]
pub struct Denied(&'static str);

fn hex(text: &str, length: usize) -> bool {
    text.len() == length && text.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}
fn is_network(name: &str) -> bool {
    name.strip_prefix("cyberlab-").is_some_and(|rest| hex(rest, 8))
}
fn is_lab(name: &str) -> bool {
    let parts = name.strip_prefix("lab-").and_then(|rest| rest.split_once('-'));
    parts.is_some_and(|(user, lab)| hex(user, 8) && hex(lab, 8))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "PascalCase")]
struct Network {
    name: String,
    driver: String,
    internal: bool,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "PascalCase")]
struct Host {
    network_mode: String,
    nano_cpus: Option<i64>,
    memory: Option<i64>,
    memory_swap: Option<i64>,
    pids_limit: Option<i64>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "PascalCase")]
struct Container {
    image: String,
    cmd: Vec<String>,
    tty: bool,
    attach_stdout: bool,
    labels: HashMap<String, String>,
    host_config: Host,
}

fn check_network(body: &[u8]) -> Result<(), Denied> {
    let network: Network = serde_json::from_slice(body).map_err(|_| Denied("invalid network request"))?;
    if is_network(&network.name) && network.driver == "bridge" && network.internal {
        Ok(())
    } else {
        Err(Denied("network requires an internal CyberLab bridge"))
    }
}

fn check_container(body: &[u8]) -> Result<(), Denied> {
    let new: Container = serde_json::from_slice(body).map_err(|_| Denied("unrecognized container options"))?;
    let image = new.image.len() <= 255
        && new.image.starts_with(|c: char| c.is_ascii_alphanumeric())
        && new.image.chars().all(|c| c.is_ascii_alphanumeric() || "._/@:-".contains(c));
    let command = (1..=16).contains(&new.cmd.len()) && new.cmd.iter().all(|part| part.len() <= 8192);
    let labels = new.labels.len() == 1 && new.labels.get(LABEL).is_some_and(|value| value == "true");
    let host = &new.host_config;
    if !(image && command && labels && new.tty && !new.attach_stdout && is_network(&host.network_mode)) {
        return Err(Denied("unsafe container options"));
    }
    let within = |value: Option<i64>, most: i64| value.is_none_or(|value| (1..=most).contains(&value));
    let limits = within(host.nano_cpus, 16_000_000_000)
        && within(host.memory, 32 * GIB)
        && within(host.memory_swap, 32 * GIB)
        && within(host.pids_limit, 2048);
    if !limits {
        return Err(Denied("invalid container resource limit"));
    }
    if host.memory_swap.is_some() && host.memory_swap != host.memory {
        return Err(Denied("memory swap must match memory cap"));
    }
    Ok(())
}

/// Checks a request against the allowed list. For an existing container the answer is its ID, and
/// the caller must confirm that the container is one of ours.
pub fn authorize<'a>(method: &Method, target: &'a str, body: &[u8]) -> Result<Option<&'a str>, Denied> {
    const NO: Denied = Denied("Docker operation is not permitted");
    if !target.starts_with('/') || target.contains('%') || target.contains("//") || target.contains('#') {
        return Err(Denied("invalid request path"));
    }
    let (path, query) = target.split_once('?').map_or((target, None), |(path, query)| (path, Some(query)));
    if method == Method::GET && target == "/_ping" && body.is_empty() {
        return Ok(None);
    }
    let path = path.strip_prefix(API).ok_or(NO)?;
    if let Some(network) = path.strip_prefix("/networks/") {
        return match (method, network) {
            (&Method::POST, "create") if query.is_none() => check_network(body).map(|()| None),
            (&Method::GET, name) if is_network(name) && query.is_none() && body.is_empty() => Ok(None),
            _ => Err(NO),
        };
    }
    let rest = path.strip_prefix("/containers/").ok_or(NO)?;
    if method == Method::POST && rest == "create" {
        let name = query.and_then(|query| query.strip_prefix("name="));
        if !name.is_some_and(is_lab) {
            return Err(Denied("invalid lab name"));
        }
        return check_container(body).map(|()| None);
    }
    let (id, action) = rest.split_once('/').map_or((rest, None), |(id, action)| (id, Some(action)));
    let tail = |query: &str| {
        query.strip_prefix("stdout=1&stderr=1&tail=").is_some_and(|lines| {
            (1..=4).contains(&lines.len())
                && lines.bytes().all(|b| b.is_ascii_digit())
                && lines.parse::<u32>().is_ok_and(|lines| lines <= 5000)
        })
    };
    let allowed = match (method, action, query) {
        (&Method::POST, Some("start"), None)
        | (&Method::GET, Some("json"), None)
        | (&Method::POST, Some("stop"), Some("t=2"))
        | (&Method::DELETE, None, Some("force=1&v=1")) => true,
        (&Method::GET, Some("logs"), Some(query)) => tail(query),
        _ => false,
    };
    if allowed && hex(id, 64) && body.is_empty() { Ok(Some(id)) } else { Err(NO) }
}

fn is_ours(details: &Value) -> bool {
    details["Config"]["Labels"][LABEL] == "true"
        && details["Name"].as_str().is_some_and(|name| is_lab(name.trim_start_matches('/')))
        && details["HostConfig"]["NetworkMode"].as_str().is_some_and(is_network)
}

type Failure = Box<dyn std::error::Error + Send + Sync>;

struct Engine {
    socket: PathBuf,
}

impl Engine {
    async fn send(&self, method: Method, target: &str, body: Bytes) -> Result<Response<Bytes>, Failure> {
        let stream = timeout(Duration::from_secs(5), UnixStream::connect(&self.socket)).await??;
        // The request is built again, so nothing else of the original reaches the engine.
        let request = Request::builder()
            .method(method)
            .uri(target)
            .header(HOST, "docker")
            .header(CONTENT_TYPE, "application/json")
            .body(Full::new(body))?;
        let exchange = async {
            let (mut sender, connection) = hyper::client::conn::http1::handshake(TokioIo::new(stream)).await?;
            let connection = tokio::spawn(connection);
            let (head, body) = sender.send_request(request).await?.into_parts();
            let body = Limited::new(body, MAX_ANSWER).collect().await?.to_bytes();
            connection.abort();
            Ok::<_, Failure>(Response::from_parts(head, body))
        };
        timeout(Duration::from_secs(30), exchange).await?
    }

    async fn answer(&self, request: Request<Incoming>) -> Result<Response<Bytes>, Failure> {
        let headers = request.headers();
        if request.version() != Version::HTTP_11 || headers.keys_len() != headers.len() {
            return Ok(refuse(StatusCode::FORBIDDEN, "unsupported request"));
        }
        if headers.contains_key(TRANSFER_ENCODING) {
            return Ok(refuse(StatusCode::FORBIDDEN, "chunked request bodies are not allowed"));
        }
        let (method, target) = (request.method().clone(), request.uri().to_string());
        let Ok(body) = timeout(Duration::from_secs(10), Limited::new(request.into_body(), MAX_BODY).collect()).await?
        else {
            return Ok(refuse(StatusCode::FORBIDDEN, "invalid request body length"));
        };
        let body = body.to_bytes();
        let container = match authorize(&method, &target, &body) {
            Ok(container) => container,
            Err(Denied(reason)) => return Ok(refuse(StatusCode::FORBIDDEN, reason)),
        };
        if let Some(id) = container {
            let details = self.send(Method::GET, &format!("{API}/containers/{id}/json"), Bytes::new()).await?;
            // Nothing exists that could be harmed, and the caller needs to know that it is gone.
            if details.status() == StatusCode::NOT_FOUND {
                return Ok(refuse(StatusCode::NOT_FOUND, "No such container"));
            }
            let known = details.status() == StatusCode::OK
                && serde_json::from_slice(details.body()).is_ok_and(|details: Value| is_ours(&details));
            if !known {
                return Ok(refuse(StatusCode::FORBIDDEN, "container is not a managed CyberLab environment"));
            }
        }
        let answer = self.send(method, &target, body).await?;
        let mut plain = Response::builder().status(answer.status());
        if let Some(kind) = answer.headers().get(CONTENT_TYPE) {
            plain = plain.header(CONTENT_TYPE, kind);
        }
        Ok(plain.body(answer.into_body())?)
    }
}

fn refuse(status: StatusCode, message: &str) -> Response<Bytes> {
    let mut response = Response::new(Bytes::from(json!({"message": message}).to_string()));
    *response.status_mut() = status;
    response
}

pub async fn serve(listener: UnixListener, engine: PathBuf) -> std::io::Result<()> {
    let engine = Arc::new(Engine { socket: engine });
    loop {
        let (stream, _) = listener.accept().await?;
        let engine = engine.clone();
        tokio::spawn(async move {
            let service = service_fn(move |request: Request<Incoming>| {
                let engine = engine.clone();
                async move {
                    let what = format!("{} {}", request.method(), request.uri().path());
                    let response = engine.answer(request).await.unwrap_or_else(|error| {
                        eprintln!("docker gate: {what}: {error}");
                        refuse(StatusCode::BAD_GATEWAY, "Docker gate request failed")
                    });
                    if response.status() == StatusCode::FORBIDDEN {
                        eprintln!("docker gate: refused {what}: {}", String::from_utf8_lossy(response.body()));
                    }
                    Ok::<_, Infallible>(response.map(Full::new))
                }
            });
            let served = hyper::server::conn::http1::Builder::new()
                .max_buf_size(MAX_HEAD)
                .timer(TokioTimer::new())
                .header_read_timeout(Duration::from_secs(10))
                .keep_alive(false)
                .serve_connection(TokioIo::new(stream), service)
                .await;
            if let Err(error) = served {
                eprintln!("docker gate: connection failed: {error}");
            }
        });
    }
}

/// Asks the engine through the gate whether it is alive.
pub async fn healthy(control: PathBuf) -> bool {
    let gate = Engine { socket: control };
    gate.send(Method::GET, "/_ping", Bytes::new()).await.is_ok_and(|answer| answer.status() == StatusCode::OK)
}

#[cfg(test)]
mod tests {
    use super::*;

    const NETWORK: &str = "cyberlab-1234abcd";
    const CREATE: &str = "/v1.44/containers/create?name=lab-1234abcd-5678abcd";

    fn id() -> String {
        "a".repeat(64)
    }
    fn container() -> Value {
        json!({
            "Image": "alpine:3.20", "Cmd": ["sh", "-c", "sleep infinity"], "Tty": true, "AttachStdout": false,
            "Labels": {LABEL: "true"},
            "HostConfig": {"NetworkMode": NETWORK, "NanoCpus": 1_000_000_000, "Memory": GIB, "MemorySwap": GIB,
                           "PidsLimit": 256},
        })
    }
    fn allowed(method: &str, target: &str, body: &str) -> bool {
        authorize(&Method::from_bytes(method.as_bytes()).unwrap(), target, body.as_bytes()).is_ok()
    }

    #[test]
    fn the_requests_of_the_platform_pass() {
        let id = id();
        let network = json!({"Name": NETWORK, "Driver": "bridge", "Internal": true}).to_string();
        assert!(allowed("GET", "/_ping", ""));
        assert!(allowed("GET", &format!("/v1.44/networks/{NETWORK}"), ""));
        assert!(allowed("POST", "/v1.44/networks/create", &network));
        assert!(allowed("POST", CREATE, &container().to_string()));
        for (method, rest) in [
            ("POST", "/start"),
            ("POST", "/stop?t=2"),
            ("GET", "/json"),
            ("GET", "/logs?stdout=1&stderr=1&tail=100"),
            ("DELETE", "?force=1&v=1"),
        ] {
            let target = format!("/v1.44/containers/{id}{rest}");
            assert_eq!(authorize(&method.parse().unwrap(), &target, b""), Ok(Some(id.as_str())), "{target}");
        }
    }

    #[test]
    fn other_engine_requests_are_refused() {
        let id = id();
        for (method, target) in [
            ("GET", "/containers/json".to_owned()),
            ("GET", "/v1.44/containers/json".into()),
            ("GET", "/v1.44/info".into()),
            ("GET", "/_ping?x=1".into()),
            ("POST", "/v1.44/containers/create?name=database".into()),
            ("POST", "/v1.44/containers/create?name=lab-../other".into()),
            ("POST", format!("{CREATE}&platform=x")),
            ("POST", format!("/v1.44/containers/{id}/exec")),
            ("POST", format!("/v1.44/containers/{id}/stop?t=2&signal=KILL")),
            ("POST", format!("/v1.44/containers/{id}/%73tart")),
            ("DELETE", format!("/v1.44/containers/{id}?force=0&v=1")),
            ("DELETE", format!("/v1.44/containers/{id}")),
            ("GET", format!("/v1.44/containers/{id}/logs?stdout=1&stderr=1&tail=all")),
            ("GET", format!("/v1.44/containers/{id}/logs?stdout=1&stderr=1&tail=5001")),
            ("GET", format!("/v1.44/containers/{}/json", "A".repeat(64))),
            ("DELETE", format!("/v1.44/networks/{NETWORK}")),
        ] {
            assert!(!allowed(method, &target, ""), "{method} {target}");
        }
        assert!(!allowed("GET", "/_ping", "body"));
        for network in [
            json!({"Name": NETWORK, "Driver": "bridge", "Internal": false}),
            json!({"Name": "bridge", "Driver": "bridge", "Internal": true}),
            json!({"Name": NETWORK, "Driver": "host", "Internal": true}),
            json!({"Name": NETWORK, "Driver": "bridge", "Internal": true, "Options": {}}),
        ] {
            assert!(!allowed("POST", "/v1.44/networks/create", &network.to_string()), "{network}");
        }
    }

    #[test]
    fn dangerous_container_options_are_refused() {
        for (place, key, value) in [
            ("HostConfig", "Privileged", json!(true)),
            ("HostConfig", "Binds", json!(["/:/host"])),
            ("HostConfig", "CapAdd", json!(["SYS_ADMIN"])),
            ("HostConfig", "NetworkMode", json!("host")),
            ("HostConfig", "PidsLimit", json!(-1)),
            ("HostConfig", "NanoCpus", json!(0)),
            ("HostConfig", "MemorySwap", json!(-1)),
            ("HostConfig", "MemorySwap", json!(2 * GIB)),
            ("Labels", "other", json!("x")),
            ("Labels", LABEL, json!("false")),
            ("", "Image", json!("-v")),
            ("", "Cmd", json!([])),
            ("", "Tty", json!(false)),
            ("", "User", json!("root")),
            ("", "Entrypoint", json!(["sh"])),
        ] {
            let mut body = container();
            let target = if place.is_empty() { &mut body } else { &mut body[place] };
            target[key] = value.clone();
            assert!(!allowed("POST", CREATE, &body.to_string()), "{place}.{key} = {value}");
        }
        assert!(!allowed("POST", CREATE, "{"));
    }

    #[test]
    fn only_our_containers_are_ours() {
        let ours = json!({"Name": "/lab-1234abcd-5678abcd", "Config": {"Labels": {LABEL: "true"}},
                          "HostConfig": {"NetworkMode": NETWORK}});
        assert!(is_ours(&ours));
        for (pointer, value) in [("/Name", "/postgres"), ("/HostConfig/NetworkMode", "bridge")] {
            let mut other = ours.clone();
            *other.pointer_mut(pointer).unwrap() = json!(value);
            assert!(!is_ours(&other), "{pointer}");
        }
        assert!(!is_ours(&json!({"Name": "/lab-1234abcd-5678abcd"})));
    }
}
