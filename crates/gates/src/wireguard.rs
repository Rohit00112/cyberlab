//! Adds and removes peers of one WireGuard interface. Nothing else: no shell, no routes, no private keys.
use cyberlab_domain::vpn::valid_public_key;
use serde::Deserialize;
use std::collections::HashMap;
use std::net::Ipv4Addr;
use std::path::PathBuf;
use std::time::Duration;
use subtle::ConstantTimeEq;
use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader};
use tokio::net::{UnixListener, UnixStream};
use tokio::process::Command;
use tokio::time::timeout;

const MAX_REQUEST: u64 = 4096;

pub struct Gate {
    pub interface: String,
    pub token: String,
    /// The `wg` program.
    pub program: PathBuf,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Request {
    token: String,
    action: Action,
    public_key: String,
    ip: String,
}

#[derive(Deserialize, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
enum Action {
    Install,
    Remove,
}

fn valid_address(text: &str) -> bool {
    text.parse::<Ipv4Addr>().is_ok_and(|ip| matches!(ip.octets(), [10, 200, 0, 2..=254]))
}

impl Gate {
    async fn wg(&self, arguments: &[&str]) -> Result<String, String> {
        let run = Command::new(&self.program).args(arguments).kill_on_drop(true).output();
        let output = timeout(Duration::from_secs(10), run)
            .await
            .map_err(|_| "wg did not finish in time".to_owned())?
            .map_err(|error| format!("wg could not be started: {error}"))?;
        if !output.status.success() {
            return Err(format!("wg failed: {}", String::from_utf8_lossy(&output.stderr).trim()));
        }
        Ok(String::from_utf8_lossy(&output.stdout).into_owned())
    }

    /// Refuses to work on an interface with another key: its peers would not be ours.
    pub async fn check_interface(&self, expected_key: &str) -> Result<(), String> {
        let name = &self.interface;
        let valid = (1..=15).contains(&name.len())
            && name.chars().all(|c| c.is_ascii_alphanumeric() || "_-".contains(c))
            && !name.starts_with('-');
        if !valid || self.token.len() < 32 || !valid_public_key(expected_key) {
            return Err("WG_INTERFACE, WG_CONTROL_TOKEN (32 characters or more) and WG_EXPECTED_PUBLIC_KEY \
                        are required"
                .into());
        }
        if self.wg(&["show", name, "public-key"]).await?.trim() != expected_key {
            return Err(format!("the interface {name} does not have the expected public key"));
        }
        Ok(())
    }

    async fn routes(&self) -> Result<HashMap<String, String>, String> {
        let list = self.wg(&["show", &self.interface, "allowed-ips"]).await?;
        Ok(list
            .lines()
            .filter_map(|line| line.split_once('\t'))
            .map(|(key, routes)| (key.to_owned(), routes.trim().to_owned()))
            .collect())
    }

    async fn perform(&self, line: &str) -> Result<(), String> {
        // The error of the parser could repeat a part of the token.
        let request: Request = serde_json::from_str(line).map_err(|_| "invalid request")?;
        if !bool::from(request.token.as_bytes().ct_eq(self.token.as_bytes())) {
            return Err("wrong token".into());
        }
        let key = request.public_key.as_str();
        if !valid_public_key(key) || !valid_address(&request.ip) {
            return Err("invalid peer key or address".into());
        }
        let route = format!("{}/32", request.ip);
        let current = self.routes().await?;
        if current.get(key).is_some_and(|known| *known != route) {
            return Err("the peer already has another route".into());
        }
        if request.action == Action::Remove {
            self.wg(&["set", &self.interface, "peer", key, "remove"]).await?;
            let gone = !self.routes().await?.contains_key(key);
            return if gone { Ok(()) } else { Err("the peer is still present".into()) };
        }
        if current.iter().any(|(other, known)| other != key && known.split(", ").any(|one| one == route)) {
            return Err("the route belongs to another peer".into());
        }
        self.wg(&["set", &self.interface, "peer", key, "allowed-ips", &route]).await?;
        if self.routes().await?.get(key) == Some(&route) { Ok(()) } else { Err("the peer was not installed".into()) }
    }

    async fn handle(&self, mut stream: UnixStream) -> std::io::Result<()> {
        let mut line = String::new();
        let (read, mut write) = stream.split();
        let mut read = BufReader::new(read.take(MAX_REQUEST));
        let result = match timeout(Duration::from_secs(10), read.read_line(&mut line)).await {
            Ok(Ok(_)) if line.ends_with('\n') => self.perform(&line).await,
            _ => Err("incomplete or oversized request".into()),
        };
        if let Err(reason) = &result {
            eprintln!("wireguard gate: refused: {reason}");
        }
        let answer: &[u8] = if result.is_ok() { b"{\"ok\": true}\n" } else { b"{\"ok\": false}\n" };
        timeout(Duration::from_secs(5), write.write_all(answer)).await?
    }

    /// One request at a time, because each one reads the peers and then changes them.
    pub async fn serve(&self, listener: UnixListener) -> std::io::Result<()> {
        loop {
            let (stream, _) = listener.accept().await?;
            if let Err(error) = self.handle(stream).await {
                eprintln!("wireguard gate: connection failed: {error}");
            }
        }
    }
}
