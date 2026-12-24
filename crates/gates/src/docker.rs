//! The only program in production that can reach the Docker Engine, which means root on the host.
//! It passes on the requests that `cyberlab-labs` makes and refuses everything else.
use bytes::Bytes;
use http_body_util::{BodyExt, Full, Limited};
use hyper::body::Incoming;
use hyper::header::{CONNECTION, CONTENT_TYPE, HOST, TRANSFER_ENCODING, UPGRADE};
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
use tokio::io::{AsyncReadExt, AsyncWriteExt};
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

const ALLOWED_CAP_ADD: [&str; 6] = ["CHOWN", "DAC_OVERRIDE", "FOWNER", "NET_BIND_SERVICE", "SETGID", "SETUID"];

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "PascalCase")]
struct Host {
    network_mode: String,
    nano_cpus: Option<i64>,
    memory: Option<i64>,
    memory_swap: Option<i64>,
    pids_limit: Option<i64>,
    cap_drop: Vec<String>,
    cap_add: Option<Vec<String>>,
    security_opt: Option<Vec<String>>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "PascalCase")]
struct Container {
    image: String,
    tty: bool,
    open_stdin: bool,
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
    let labels = new.labels.len() == 1 && new.labels.get(LABEL).is_some_and(|value| value == "true");
    let host = &new.host_config;
    let caps_ok = host.cap_drop.len() == 1
        && host.cap_drop[0] == "ALL"
        && host.cap_add.as_deref().is_none_or(|caps| caps.iter().all(|cap| ALLOWED_CAP_ADD.contains(&cap.as_str())));
    let security_ok = host.security_opt.as_deref().is_some_and(|opts| opts == ["no-new-privileges:true"]);
    if !(image
        && labels
        && new.tty
        && new.open_stdin
        && !new.attach_stdout
        && is_network(&host.network_mode)
        && caps_ok
        && security_ok)
    {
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

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "PascalCase")]
struct ExecCreate {
    attach_stdin: bool,
    attach_stdout: bool,
    attach_stderr: bool,
    tty: bool,
    privileged: bool,
    cmd: Vec<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "PascalCase")]
struct ExecStart {
    detach: bool,
    tty: bool,
}

#[derive(Debug, PartialEq, Eq)]
pub enum Target<'a> {
    None,
    Container(&'a str),
    Exec(&'a str),
    ExecStart(&'a str),
}

fn check_exec_create(body: &[u8]) -> Result<(), Denied> {
    let exec: ExecCreate = serde_json::from_slice(body).map_err(|_| Denied("unrecognized exec options"))?;
    if exec.attach_stdin
        && exec.attach_stdout
        && exec.attach_stderr
        && exec.tty
        && !exec.privileged
        && exec.cmd == ["/bin/sh"]
    {
        Ok(())
    } else {
        Err(Denied("unsafe exec options"))
    }
}

fn check_exec_start(body: &[u8]) -> Result<(), Denied> {
    let start: ExecStart = serde_json::from_slice(body).map_err(|_| Denied("unrecognized exec start options"))?;
    if !start.detach && start.tty { Ok(()) } else { Err(Denied("unsafe exec start options")) }
}

fn parse_resize_query(query: &str) -> bool {
    let Some((h, w)) = query.split_once('&') else { return false };
    let valid_dim = |part: &str, prefix: &str| {
        part.strip_prefix(prefix).is_some_and(|digits| {
            (1..=3).contains(&digits.len())
                && digits.bytes().all(|b| b.is_ascii_digit())
                && digits.parse::<u16>().is_ok_and(|n| (1..=500).contains(&n))
        })
    };
    valid_dim(h, "h=") && valid_dim(w, "w=")
}

/// Checks a request against the allowed list.
pub fn authorize<'a>(method: &Method, target: &'a str, body: &[u8]) -> Result<Target<'a>, Denied> {
    const NO: Denied = Denied("Docker operation is not permitted");
    if !target.starts_with('/') || target.contains('%') || target.contains("//") || target.contains('#') {
        return Err(Denied("invalid request path"));
    }
    let (path, query) = target.split_once('?').map_or((target, None), |(path, query)| (path, Some(query)));
    if method == Method::GET && target == "/_ping" && body.is_empty() {
        return Ok(Target::None);
    }
    let path = path.strip_prefix(API).ok_or(NO)?;
    if let Some(network) = path.strip_prefix("/networks/") {
        return match (method, network) {
            (&Method::POST, "create") if query.is_none() => check_network(body).map(|()| Target::None),
            (&Method::GET, name) | (&Method::DELETE, name)
                if is_network(name) && query.is_none() && body.is_empty() =>
            {
                Ok(Target::None)
            }
            _ => Err(NO),
        };
    }
    if let Some(exec_rest) = path.strip_prefix("/exec/") {
        let Some((exec_id, action)) = exec_rest.split_once('/') else { return Err(NO) };
        if !hex(exec_id, 64) {
            return Err(NO);
        }
        return match (method, action, query) {
            (&Method::POST, "resize", Some(q)) if body.is_empty() && parse_resize_query(q) => Ok(Target::Exec(exec_id)),
            (&Method::POST, "start", None) => check_exec_start(body).map(|()| Target::ExecStart(exec_id)),
            _ => Err(NO),
        };
    }
    let rest = path.strip_prefix("/containers/").ok_or(NO)?;
    if method == Method::POST && rest == "create" {
        let name = query.and_then(|query| query.strip_prefix("name="));
        if !name.is_some_and(is_lab) {
            return Err(Denied("invalid lab name"));
        }
        return check_container(body).map(|()| Target::None);
    }
    let (id, action) = rest.split_once('/').map_or((rest, None), |(id, action)| (id, Some(action)));
    if method == Method::POST && action == Some("exec") && query.is_none() {
        if !hex(id, 64) {
            return Err(NO);
        }
        return check_exec_create(body).map(|()| Target::Container(id));
    }
    if method == Method::PUT && action == Some("archive") && query == Some("path=/") {
        if !hex(id, 64) {
            return Err(NO);
        }
        cyberlab_domain::flags::verify_flag_tar(body).map_err(|_| Denied("invalid flag archive"))?;
        return Ok(Target::Container(id));
    }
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
    if allowed && hex(id, 64) && body.is_empty() { Ok(Target::Container(id)) } else { Err(NO) }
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
    async fn send(
        &self,
        method: Method,
        target: &str,
        body: Bytes,
        content_type: &str,
    ) -> Result<Response<Bytes>, Failure> {
        let stream = timeout(Duration::from_secs(5), UnixStream::connect(&self.socket)).await??;
        // The request is built again, so nothing else of the original reaches the engine.
        let request = Request::builder()
            .method(method)
            .uri(target)
            .header(HOST, "docker")
            .header(CONTENT_TYPE, content_type)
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

    async fn verify_container(&self, id: &str) -> Result<Option<Response<Bytes>>, Failure> {
        let details =
            self.send(Method::GET, &format!("{API}/containers/{id}/json"), Bytes::new(), "application/json").await?;
        // Nothing exists that could be harmed, and the caller needs to know that it is gone.
        if details.status() == StatusCode::NOT_FOUND {
            return Ok(Some(refuse(StatusCode::NOT_FOUND, "No such container")));
        }
        let known = details.status() == StatusCode::OK
            && serde_json::from_slice(details.body()).is_ok_and(|details: Value| is_ours(&details));
        if !known {
            return Ok(Some(refuse(StatusCode::FORBIDDEN, "container is not a managed CyberLab environment")));
        }
        Ok(None)
    }

    async fn verify_exec(&self, exec_id: &str) -> Result<Option<Response<Bytes>>, Failure> {
        let details =
            self.send(Method::GET, &format!("{API}/exec/{exec_id}/json"), Bytes::new(), "application/json").await?;
        if details.status() == StatusCode::NOT_FOUND {
            return Ok(Some(refuse(StatusCode::NOT_FOUND, "No such exec instance")));
        }
        let Ok(parsed): Result<Value, _> = serde_json::from_slice(details.body()) else {
            return Ok(Some(refuse(StatusCode::FORBIDDEN, "invalid exec details")));
        };
        let safe = details.status() == StatusCode::OK
            && parsed["ProcessConfig"]["privileged"] == false
            && parsed["OpenStdin"] == true
            && parsed["ProcessConfig"]["entrypoint"] == "/bin/sh";
        let Some(cid) = parsed["ContainerID"].as_str().filter(|cid| hex(cid, 64) && safe) else {
            return Ok(Some(refuse(StatusCode::FORBIDDEN, "exec instance is not an interactive CyberLab shell")));
        };
        self.verify_container(cid).await
    }

    async fn answer(&self, mut request: Request<Incoming>) -> Result<Response<Bytes>, Failure> {
        let headers = request.headers();
        if request.version() != Version::HTTP_11 || headers.keys_len() != headers.len() {
            return Ok(refuse(StatusCode::FORBIDDEN, "unsupported request"));
        }
        if headers.contains_key(TRANSFER_ENCODING) {
            return Ok(refuse(StatusCode::FORBIDDEN, "chunked request bodies are not allowed"));
        }
        let wants_tcp_upgrade =
            headers.get(UPGRADE).and_then(|v| v.to_str().ok()).is_some_and(|v| v.eq_ignore_ascii_case("tcp"));
        let on_upgrade = if wants_tcp_upgrade { Some(hyper::upgrade::on(&mut request)) } else { None };
        let (method, target) = (request.method().clone(), request.uri().to_string());
        let Ok(body) = timeout(Duration::from_secs(10), Limited::new(request.into_body(), MAX_BODY).collect()).await?
        else {
            return Ok(refuse(StatusCode::FORBIDDEN, "invalid request body length"));
        };
        let body = body.to_bytes();
        let checked = match authorize(&method, &target, &body) {
            Ok(checked) => checked,
            Err(Denied(reason)) => return Ok(refuse(StatusCode::FORBIDDEN, reason)),
        };
        match checked {
            Target::None => {}
            Target::Container(id) => {
                if let Some(refused) = self.verify_container(id).await? {
                    return Ok(refused);
                }
            }
            Target::Exec(exec_id) => {
                if let Some(refused) = self.verify_exec(exec_id).await? {
                    return Ok(refused);
                }
            }
            Target::ExecStart(exec_id) => {
                let Some(on_upgrade) = on_upgrade else {
                    return Ok(refuse(StatusCode::FORBIDDEN, "exec start requires tcp upgrade"));
                };
                if let Some(refused) = self.verify_exec(exec_id).await? {
                    return Ok(refused);
                }
                let mut engine = timeout(Duration::from_secs(5), UnixStream::connect(&self.socket)).await??;
                let head = format!(
                    "POST {API}/exec/{exec_id}/start HTTP/1.1\r\n\
                     Host: docker\r\n\
                     Content-Type: application/json\r\n\
                     Connection: Upgrade\r\n\
                     Upgrade: tcp\r\n\
                     Content-Length: {}\r\n\r\n",
                    body.len()
                );
                engine.write_all(head.as_bytes()).await?;
                engine.write_all(&body).await?;
                let mut raw = Vec::with_capacity(512);
                let mut chunk = [0u8; 512];
                let header_end = timeout(Duration::from_secs(10), async {
                    loop {
                        if let Some(pos) = raw.windows(4).position(|w| w == b"\r\n\r\n") {
                            return Ok::<_, Failure>(pos + 4);
                        }
                        if raw.len() >= MAX_HEAD {
                            return Err("upstream upgrade headers too large".into());
                        }
                        let read = engine.read(&mut chunk).await?;
                        if read == 0 {
                            return Err("upstream closed during upgrade".into());
                        }
                        raw.extend_from_slice(&chunk[..read]);
                    }
                })
                .await??;
                let status_line = String::from_utf8_lossy(&raw[..header_end]);
                if !status_line.starts_with("HTTP/1.1 101") {
                    return Ok(refuse(StatusCode::BAD_GATEWAY, "Docker engine refused exec upgrade"));
                }
                let trailing = raw.split_off(header_end);
                tokio::spawn(async move {
                    if let Ok(upgraded) = on_upgrade.await {
                        let mut client = TokioIo::new(upgraded);
                        if !trailing.is_empty() && client.write_all(&trailing).await.is_err() {
                            return;
                        }
                        let _ = tokio::io::copy_bidirectional(&mut client, &mut engine).await;
                    }
                });
                return Ok(Response::builder()
                    .status(StatusCode::SWITCHING_PROTOCOLS)
                    .header(CONNECTION, "Upgrade")
                    .header(UPGRADE, "tcp")
                    .body(Bytes::new())?);
            }
        }
        let content_type = if method == Method::PUT { "application/x-tar" } else { "application/json" };
        let answer = self.send(method, &target, body, content_type).await?;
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
                .with_upgrades()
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
    gate.send(Method::GET, "/_ping", Bytes::new(), "application/json")
        .await
        .is_ok_and(|answer| answer.status() == StatusCode::OK)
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
            "Image": "alpine:3.20", "Tty": true, "OpenStdin": true, "AttachStdout": false,
            "Labels": {LABEL: "true"},
            "HostConfig": {
                "NetworkMode": NETWORK, "NanoCpus": 1_000_000_000, "Memory": GIB, "MemorySwap": GIB,
                "PidsLimit": 256,
                "CapDrop": ["ALL"],
                "CapAdd": ALLOWED_CAP_ADD,
                "SecurityOpt": ["no-new-privileges:true"],
            },
        })
    }
    fn allowed(method: &str, target: &str, body: &str) -> bool {
        authorize(&Method::from_bytes(method.as_bytes()).unwrap(), target, body.as_bytes()).is_ok()
    }

    #[test]
    fn the_requests_of_the_platform_pass() {
        let id = id();
        let network = json!({"Name": NETWORK, "Driver": "bridge", "Internal": true}).to_string();
        let tar = cyberlab_domain::flags::tar_archive("/flag.txt", "IIC{lab-1234}").unwrap();
        assert!(allowed("GET", "/_ping", ""));
        assert!(allowed("GET", &format!("/v1.44/networks/{NETWORK}"), ""));
        assert!(allowed("DELETE", &format!("/v1.44/networks/{NETWORK}"), ""));
        assert!(allowed("POST", "/v1.44/networks/create", &network));
        assert!(allowed("POST", CREATE, &container().to_string()));
        assert_eq!(
            authorize(&Method::PUT, &format!("/v1.44/containers/{id}/archive?path=/"), &tar),
            Ok(Target::Container(id.as_str()))
        );
        let exec_create = json!({
            "AttachStdin": true, "AttachStdout": true, "AttachStderr": true,
            "Tty": true, "Privileged": false, "Cmd": ["/bin/sh"],
        })
        .to_string();
        assert_eq!(
            authorize(&Method::POST, &format!("/v1.44/containers/{id}/exec"), exec_create.as_bytes()),
            Ok(Target::Container(id.as_str()))
        );
        let exec_start = json!({"Detach": false, "Tty": true}).to_string();
        assert_eq!(
            authorize(&Method::POST, &format!("/v1.44/exec/{id}/start"), exec_start.as_bytes()),
            Ok(Target::ExecStart(id.as_str()))
        );
        assert_eq!(
            authorize(&Method::POST, &format!("/v1.44/exec/{id}/resize?h=24&w=80"), b""),
            Ok(Target::Exec(id.as_str()))
        );
        for (method, rest) in [
            ("POST", "/start"),
            ("POST", "/stop?t=2"),
            ("GET", "/json"),
            ("GET", "/logs?stdout=1&stderr=1&tail=100"),
            ("DELETE", "?force=1&v=1"),
        ] {
            let target = format!("/v1.44/containers/{id}{rest}");
            assert_eq!(
                authorize(&method.parse().unwrap(), &target, b""),
                Ok(Target::Container(id.as_str())),
                "{target}"
            );
        }
    }

    #[test]
    fn unsafe_exec_requests_are_refused() {
        let id = id();
        let bad_creates = [
            json!({"AttachStdin": true, "AttachStdout": true, "AttachStderr": true, "Tty": true, "Privileged": true, "Cmd": ["/bin/sh"]}),
            json!({"AttachStdin": true, "AttachStdout": true, "AttachStderr": true, "Tty": true, "Privileged": false, "Cmd": ["/bin/sh", "-c", "id"]}),
            json!({"AttachStdin": true, "AttachStdout": true, "AttachStderr": true, "Tty": false, "Privileged": false, "Cmd": ["/bin/sh"]}),
            json!({"AttachStdin": false, "AttachStdout": true, "AttachStderr": true, "Tty": true, "Privileged": false, "Cmd": ["/bin/sh"]}),
        ];
        for body in bad_creates {
            assert!(!allowed("POST", &format!("/v1.44/containers/{id}/exec"), &body.to_string()), "{body}");
        }
        assert!(!allowed(
            "POST",
            &format!("/v1.44/exec/{id}/start"),
            &json!({"Detach": true, "Tty": true}).to_string()
        ));
        assert!(!allowed(
            "POST",
            &format!("/v1.44/exec/{id}/start"),
            &json!({"Detach": false, "Tty": false}).to_string()
        ));
        assert!(!allowed("POST", &format!("/v1.44/exec/{id}/resize?h=0&w=80"), ""));
        assert!(!allowed("POST", &format!("/v1.44/exec/{id}/resize?h=24&w=9999"), ""));
        assert!(!allowed("POST", &format!("/v1.44/exec/{id}/resize?w=80&h=24"), ""));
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
            ("DELETE", "/v1.44/networks/bridge".into()),
            ("PUT", format!("/v1.44/containers/{id}/archive?path=/etc")),
            ("PUT", format!("/v1.44/containers/{id}/archive?path=/")),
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
            ("HostConfig", "CapDrop", json!([])),
            ("HostConfig", "SecurityOpt", json!([])),
            ("HostConfig", "NetworkMode", json!("host")),
            ("HostConfig", "PidsLimit", json!(-1)),
            ("HostConfig", "NanoCpus", json!(0)),
            ("HostConfig", "MemorySwap", json!(-1)),
            ("HostConfig", "MemorySwap", json!(2 * GIB)),
            ("Labels", "other", json!("x")),
            ("Labels", LABEL, json!("false")),
            ("", "Image", json!("-v")),
            ("", "Cmd", json!(["sh"])),
            ("", "Tty", json!(false)),
            ("", "OpenStdin", json!(false)),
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
