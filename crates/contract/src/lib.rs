//! The wire contract between the Agent and its Clients.
//!
//! Each protocol has one ALPN, and the last segment of the ALPN is its Contract
//! Major. Inside one major, add request variants only at the end of an enum.
//! postcard writes positions instead of names, so any other change to a wire
//! type breaks the peers that already speak that major. The fixtures in
//! `tests/wire.rs` fail on such a change.

pub mod admin;
mod boot;
mod principal;
mod transport;

pub use crate::boot::BootId;
pub use crate::principal::{InvalidPrincipal, Principal};
pub use crate::transport::{LoopbackError, loopback_endpoint};
