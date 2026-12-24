//! Client of `cyberlab-wireguard-gate`, the only program that may change the WireGuard interface.
use cyberlab_common::settings::WireguardSettings;
use cyberlab_domain::{Error, Result};
use cyberlab_store::vpn::PeerServer;
use serde_json::json;
use std::time::Duration;
use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader};
use tokio::net::UnixStream;
use tokio::time::timeout;

pub struct WireguardGate {
    socket: String,
    token: String,
}

impl WireguardGate {
    /// `None` when no gate is configured.
    pub fn new(settings: &WireguardSettings) -> Option<Self> {
        let (socket, token) = (&settings.control_socket, settings.control_token.expose());
        (socket.starts_with('/') && token.len() >= 32).then(|| Self { socket: socket.clone(), token: token.to_owned() })
    }

    async fn call(&self, action: &str, public_key: &str, ip: &str) -> Result<()> {
        let request = json!({"token": self.token, "action": action, "public_key": public_key, "ip": ip});
        let exchange = async {
            let mut stream = UnixStream::connect(&self.socket).await?;
            stream.write_all(format!("{request}\n").as_bytes()).await?;
            let mut answer = String::new();
            BufReader::new(stream.take(4096)).read_line(&mut answer).await?;
            std::io::Result::Ok(answer)
        };
        let failed = || Error::unavailable("WireGuard peer server did not confirm the operation");
        let answer = timeout(Duration::from_secs(12), exchange)
            .await
            .map_err(|e| failed().because(e))?
            .map_err(|e| failed().because(e))?;
        if answer == "{\"ok\": true}\n" { Ok(()) } else { Err(failed()) }
    }
}

impl PeerServer for WireguardGate {
    async fn install(&self, public_key: &str, ip: &str) -> Result<()> {
        self.call("install", public_key, ip).await
    }
    async fn remove(&self, public_key: &str, ip: &str) -> Result<()> {
        self.call("remove", public_key, ip).await
    }
}
