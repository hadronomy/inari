//! A socket in a directory that only the Agent account and root can enter.
//!
//! The directory is the access rule, because POSIX does not make every system
//! check the mode of the socket itself.

use std::fs::{self, DirBuilder};
use std::io;
use std::os::unix::fs::{DirBuilderExt as _, MetadataExt as _};
use std::path::{Path, PathBuf};

use contract::Principal;
use interprocess::local_socket::tokio::prelude::*;
use interprocess::local_socket::tokio::{Listener, Stream};
use interprocess::local_socket::{GenericFilePath, ListenerOptions};
use rustix::process::geteuid;
use tokio::net::UnixStream;

use crate::{BindError, Channel, RegisterError};

const SOCKET: &str = "registration.sock";

fn directory(channel: &Channel) -> PathBuf {
    match channel {
        // Only system accounts can create an entry here, on Linux and on macOS.
        Channel::Installed => PathBuf::from("/var/run/inari"),
        Channel::Private(name) => std::env::temp_dir().join(format!("inari-{name}")),
    }
}

/// Returns the owner of `directory`, if no other account can enter it.
fn exclusive_owner(directory: &Path) -> io::Result<Option<u32>> {
    let metadata = fs::symlink_metadata(directory)?;
    let exclusive = metadata.is_dir() && metadata.mode() & 0o077 == 0;
    Ok(exclusive.then_some(metadata.uid()))
}

pub(crate) fn listen(channel: &Channel) -> Result<Listener, BindError> {
    let directory = directory(channel);
    match DirBuilder::new()
        .mode(0o700)
        .create(&directory)
    {
        Err(error) if error.kind() != io::ErrorKind::AlreadyExists => return Err(error.into()),
        _ => {},
    }
    if exclusive_owner(&directory)? != Some(geteuid().as_raw()) {
        return Err(BindError::ExposedDirectory { path: directory });
    }
    let socket = directory.join(SOCKET);
    // A socket file outlives a crash. Only one that still answers is in use.
    if std::os::unix::net::UnixStream::connect(&socket).is_ok() {
        return Err(BindError::Occupied);
    }
    let listener = ListenerOptions::new()
        .name(socket.to_fs_name::<GenericFilePath>()?)
        .try_overwrite(true)
        .create_tokio()?;
    Ok(listener)
}

pub(crate) fn principal(stream: &Stream) -> io::Result<Principal> {
    let uid = stream
        .peer_creds()?
        .euid()
        .ok_or_else(|| io::Error::other("the system did not name the caller"))?;
    Principal::try_from(format!("uid:{uid}")).map_err(io::Error::other)
}

pub(crate) async fn connect(channel: &Channel) -> Result<UnixStream, RegisterError> {
    let directory = directory(channel);
    let owner = exclusive_owner(&directory)?;
    // Every account can create a directory in a shared temporary directory, so
    // a private channel must belong to the caller.
    let expected = match channel {
        Channel::Installed => owner,
        Channel::Private(_) => Some(geteuid().as_raw()),
    };
    let stream = UnixStream::connect(directory.join(SOCKET)).await?;
    let peer = stream.peer_cred()?.uid();
    if owner.is_none() || owner != expected || owner != Some(peer) {
        return Err(RegisterError::UntrustedAgent { owner: format!("uid:{peer}") });
    }
    Ok(stream)
}

#[cfg(test)]
mod tests {
    use std::os::unix::fs::PermissionsExt as _;

    use super::*;

    fn private(name: &str) -> (Channel, PathBuf) {
        let name = format!("{name}-{}", std::process::id());
        let channel = Channel::Private(name.parse().unwrap());
        let directory = directory(&channel);
        (channel, directory)
    }

    #[tokio::test]
    async fn an_exposed_directory_serves_nobody() {
        let (channel, directory) = private("exposed");
        fs::create_dir(&directory).unwrap();
        fs::set_permissions(&directory, fs::Permissions::from_mode(0o755)).unwrap();
        assert!(matches!(listen(&channel), Err(BindError::ExposedDirectory { .. })));

        let _squatter = tokio::net::UnixListener::bind(directory.join(SOCKET)).unwrap();
        assert!(matches!(connect(&channel).await, Err(RegisterError::UntrustedAgent { .. })));
        fs::remove_dir_all(directory).unwrap();
    }

    #[tokio::test]
    async fn replaces_a_stale_socket_but_not_a_live_one() {
        let (channel, directory) = private("stale");
        fs::create_dir(&directory).unwrap();
        fs::set_permissions(&directory, fs::Permissions::from_mode(0o700)).unwrap();
        drop(std::os::unix::net::UnixListener::bind(directory.join(SOCKET)).unwrap());

        let live = listen(&channel).unwrap();
        assert!(matches!(listen(&channel), Err(BindError::Occupied)));
        assert!(connect(&channel).await.is_ok());
        drop(live);
        fs::remove_dir_all(directory).unwrap();
    }
}
