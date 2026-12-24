//! Each gate listens on a Unix socket and does a short list of things for the platform, so that the
//! API and the worker need no privilege on the host.
pub mod docker;
pub mod wireguard;

use std::fs::Permissions;
use std::io::{Error, ErrorKind, Result};
use std::os::unix::fs::{FileTypeExt, PermissionsExt, chown};
use std::path::Path;
use std::time::Duration;
use tokio::net::{UnixListener, UnixStream};
use tokio::time::timeout;

/// Listens on `path`. A socket left by a stopped gate is replaced; one that still answers is not.
pub async fn listen(path: &Path, mode: u32, owner: Option<u32>) -> Result<UnixListener> {
    if let Some(directory) = path.parent() {
        std::fs::create_dir_all(directory)?;
    }
    if let Ok(found) = std::fs::symlink_metadata(path) {
        if !found.file_type().is_socket() {
            return Err(Error::new(ErrorKind::AlreadyExists, format!("{} is not a socket", path.display())));
        }
        if matches!(timeout(Duration::from_secs(1), UnixStream::connect(path)).await, Ok(Ok(_)) | Err(_)) {
            return Err(Error::new(ErrorKind::AddrInUse, format!("another gate is listening on {}", path.display())));
        }
    }
    // The final name appears only after the access rights are set.
    let new = path.with_extension("new");
    match std::fs::remove_file(&new) {
        Err(error) if error.kind() != ErrorKind::NotFound => return Err(error),
        _ => {}
    }
    let listener = UnixListener::bind(&new)?;
    std::fs::set_permissions(&new, Permissions::from_mode(mode))?;
    if owner.is_some() {
        chown(&new, owner, owner)?;
    }
    std::fs::rename(&new, path)?;
    Ok(listener)
}
