//! The channel that registers a local administrator's key with the Agent.
//!
//! The operating system admits the caller, and the caller checks which account
//! owns the channel before it sends anything. The channel then carries one
//! request: register this key. Everything else runs over iroh with that key.
//!
//! Both ends live here because the owner of the channel, its access list, and
//! the check of that owner are one rule.

mod channel;
mod client;
mod frame;
mod listener;
#[cfg_attr(unix, path = "os/unix.rs")]
#[cfg_attr(windows, path = "os/windows.rs")]
mod os;

use std::net::Ipv4Addr;
use std::time::Duration;

use iroh::{EndpointAddr, EndpointId};
use serde::{Deserialize, Serialize};

pub use crate::channel::{Channel, ChannelName, InvalidChannelName};
pub use crate::client::{RegisterError, register};
pub use crate::listener::{Applicant, BindError, Listener};

/// How long one registration can take, on each side.
const DEADLINE: Duration = Duration::from_secs(2);

#[derive(Debug, Serialize, Deserialize)]
enum Request {
    RegisterKey { key: EndpointId },
}

/// Where the Agent waits for the registered key.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Registration {
    /// The transport identity of this start of the Agent.
    pub agent: EndpointId,
    /// Its port on the loopback address. The host is implied, so an Agent
    /// cannot send a Client to another machine.
    pub port: u16,
}

impl Registration {
    pub fn address(&self) -> EndpointAddr {
        EndpointAddr::new(self.agent).with_ip_addr((Ipv4Addr::LOCALHOST, self.port).into())
    }
}

/// Why the Agent did not register a key from a caller that it trusts.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Refusal {
    /// Too many registered keys have not connected yet.
    Busy,
}
