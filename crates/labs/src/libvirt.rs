//! Virtual machines through libvirt, by running `virsh`. The program must be installed next to the
//! service; without it this provider reports itself as unreachable. Not verified on a live host.
use crate::provider::{Created, NewMachine, Provider, ProviderError, Result, fail, object};
use async_trait::async_trait;
use base64::{Engine, engine::general_purpose::STANDARD};
use serde_json::{Map, Value, json};
use std::process::Stdio;
use std::time::Duration;
use tokio::io::AsyncWriteExt;
use tokio::process::Command;
use tokio::time::{Instant, sleep, timeout};
use uuid::Uuid;

const MARKER: &str = "cyberlab-overlay:";
const MEMORY_KIB: u32 = 1024 * 1024;

pub struct Libvirt {
    program: String,
    uri: String,
}

fn escape(text: &str) -> String {
    text.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('\'', "&apos;").replace('"', "&quot;")
}

fn between<'a>(text: &'a str, start: &str, end: &str) -> Option<&'a str> {
    text.split_once(start)?.1.split_once(end).map(|(found, _)| found)
}

/// A machine may only be deleted with the disk copy that was made for it.
fn owned_volume(domain_xml: &str) -> Option<String> {
    let token = between(domain_xml, "<description>", "</description>")?.trim().strip_prefix(MARKER)?;
    let valid = token.len() == 32 && token.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'));
    valid.then(|| format!("cyberlab-{token}.qcow2"))
}

/// The first address in the table printed by `virsh domifaddr`.
fn first_address(table: &str) -> Option<String> {
    let mut words = table.split_whitespace().skip_while(|word| *word != "ipv4");
    words.next()?;
    words.next()?.split('/').next().map(str::to_owned)
}

impl Libvirt {
    pub fn new(uri: &str) -> Self {
        Self { program: "virsh".into(), uri: uri.into() }
    }

    async fn virsh(&self, args: &[&str], input: Option<&str>) -> Result<String> {
        let mut child = Command::new(&self.program)
            .args(["--quiet", "--connect", &self.uri])
            .args(args)
            .stdin(if input.is_some() { Stdio::piped() } else { Stdio::null() })
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .kill_on_drop(true)
            .spawn()
            .map_err(|e| ProviderError::new(format!("virsh is not available: {e}")))?;
        if let (Some(text), Some(mut stdin)) = (input, child.stdin.take()) {
            stdin
                .write_all(text.as_bytes())
                .await
                .map_err(|e| ProviderError::new(format!("virsh did not read its input: {e}")))?;
        }
        let output = match timeout(Duration::from_secs(120), child.wait_with_output()).await {
            Err(_) => return fail("libvirt did not answer in time"),
            Ok(output) => output.map_err(|e| ProviderError::new(format!("virsh failed: {e}")))?,
        };
        if !output.status.success() {
            let command = args.first().copied().unwrap_or_default();
            return fail(format!("libvirt {command} failed: {}", String::from_utf8_lossy(&output.stderr).trim()));
        }
        Ok(String::from_utf8_lossy(&output.stdout).trim().to_owned())
    }

    async fn agent(&self, domain: &str, command: &str, arguments: Value) -> Result<Value> {
        let call = json!({"execute": command, "arguments": arguments}).to_string();
        let answer = self.virsh(&["qemu-agent-command", domain, &call, "--timeout", "10"], None).await?;
        let answer: Value = serde_json::from_str(&answer).unwrap_or(Value::Null);
        match answer.get("return") {
            Some(value) => Ok(value.clone()),
            None => fail(format!("QEMU guest agent rejected {command}")),
        }
    }

    /// The guest agent answers only after the system has started.
    async fn write_flag(&self, domain: &str, new: &NewMachine<'_>) -> Result<()> {
        let deadline = Instant::now() + Duration::from_secs(90);
        while let Err(error) = self.agent(domain, "guest-ping", json!({})).await {
            if Instant::now() >= deadline {
                return fail(format!("Guest flag initialization exceeded 90 seconds; last agent error: {error}"));
            }
            sleep(Duration::from_secs(2)).await;
        }
        let handle = self.agent(domain, "guest-file-open", json!({"path": new.flag_path, "mode": "w"})).await?;
        let content = STANDARD.encode(format!("{}\n", new.flag));
        self.agent(domain, "guest-file-write", json!({"handle": handle, "buf-b64": content})).await?;
        self.agent(domain, "guest-file-close", json!({"handle": handle})).await?;
        Ok(())
    }

    async fn address(&self, domain: &str) -> Option<String> {
        first_address(&self.virsh(&["domifaddr", domain, "--source", "lease"], None).await.ok()?)
    }

    async fn exists(&self, domain: &str) -> Result<bool> {
        let all = self.virsh(&["list", "--all", "--uuid"], None).await?;
        Ok(all.lines().any(|uuid| uuid.trim() == domain))
    }
}

fn domain_xml(new: &NewMachine<'_>, token: &str, disk: &str) -> String {
    format!(
        "<domain type='kvm'>
  <name>{name}</name>
  <description>{MARKER}{token}</description>
  <memory unit='KiB'>{MEMORY_KIB}</memory>
  <vcpu placement='static'>1</vcpu>
  <os><type arch='x86_64' machine='q35'>hvm</type><boot dev='hd'/></os>
  <devices>
    <disk type='file' device='disk'>
      <driver name='qemu' type='qcow2'/><source file='{disk}'/><target dev='vda' bus='virtio'/>
    </disk>
    <interface type='network'><source network='{network}'/><model type='virtio'/></interface>
    <graphics type='vnc' port='-1' autoport='yes' listen='127.0.0.1'/>
    <console type='pty'/>
    <channel type='unix'><target type='virtio' name='org.qemu.guest_agent.0'/></channel>
  </devices>
</domain>",
        name = escape(new.name),
        disk = escape(disk),
        network = escape(new.network),
    )
}

/// Without a `forward` element the network has no route to other networks.
fn network_xml(name: &str, third: u8) -> String {
    let bridge: String = name.chars().rev().take(8).collect::<Vec<_>>().into_iter().rev().collect();
    format!(
        "<network>
  <name>{}</name>
  <bridge name='cl-{}' stp='on' delay='0'/>
  <ip address='10.100.{third}.1' netmask='255.255.255.0'>
    <dhcp><range start='10.100.{third}.10' end='10.100.{third}.254'/></dhcp>
  </ip>
</network>",
        escape(name),
        escape(&bridge)
    )
}

#[async_trait]
impl Provider for Libvirt {
    async fn ping(&self) -> bool {
        self.virsh(&["version"], None).await.is_ok()
    }

    async fn ensure_network(&self, name: &str) -> Result<()> {
        let active = self.virsh(&["net-list", "--name"], None).await?;
        if active.lines().any(|line| line.trim() == name) {
            return Ok(());
        }
        let all = self.virsh(&["net-list", "--all", "--name"], None).await?;
        if all.lines().any(|line| line.trim() == name) {
            return self.virsh(&["net-start", name], None).await.map(drop);
        }
        // Each network needs its own address range; the taken ones are those of the other networks.
        let mut taken = Vec::new();
        for other in all.lines().map(str::trim).filter(|line| !line.is_empty()) {
            let xml = self.virsh(&["net-dumpxml", other], None).await?;
            taken.extend(between(&xml, "address='10.100.", ".").and_then(|third| third.parse::<u8>().ok()));
        }
        let Some(third) = (1..=254).find(|third| !taken.contains(third)) else {
            return fail("libvirt has no free lab network range");
        };
        self.virsh(&["net-define", "/dev/stdin"], Some(&network_xml(name, third))).await?;
        self.virsh(&["net-start", name], None).await?;
        self.virsh(&["net-autostart", name], None).await.map(drop)
    }

    /// `image` is the path of a qcow2 disk in a storage pool. Every machine gets its own copy.
    async fn create(&self, new: &NewMachine<'_>) -> Result<Created> {
        let pool = self.virsh(&["vol-pool", new.image], None).await?;
        let token = Uuid::new_v4().simple().to_string();
        let volume = format!("cyberlab-{token}.qcow2");
        self.virsh(&["vol-clone", "--pool", &pool, new.image, &volume], None).await?;
        let started = async {
            let disk = self.virsh(&["vol-path", "--pool", &pool, &volume], None).await?;
            // Defined, not transient: a stopped machine keeps its definition, which names its disk.
            self.virsh(&["define", "/dev/stdin"], Some(&domain_xml(new, &token, &disk))).await?;
            match self.virsh(&["start", new.name], None).await {
                Ok(_) => self.virsh(&["domuuid", new.name], None).await,
                Err(error) => {
                    self.virsh(&["undefine", new.name], None).await?;
                    Err(error)
                }
            }
        };
        let domain = match started.await {
            Ok(domain) => domain,
            Err(error) => {
                // The disk copy belongs only to this attempt.
                if let Err(cleanup) = self.virsh(&["vol-delete", "--pool", &pool, &volume], None).await {
                    tracing::error!(%volume, %cleanup, "could not delete the disk copy of a failed lab");
                }
                return Err(error);
            }
        };
        self.write_flag(&domain, new).await.map_err(|error| error.left_behind(&domain))?;
        let ip = self.address(&domain).await.unwrap_or_else(|| "pending".into());
        Ok(Created { provider_ref: domain, ip })
    }

    async fn stop(&self, domain: &str) -> Result<()> {
        let running = self.virsh(&["list", "--uuid"], None).await?;
        if running.lines().any(|uuid| uuid.trim() == domain) {
            self.virsh(&["destroy", domain], None).await?;
        }
        Ok(())
    }

    async fn remove(&self, domain: &str) -> Result<()> {
        if !self.exists(domain).await? {
            return Ok(());
        }
        let xml = self.virsh(&["dumpxml", domain], None).await?;
        let disk = between(&xml, "<source file='", "'").map(str::to_owned);
        let (Some(volume), Some(disk)) = (owned_volume(&xml), disk) else {
            return fail("Refusing to delete an unowned libvirt disk");
        };
        if !disk.ends_with(&format!("/{volume}")) {
            return fail("Libvirt disk ownership does not match domain");
        }
        self.stop(domain).await?;
        self.virsh(&["undefine", domain], None).await?;
        self.virsh(&["vol-delete", &disk], None).await.map(drop)
    }

    async fn status(&self, domain: &str) -> Map<String, Value> {
        object(match self.virsh(&["domstate", domain, "--reason"], None).await {
            Err(error) => json!({"error": error.message}),
            Ok(state) => {
                let (state, reason) = state.split_once(" (").unwrap_or((&state, ""));
                json!({"status": state, "running": state == "running", "reason": reason.trim_end_matches(')')})
            }
        })
    }

    async fn logs(&self, domain: &str, _: u32) -> String {
        format!("[logs unavailable: libvirt keeps no console log for {domain}]")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const NEW: NewMachine<'_> =
        NewMachine { name: "lab-a", image: "/i.qcow2", network: "cyberlab-1234abcd", flag_path: "/f", flag: "x" };

    #[test]
    fn only_our_own_disk_copies_can_be_deleted() {
        let token = "0123456789abcdef0123456789abcdef";
        let xml = domain_xml(&NEW, token, "/pool/a&b.qcow2");
        assert!(xml.contains("/pool/a&amp;b.qcow2"));
        assert_eq!(owned_volume(&xml), Some(format!("cyberlab-{token}.qcow2")));
        assert_eq!(owned_volume("<description>cyberlab-overlay:../../etc</description>"), None);
        assert_eq!(owned_volume("<domain/>"), None);
    }

    #[test]
    fn lab_networks_are_isolated_and_separate() {
        let xml = network_xml(NEW.network, 7);
        assert!(!xml.contains("forward"));
        assert!(xml.contains("cl-1234abcd") && xml.contains("10.100.7.1"));
    }

    #[test]
    fn the_lease_table_is_read() {
        let table = " vnet0      52:54:00:00:00:01    ipv4         10.100.1.20/24";
        assert_eq!(first_address(table).as_deref(), Some("10.100.1.20"));
        assert_eq!(first_address(""), None);
    }
}
