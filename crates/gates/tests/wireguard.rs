//! The real client and the real gate with a stand-in for the `wg` program.
#![allow(clippy::unwrap_used)]
use cyberlab_common::Settings;
use cyberlab_domain::vpn::generate_keypair;
use cyberlab_gates::wireguard::Gate;
use cyberlab_labs::wireguard::WireguardGate;
use cyberlab_store::vpn::PeerServer;
use std::os::unix::fs::PermissionsExt;

/// Keeps the peers in a file, one `key<TAB>route` for each line, as `wg show … allowed-ips` prints them.
const WG: &str = r#"#!/bin/sh
state="$0.peers"; touch "$state"
case "$1 $3" in
  "show public-key") cat "$0.key" ;;
  "show allowed-ips") cat "$state" ;;
  "set peer")
    grep -vF "$4" "$state" > "$state.new"; mv "$state.new" "$state"
    [ "$5" = remove ] || printf '%s\t%s\n' "$4" "$6" >> "$state" ;;
  *) exit 1 ;;
esac
"#;

#[tokio::test]
async fn peers_are_installed_and_removed_but_never_taken_over() {
    let folder = std::env::temp_dir().join(format!("cyberlab-wg-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    let (program, socket) = (folder.join("wg"), folder.join("control.sock"));
    std::fs::write(&program, WG).unwrap();
    std::fs::set_permissions(&program, std::fs::Permissions::from_mode(0o700)).unwrap();
    let (server, one, two) = (generate_keypair().1, generate_keypair().1, generate_keypair().1);
    std::fs::write(folder.join("wg.key"), format!("{server}\n")).unwrap();

    let token = "t".repeat(32);
    let gate = Gate { interface: "wg0".into(), token: token.clone(), program };
    assert!(gate.check_interface(&one).await.is_err());
    gate.check_interface(&server).await.unwrap();
    let listener = cyberlab_gates::listen(&socket, 0o600, None).await.unwrap();
    tokio::spawn(async move { gate.serve(listener).await });

    let client = |token: &str| {
        let (socket, token) = (socket.display().to_string(), token.to_owned());
        let settings = Settings::from_lookup(|name| match name {
            "WIREGUARD_CONTROL_SOCKET" => Some(socket.clone()),
            "WIREGUARD_CONTROL_TOKEN" => Some(token.clone()),
            _ => None,
        });
        WireguardGate::new(&settings.unwrap().wireguard).unwrap()
    };
    let known = client(&token);
    known.install(&one, "10.200.0.2").await.unwrap();
    known.install(&one, "10.200.0.2").await.unwrap();
    assert!(known.install(&two, "10.200.0.2").await.is_err(), "the address is in use");
    assert!(known.install(&one, "10.200.0.3").await.is_err(), "the key has another address");
    assert!(known.install(&two, "10.200.0.1").await.is_err(), "the server's address");
    assert!(known.install(&two, "10.201.0.2").await.is_err(), "another network");
    assert!(known.install("not a key", "10.200.0.4").await.is_err());
    assert!(client(&"x".repeat(32)).install(&two, "10.200.0.4").await.is_err(), "a wrong token");
    known.remove(&one, "10.200.0.2").await.unwrap();
    known.remove(&one, "10.200.0.2").await.unwrap();
    known.install(&two, "10.200.0.2").await.unwrap();
    std::fs::remove_dir_all(folder).unwrap();
}
