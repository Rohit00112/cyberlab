//! The real provider through the real gate to a real engine. Runs when `TEST_DOCKER_IMAGE` names a
//! local image that has `sh`; `TEST_DOCKER_SOCKET` is the engine.
#![allow(clippy::unwrap_used)]
use cyberlab_common::Settings;
use cyberlab_labs::docker::Docker;
use cyberlab_labs::provider::{NewMachine, Provider};
use std::path::PathBuf;

#[tokio::test]
async fn a_lab_lives_and_ends_through_the_gate() {
    let Ok(image) = std::env::var("TEST_DOCKER_IMAGE") else {
        eprintln!("skipped: TEST_DOCKER_IMAGE is not set");
        return;
    };
    let engine = std::env::var("TEST_DOCKER_SOCKET").unwrap_or_else(|_| "/var/run/docker.sock".into());
    let control = std::env::temp_dir().join(format!("cyberlab-gate-{}.sock", std::process::id()));
    let listener = cyberlab_gates::listen(&control, 0o600, None).await.unwrap();
    assert!(cyberlab_gates::listen(&control, 0o600, None).await.is_err(), "a live gate must not be replaced");
    tokio::spawn(cyberlab_gates::docker::serve(listener, PathBuf::from(&engine)));

    let mut settings = Settings::from_lookup(|name| (name == "LAB_PROVIDER").then(|| "docker".into())).unwrap();
    settings.labs.docker_socket = control.display().to_string();
    let docker = Docker::new(&settings.labs, true);
    assert!(docker.ping().await);
    let tag = format!("{:08x}", std::process::id());
    let (network, name) = (format!("cyberlab-{tag}"), format!("lab-{tag}-00000001"));
    docker.ensure_network(&network).await.unwrap();
    docker.ensure_network(&network).await.unwrap();
    let machine = NewMachine {
        name: &name,
        image: &image,
        network: &network,
        flag_path: "/flag.txt",
        flag: "IIC{it's \"quoted\" $HOME}",
    };
    let created = docker.create(&machine).await.unwrap();
    let id = created.provider_ref.as_str();
    assert!(created.ip.parse::<std::net::Ipv4Addr>().is_ok(), "{}", created.ip);
    assert_eq!(docker.status(id).await["running"], true);
    let flag = tokio::process::Command::new("docker").args(["exec", id, "cat", "/flag.txt"]).output().await.unwrap();
    assert_eq!(String::from_utf8_lossy(&flag.stdout).trim(), machine.flag);
    assert!(!docker.logs(id, 10).await.starts_with("[logs unavailable"));

    // Interactive terminal exec + resize + raw PTY stream through the gate.
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    let mut session = docker.open_terminal(id).await.unwrap();
    docker.resize_terminal(&session.exec_id, 80, 24).await.unwrap();
    session.stream.write_all(b"cat /flag.txt\n").await.unwrap();
    let mut out = String::from_utf8_lossy(&session.initial).into_owned();
    let mut buf = [0u8; 1024];
    let found = tokio::time::timeout(std::time::Duration::from_secs(5), async {
        while !out.contains(machine.flag) {
            let n = session.stream.read(&mut buf).await.unwrap();
            assert!(n > 0, "terminal stream ended before flag arrived: {out:?}");
            out.push_str(&String::from_utf8_lossy(&buf[..n]));
        }
    })
    .await;
    assert!(found.is_ok(), "flag not found in terminal output: {out:?}");
    let _ = session.stream.write_all(b"exit\n").await;
    drop(session);

    docker.stop(id).await.unwrap();
    assert_eq!(docker.status(id).await["running"], false);
    docker.remove(id).await.unwrap();
    // Both report success for a machine that is already gone.
    docker.stop(id).await.unwrap();
    docker.remove(id).await.unwrap();
    docker.remove_network(&network).await.unwrap();
    docker.remove_network(&network).await.unwrap();
    std::fs::remove_file(control).unwrap();
}
