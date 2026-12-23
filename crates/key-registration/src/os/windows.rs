//! A named pipe whose access list names the Agent and its administrators.

use std::ffi::c_void;
use std::fs::OpenOptions;
use std::io;
use std::os::windows::fs::OpenOptionsExt as _;
use std::os::windows::io::{
    AsHandle as _, AsRawHandle as _, BorrowedHandle, FromRawHandle as _, IntoRawHandle as _,
    OwnedHandle,
};
use std::path::PathBuf;
use std::ptr;
use std::time::Duration;

use contract::Principal;
use interprocess::local_socket::tokio::prelude::*;
use interprocess::local_socket::tokio::{Listener, Stream};
use interprocess::local_socket::{GenericFilePath, ListenerOptions};
use interprocess::os::windows::local_socket::ListenerOptionsExt as _;
use interprocess::os::windows::security_descriptor::SecurityDescriptor;
use tokio::net::windows::named_pipe::NamedPipeClient;
use tokio::time::sleep;
use widestring::{U16CStr, U16CString};
use windows_sys::Win32::Foundation::{ERROR_PIPE_BUSY, ERROR_SUCCESS, HANDLE, HLOCAL, LocalFree};
use windows_sys::Win32::Security::Authorization::{
    ConvertSidToStringSidW, GetSecurityInfo, SE_KERNEL_OBJECT,
};
use windows_sys::Win32::Security::{
    GetTokenInformation, OWNER_SECURITY_INFORMATION, PSID, RevertToSelf, TOKEN_QUERY, TOKEN_USER,
    TokenUser,
};
use windows_sys::Win32::Storage::FileSystem::{
    FILE_FLAG_OVERLAPPED, FILE_GENERIC_READ, FILE_WRITE_DATA, SECURITY_IDENTIFICATION,
};
use windows_sys::Win32::System::Pipes::ImpersonateNamedPipeClient;
use windows_sys::Win32::System::Threading::{
    GetCurrentProcess, GetCurrentThread, OpenProcessToken, OpenThreadToken,
};

use crate::{BindError, Channel, RegisterError};

/// The SID of `NT SERVICE\InariAgent`. Windows derives it from the service name.
const AGENT_SERVICE_SID: &str = "S-1-5-80-877785118-1935851403-3456091587-835801115-153585758";

/// `BUILTIN\Administrators`.
const ADMINISTRATORS_SID: &str = "S-1-5-32-544";

/// What a caller needs: read, write, and see the owner. `FILE_GENERIC_WRITE`
/// would also let it create instances of the pipe and answer other callers.
const CALLER_ACCESS: u32 = FILE_GENERIC_READ | FILE_WRITE_DATA;

const BUSY_RETRY_DELAY: Duration = Duration::from_millis(20);

fn path(channel: &Channel) -> PathBuf {
    match channel {
        Channel::Installed => PathBuf::from(r"\\.\pipe\Inari.Agent.Registration"),
        Channel::Private(name) => {
            PathBuf::from(format!(r"\\.\pipe\Inari.Agent.Registration.{name}"))
        },
    }
}

/// The account that must own the pipe. Without a restore privilege, a process
/// can give a pipe only an owner from its own token.
fn agent_sid(channel: &Channel) -> io::Result<String> {
    match channel {
        Channel::Installed => Ok(AGENT_SERVICE_SID.to_owned()),
        Channel::Private(_) => current_user(),
    }
}

/// The second entry is Administrators. A token without elevation holds it as
/// deny-only, so this entry admits only an elevated caller.
fn access_list(channel: &Channel, agent: &str) -> String {
    let administrators = match channel {
        Channel::Installed => format!("(A;;{CALLER_ACCESS:#x};;;{ADMINISTRATORS_SID})"),
        Channel::Private(_) => String::new(),
    };
    format!("O:{agent}G:{agent}D:P(A;;FA;;;{agent}){administrators}")
}

pub(crate) fn listen(channel: &Channel) -> Result<Listener, BindError> {
    let access = access_list(channel, &agent_sid(channel)?);
    let access = U16CString::from_str(access).map_err(io::Error::other)?;
    let listener = ListenerOptions::new()
        .name(path(channel).to_fs_name::<GenericFilePath>()?)
        .security_descriptor(SecurityDescriptor::deserialize(&access)?)
        .create_tokio();
    listener.map_err(|error| {
        // Windows reports a taken name as a denied first instance.
        if error.kind() == io::ErrorKind::PermissionDenied {
            BindError::Occupied
        } else {
            error.into()
        }
    })
}

pub(crate) async fn connect(channel: &Channel) -> Result<NamedPipeClient, RegisterError> {
    let mut options = OpenOptions::new();
    options
        .access_mode(CALLER_ACCESS)
        .custom_flags(FILE_FLAG_OVERLAPPED)
        // A false server can learn who called, but cannot act as the caller.
        .security_qos_flags(SECURITY_IDENTIFICATION);
    let pipe = loop {
        match options.open(path(channel)) {
            Err(error) if error.raw_os_error() == Some(ERROR_PIPE_BUSY.cast_signed()) => {
                sleep(BUSY_RETRY_DELAY).await;
            },
            result => break result?,
        }
    };
    let owner = owner(pipe.as_handle())?;
    if owner != agent_sid(channel)? {
        return Err(RegisterError::UntrustedAgent { owner });
    }
    // SAFETY: `into_raw_handle` gives up the only owner of this open, overlapped
    // pipe handle, and the client takes it over.
    let client = unsafe { NamedPipeClient::from_raw_handle(pipe.into_raw_handle()) }?;
    Ok(client)
}

/// Names the account at the other end of the pipe.
///
/// The impersonation starts and ends inside this synchronous call, so it can
/// never follow a task to another thread.
pub(crate) fn principal(stream: &Stream) -> io::Result<Principal> {
    let Stream::NamedPipe(pipe) = stream;
    let sid = {
        let _impersonation = Impersonation::begin(pipe.inner().as_handle())?;
        user(thread_token()?.as_handle())?
    };
    Principal::try_from(sid).map_err(io::Error::other)
}

struct Impersonation;

impl Impersonation {
    fn begin(pipe: BorrowedHandle<'_>) -> io::Result<Self> {
        // SAFETY: the borrow keeps the server end of the pipe open for the call.
        check(unsafe { ImpersonateNamedPipeClient(pipe.as_raw_handle()) })?;
        Ok(Self)
    }
}

impl Drop for Impersonation {
    fn drop(&mut self) {
        // SAFETY: the call takes no arguments and changes only this thread.
        if unsafe { RevertToSelf() } == 0 {
            // The thread would go on to run Agent tasks as the caller.
            std::process::abort();
        }
    }
}

fn thread_token() -> io::Result<OwnedHandle> {
    let mut token: HANDLE = ptr::null_mut();
    // `1` opens the token as the Agent. The caller's identity cannot, because
    // the client granted identification only.
    // SAFETY: the pseudo handle is always valid and `token` outlives the call.
    check(unsafe { OpenThreadToken(GetCurrentThread(), TOKEN_QUERY, 1, &mut token) })?;
    // SAFETY: the call succeeded, so `token` is an open handle that nobody owns.
    Ok(unsafe { OwnedHandle::from_raw_handle(token) })
}

fn current_user() -> io::Result<String> {
    let mut token: HANDLE = ptr::null_mut();
    // SAFETY: the pseudo handle is always valid and `token` outlives the call.
    check(unsafe { OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token) })?;
    // SAFETY: the call succeeded, so `token` is an open handle that nobody owns.
    user(unsafe { OwnedHandle::from_raw_handle(token) }.as_handle())
}

fn user(token: BorrowedHandle<'_>) -> io::Result<String> {
    // A TOKEN_USER takes 16 bytes and the longest SID takes 68. `u64` gives the
    // buffer the alignment of the pointer inside TOKEN_USER.
    let mut buffer = [0_u64; 16];
    let mut written = 0;
    // SAFETY: the buffer is writable for the length that the call receives.
    check(unsafe {
        GetTokenInformation(
            token.as_raw_handle(),
            TokenUser,
            buffer.as_mut_ptr().cast(),
            size_of_val(&buffer) as u32,
            &mut written,
        )
    })?;
    // SAFETY: the call succeeded, so the aligned buffer starts with a TOKEN_USER.
    let user = unsafe { &*buffer.as_ptr().cast::<TOKEN_USER>() };
    // SAFETY: the SID points into `buffer`, which is alive until the return.
    unsafe { sid_string(user.User.Sid) }
}

fn owner(object: BorrowedHandle<'_>) -> io::Result<String> {
    let mut owner: PSID = ptr::null_mut();
    let mut descriptor = ptr::null_mut();
    // SAFETY: the handle is open with READ_CONTROL, both out pointers outlive the
    // call, and null skips the parts that the call does not read.
    let status = unsafe {
        GetSecurityInfo(
            object.as_raw_handle(),
            SE_KERNEL_OBJECT,
            OWNER_SECURITY_INFORMATION,
            &mut owner,
            ptr::null_mut(),
            ptr::null_mut(),
            ptr::null_mut(),
            &mut descriptor,
        )
    };
    if status != ERROR_SUCCESS {
        return Err(io::Error::from_raw_os_error(status.cast_signed()));
    }
    let _descriptor = LocalMemory(descriptor);
    // SAFETY: the SID points into the descriptor, which the guard keeps alive.
    unsafe { sid_string(owner) }
}

/// # Safety
///
/// `sid` must point to a valid SID.
unsafe fn sid_string(sid: PSID) -> io::Result<String> {
    let mut text = ptr::null_mut();
    // SAFETY: the caller guarantees the SID and `text` outlives the call.
    check(unsafe { ConvertSidToStringSidW(sid, &mut text) })?;
    let _text = LocalMemory(text.cast());
    // SAFETY: the call succeeded, so `text` is a terminated string that the guard
    // keeps alive.
    Ok(unsafe { U16CStr::from_ptr_str(text) }.to_string_lossy())
}

/// Memory that Windows allocated for the Agent to free.
struct LocalMemory(*mut c_void);

impl Drop for LocalMemory {
    fn drop(&mut self) {
        // SAFETY: Windows returned this pointer from LocalAlloc, and the guard is
        // its only owner.
        unsafe { LocalFree(self.0 as HLOCAL) };
    }
}

fn check(result: i32) -> io::Result<()> {
    if result == 0 { Err(io::Error::last_os_error()) } else { Ok(()) }
}

#[cfg(test)]
mod tests {
    use sha1::{Digest as _, Sha1};
    use tokio::net::windows::named_pipe::ServerOptions;

    use super::*;

    fn private(name: &str) -> Channel {
        Channel::Private(
            format!("{name}-{}", std::process::id())
                .parse()
                .unwrap(),
        )
    }

    #[test]
    fn the_service_sid_belongs_to_the_service_name() {
        let name: Vec<u8> = "INARIAGENT"
            .encode_utf16()
            .flat_map(u16::to_le_bytes)
            .collect();
        let parts: Vec<String> = Sha1::digest(name)
            .as_chunks()
            .0
            .iter()
            .map(|part| u32::from_le_bytes(*part).to_string())
            .collect();
        assert_eq!(AGENT_SERVICE_SID, format!("S-1-5-80-{}", parts.join("-")));
    }

    #[test]
    fn administrators_cannot_create_instances_of_the_pipe() {
        const FILE_CREATE_PIPE_INSTANCE: u32 = 0x4;
        assert_eq!(CALLER_ACCESS & FILE_CREATE_PIPE_INSTANCE, 0);
        assert_eq!(
            access_list(&Channel::Installed, "AGENT"),
            "O:AGENTG:AGENTD:P(A;;FA;;;AGENT)(A;;0x12008b;;;S-1-5-32-544)"
        );
    }

    #[tokio::test]
    async fn only_the_first_server_gets_the_name() {
        let channel = private("first");
        let _first = listen(&channel).unwrap();
        assert!(matches!(listen(&channel), Err(BindError::Occupied)));
    }

    #[tokio::test]
    async fn stops_before_it_talks_to_a_pipe_of_another_owner() {
        // This process has no InariAgent service SID, so its pipe has the wrong
        // owner for the installed channel.
        let _squatter = ServerOptions::new()
            .first_pipe_instance(true)
            .create(path(&Channel::Installed))
            .unwrap();
        assert!(matches!(
            connect(&Channel::Installed).await,
            Err(RegisterError::UntrustedAgent { .. })
        ));
    }
}
