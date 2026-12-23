//! The administrative protocol: readiness and events for an Agent Administrator.
//!
//! It runs on a loopback endpoint that admits only keys from Key Registration.

use std::fmt;

use iroh::endpoint::VarInt;
use irpc::channel::{mpsc, oneshot};
use irpc::rpc_requests;
use serde::{Deserialize, Serialize};

use crate::{BootId, Principal};

/// The administrative protocol at Contract Major 1.
pub const ALPN: &[u8] = b"inari/admin/1";

/// Why the Agent closed an administrative connection.
///
/// irpc owns the codes below 16, so these start far above them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u32)]
pub enum CloseCode {
    /// Key Registration did not announce this key, or the key was already used.
    NotRegistered = 0x1000,
    /// The Agent holds its maximum of administrative connections.
    Busy = 0x1001,
    /// The Agent is stopping.
    Stopping = 0x1002,
}

impl CloseCode {
    pub fn from_code(code: VarInt) -> Option<Self> {
        [Self::NotRegistered, Self::Busy, Self::Stopping]
            .into_iter()
            .find(|known| VarInt::from(*known) == code)
    }
}

impl From<CloseCode> for VarInt {
    fn from(code: CloseCode) -> Self {
        Self::from_u32(code as u32)
    }
}

#[rpc_requests(message = AdminMessage)]
#[derive(Debug, Serialize, Deserialize)]
pub enum AdminRequest {
    /// Reads the readiness once.
    #[rpc(tx = oneshot::Sender<Readiness>)]
    Readiness(GetReadiness),
    /// Streams events. The first item is always [`AdminEvent::Readiness`].
    #[rpc(tx = mpsc::Sender<AdminEvent>)]
    Subscribe(Subscribe),
}

#[derive(Debug, Serialize, Deserialize)]
pub struct GetReadiness;

#[derive(Debug, Serialize, Deserialize)]
pub struct Subscribe;

/// What the Agent can do now, and which start of the Agent says so.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Readiness {
    pub state: ReadinessState,
    pub boot: BootId,
    /// The release version of the Agent.
    pub version: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ReadinessState {
    /// The Agent runs but does not accept work yet.
    Starting,
    Ready,
}

impl fmt::Display for ReadinessState {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::Starting => "starting",
            Self::Ready => "ready",
        })
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum AdminEvent {
    /// The readiness at this point in the stream.
    Readiness(Readiness),
    /// An Agent Administrator opened a connection.
    AdministratorConnected { principal: Principal },
    /// The subscriber was too slow, so the Agent dropped `missed` events. An
    /// [`AdminEvent::Readiness`] follows.
    Gap { missed: u64 },
}
