//! WireGuard keys, addresses and the client configuration file.
use crate::error::{Error, Result};
use crate::validate::Validate;
use base64::{Engine, engine::general_purpose::STANDARD};
use serde::Deserialize;
use std::net::IpAddr;
use utoipa::ToSchema;
use x25519_dalek::{PublicKey, StaticSecret};

pub const ALLOWED_SUBNETS: [&str; 2] = ["10.100.0.0/16", "10.200.0.0/24"];
pub const PEER_DAYS: i64 = 7;

#[derive(Debug, Deserialize, ToSchema)]
pub struct VPNPeerRegisterIn {
    pub client_public_key: Option<String>,
}
impl Validate for VPNPeerRegisterIn {}

/// A canonical, non-zero 32-byte key in base64.
pub fn valid_public_key(value: &str) -> bool {
    STANDARD.decode(value).is_ok_and(|raw| raw.len() == 32 && raw != [0; 32] && STANDARD.encode(&raw) == value)
}

/// `host:port` with a DNS name, an IPv4 address or a bracketed IPv6 address.
pub fn valid_endpoint(value: &str) -> bool {
    let Some((host, port)) = value.rsplit_once(':') else { return false };
    if !port.parse::<u16>().is_ok_and(|p| p > 0) || !port.bytes().all(|b| b.is_ascii_digit()) {
        return false;
    }
    if let Some(v6) = host.strip_prefix('[').and_then(|h| h.strip_suffix(']')) {
        return matches!(v6.parse(), Ok(IpAddr::V6(_)));
    }
    let label = |l: &str| {
        (1..=63).contains(&l.len())
            && l.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
            && !l.starts_with('-')
            && !l.ends_with('-')
    };
    host.len() <= 253 && host.split('.').all(label)
}

/// A new private and public key pair, both in base64.
pub fn generate_keypair() -> (String, String) {
    let mut seed = [0u8; 32];
    rand::RngCore::fill_bytes(&mut rand::rng(), &mut seed);
    let secret = StaticSecret::from(seed);
    (STANDARD.encode(secret.to_bytes()), STANDARD.encode(PublicKey::from(&secret).as_bytes()))
}

/// The first free address from 10.200.0.2 to 10.200.0.254.
pub fn free_address(taken: &[String]) -> Result<String> {
    (2..255)
        .map(|host| format!("10.200.0.{host}"))
        .find(|ip| !taken.contains(ip))
        .ok_or_else(|| Error::unavailable("VPN address pool exhausted. Please contact platform administrators."))
}

pub fn client_config(private_key: &str, address: &str, server_key: &str, endpoint: &str, installed: bool) -> String {
    let note = if installed { "" } else { "# Development preview: peer not installed on a server." };
    format!(
        "[Interface]\n{note}\nPrivateKey = {private_key}\nAddress = {address}/32\n\n[Peer]\n\
         PublicKey = {server_key}\nEndpoint = {endpoint}\nAllowedIPs = {}\nPersistentKeepalive = 25\n",
        ALLOWED_SUBNETS.join(", ")
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn generated_keys_are_valid_and_match() {
        let (private, public) = generate_keypair();
        assert!(valid_public_key(&public));
        let raw: [u8; 32] = STANDARD.decode(private).ok().and_then(|r| r.try_into().ok()).unwrap_or_default();
        assert_eq!(STANDARD.encode(PublicKey::from(&StaticSecret::from(raw)).as_bytes()), public);
        for bad in ["", "abc", &STANDARD.encode([0u8; 32]), &STANDARD.encode([1u8; 31]), &format!("{public} ")] {
            assert!(!valid_public_key(bad), "{bad:?}");
        }
    }

    #[test]
    fn endpoints() {
        for good in ["vpn.example.org:51820", "localhost:1", "10.0.0.1:51820", "[2001:db8::1]:51820"] {
            assert!(valid_endpoint(good), "{good}");
        }
        for bad in [
            "",
            "vpn.example.org",
            "vpn:0",
            "vpn:70000",
            "a b:1",
            "u@h:1",
            "h:1/x",
            "-a:1",
            "[::1:1",
            "2001:db8::1:51820",
            "h:+1",
        ] {
            assert!(!valid_endpoint(bad), "{bad}");
        }
    }

    #[test]
    fn addresses_run_out_cleanly() {
        assert_eq!(free_address(&["10.200.0.2".into()]).ok().as_deref(), Some("10.200.0.3"));
        let all: Vec<_> = (2..255).map(|n| format!("10.200.0.{n}")).collect();
        assert!(free_address(&all).is_err());
    }
}
