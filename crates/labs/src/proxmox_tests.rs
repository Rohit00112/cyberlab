//! The provider against a small stand-in for the Proxmox API.
use super::*;
use cyberlab_common::Secret;
use http_body_util::{BodyExt, Full};
use hyper::body::{Bytes, Incoming};
use hyper::{Request, Response};
use hyper_util::rt::TokioIo;
use std::sync::{Arc, Mutex};
use tokio::net::TcpListener;

/// Answers a request with `data`, or with an error status.
type Script = fn(&str) -> Result<Value, u16>;
type Calls = Arc<Mutex<Vec<String>>>;

const NEW: NewMachine<'_> =
    NewMachine { name: "lab-a", image: "9000", network: "stu1", flag_path: "/flag.txt", flag: "IIC{x}" };

fn settings() -> ProxmoxSettings {
    ProxmoxSettings {
        endpoint: "https://pve.test:8006/".into(),
        user: "u@pve!t".into(),
        token_uuid: Secret::new("secret"),
        node: "pve".into(),
        storage: "local-lvm".into(),
        bridge: "vmbr0".into(),
        sdn_vnet: String::new(),
        sdn_vnet_pool: String::new(),
        verify_ssl: true,
        force_ipv6: false,
        agent_wait_seconds: 30,
    }
}

async fn stand_in(settings: ProxmoxSettings, script: Script) -> std::io::Result<(Proxmox, Calls)> {
    let listener = TcpListener::bind("127.0.0.1:0").await?;
    let endpoint = format!("http://{}", listener.local_addr()?);
    let calls = Calls::default();
    let log = calls.clone();
    tokio::spawn(async move {
        while let Ok((stream, _)) = listener.accept().await {
            let log = log.clone();
            let service = hyper::service::service_fn(move |request: Request<Incoming>| {
                let log = log.clone();
                async move {
                    assert_eq!(request.headers()["authorization"], "PVEAPIToken=u@pve!t=secret");
                    let path = request.uri().to_string();
                    let line = format!("{} {}", request.method(), path.trim_start_matches("/api2/json"));
                    let body = request.into_body().collect().await?.to_bytes();
                    let full = format!("{line} {}", String::from_utf8_lossy(&body)).trim().to_owned();
                    if let Ok(mut log) = log.lock() {
                        log.push(full);
                    }
                    let (status, body) = match script(&line) {
                        Ok(data) => (200, json!({"data": data}).to_string()),
                        Err(status) => (status, "no".into()),
                    };
                    let mut response = Response::new(Full::new(Bytes::from(body)));
                    *response.status_mut() = hyper::StatusCode::from_u16(status).unwrap_or_default();
                    Ok::<_, hyper::Error>(response)
                }
            });
            tokio::spawn(hyper::server::conn::http1::Builder::new().serve_connection(TokioIo::new(stream), service));
        }
    });
    let mut provider = Proxmox::build(&settings, endpoint).unwrap_or_else(|e| panic!("{e}"));
    provider.pause = Duration::from_millis(1);
    provider.agent_wait = Duration::from_millis(50);
    Ok((provider, calls))
}

fn healthy(line: &str) -> Result<Value, u16> {
    Ok(match line {
        "GET /cluster/nextid" => json!("105"),
        "GET /nodes/pve/network/vmbr0" => json!({"type": "bridge"}),
        "GET /nodes/pve/qemu" => json!([{"vmid": 9000, "template": 1}, {"vmid": 104}]),
        "GET /nodes/pve/storage/local-lvm/status" => json!({"active": 1, "content": "images,rootdir"}),
        "PUT /nodes/pve/qemu/105/config" | "POST /nodes/pve/qemu/105/agent/ping" => json!(null),
        "POST /nodes/pve/qemu/105/agent/file-write" => json!(null),
        "GET /nodes/pve/qemu/105/agent/file-read?file=%2Fflag.txt" => json!({"content": "IIC{x}\n"}),
        "GET /nodes/pve/qemu/105/config" => json!({"name": "lab-a"}),
        "GET /nodes/pve/qemu/105/agent/network-get-interfaces" => json!({"result": [
            {"ip-addresses": [{"ip-address": "127.0.0.1", "ip-address-type": "ipv4"}]},
            {"ip-addresses": [{"ip-address": "10.0.0.9", "ip-address-type": "ipv4"}]},
        ]}),
        line if line.contains("/tasks/") => json!({"status": "stopped", "exitstatus": "OK"}),
        line if line.starts_with("POST") || line.starts_with("DELETE") => json!("UPID:pve:1:qm:105:u@pve!t:"),
        _ => return Err(500),
    })
}

#[tokio::test]
async fn a_machine_is_cloned_started_and_given_its_flag() -> std::io::Result<()> {
    let (provider, calls) = stand_in(settings(), healthy).await?;
    let created = provider.create(&NEW).await.unwrap_or_else(|e| panic!("{e}"));
    assert_eq!((created.provider_ref.as_str(), created.ip.as_str()), ("105", "10.0.0.9"));
    let calls = calls.lock().map(|c| c.join("\n")).unwrap_or_default();
    assert!(calls.contains(r#"/qemu/9000/clone {"newid":105,"name":"lab-a","full":1,"storage":"local-lvm"}"#));
    assert!(calls.contains(r#"{"net0":"virtio,bridge=vmbr0"}"#));
    assert!(calls.contains(r#"{"file":"/flag.txt","content":"IIC{x}\n"}"#));
    Ok(())
}

#[tokio::test]
async fn a_failed_machine_is_offered_for_removal_only_when_it_is_ours() -> std::io::Result<()> {
    let (provider, _) = stand_in(settings(), |line| match line {
        "POST /nodes/pve/qemu/105/agent/ping" => Err(500),
        _ => healthy(line),
    })
    .await?;
    let error = provider.create(&NEW).await.err().unwrap_or_else(|| panic!("the agent never answered"));
    assert_eq!(error.provider_ref.as_deref(), Some("105"));
    assert!(error.message.contains("last agent error"));

    let (provider, _) = stand_in(settings(), |line| match line {
        "POST /nodes/pve/qemu/105/agent/ping" => Err(500),
        "GET /nodes/pve/qemu/105/config" => Ok(json!({"name": "somebody-else"})),
        _ => healthy(line),
    })
    .await?;
    assert_eq!(provider.create(&NEW).await.err().and_then(|e| e.provider_ref), None);
    Ok(())
}

#[tokio::test]
async fn nothing_is_cloned_from_an_ordinary_machine() -> std::io::Result<()> {
    let (provider, calls) = stand_in(settings(), healthy).await?;
    assert!(provider.create(&NewMachine { image: "104", ..NEW }).await.is_err());
    assert!(provider.create(&NewMachine { image: "9000/../1", ..NEW }).await.is_err());
    assert!(calls.lock().is_ok_and(|calls| !calls.iter().any(|call| call.contains("/clone"))));
    Ok(())
}

#[tokio::test]
async fn a_failed_task_is_a_failure() -> std::io::Result<()> {
    let (provider, _) = stand_in(settings(), |line| {
        if line.contains("/tasks/") { Ok(json!({"status": "stopped", "exitstatus": "locked"})) } else { healthy(line) }
    })
    .await?;
    let error = provider.stop("105").await.err().map(|e| e.message);
    assert_eq!(error.as_deref(), Some("Proxmox task failed: locked"));
    assert!(provider.remove("105").await.is_err(), "a machine that may still run must not be deleted");
    Ok(())
}

fn pooled(line: &str) -> Result<Value, u16> {
    let subnet = |third: u8| {
        json!([{"cidr": format!("10.50.{third}.0/24"), "gateway": format!("10.50.{third}.1"), "dhcp-range":
            [{"start-address": format!("10.50.{third}.10"), "end-address": format!("10.50.{third}.99")}]}])
    };
    Ok(match line {
        "GET /cluster/sdn/vnets/stu1" => json!({"vnet": "stu1", "zone": "labs"}),
        "GET /nodes/pve/sdn/zones" => json!([{"zone": "labs", "status": "available"}]),
        "GET /nodes/pve/sdn/zones/labs/bridges" => json!([{"name": "stu1"}]),
        "GET /cluster/sdn/vnets/stu1/subnets" => subnet(1),
        "GET /cluster/sdn/vnets/stu2/subnets" => subnet(2),
        _ => return healthy(line),
    })
}

#[tokio::test]
async fn a_pooled_machine_uses_only_its_own_checked_network() -> std::io::Result<()> {
    let pool = || ProxmoxSettings { sdn_vnet_pool: "stu1,stu2".into(), ..settings() };
    let (provider, calls) = stand_in(pool(), pooled).await?;
    provider.create(&NEW).await.unwrap_or_else(|e| panic!("{e}"));
    assert!(calls.lock().is_ok_and(|calls| calls.iter().any(|call| call.contains("bridge=stu1"))));
    assert!(provider.ensure_network("other").await.is_err());

    // The second network was changed later and now covers the first one.
    let (provider, _) = stand_in(pool(), |line| match line {
        "GET /cluster/sdn/vnets/stu2/subnets" => pooled("GET /cluster/sdn/vnets/stu1/subnets"),
        _ => pooled(line),
    })
    .await?;
    assert!(provider.ensure_network("stu1").await.is_err());
    Ok(())
}

#[test]
fn unsafe_settings_are_refused() {
    let refused = |change: fn(&mut ProxmoxSettings)| {
        let mut settings = settings();
        change(&mut settings);
        Proxmox::new(&settings, false).is_err()
    };
    assert!(!refused(|_| {}));
    assert!(refused(|s| s.endpoint = "http://pve.test:8006".into()));
    assert!(refused(|s| s.node = "pve/../x".into()));
    assert!(refused(|s| s.sdn_vnet = "a/b".into()));
    assert!(refused(|s| (s.sdn_vnet, s.sdn_vnet_pool) = ("a".into(), "b,c".into())));
    assert!(refused(|s| s.agent_wait_seconds = 5));
    assert!(Proxmox::new(&settings(), true).is_err(), "production");
}
