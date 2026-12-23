//! Administers the Agent on this host.
//!
//! ```no_run
//! use sdk::admin::{self, AdminError, Channel, Event};
//!
//! # async fn example() -> Result<(), AdminError> {
//! let agent = admin::connect(&Channel::Installed).await?;
//! println!("{}", agent.readiness().await?.version);
//!
//! let mut events = agent.subscribe().await?;
//! while let Some(event) = events.next().await {
//!     match event? {
//!         Event::Readiness(readiness) => println!("{}", readiness.state),
//!         Event::AdministratorConnected { principal } => println!("{principal}"),
//!         Event::Disconnected => println!("reconnecting"),
//!         // The next event is a fresh readiness.
//!         Event::Gap { .. } => {},
//!     }
//! }
//! # Ok(())
//! # }
//! ```

mod error;
mod events;
mod session;

use std::sync::Arc;

pub use contract::admin::{Readiness, ReadinessState};
pub use contract::{BootId, Principal};
pub use key_registration::{Channel, ChannelName, InvalidChannelName};

pub use self::error::AdminError;
pub use self::events::{Event, Events};
use self::session::Session;

/// Connects to the Agent on `channel` as an Agent Administrator.
///
/// The operating system decides whether the caller is one. On the installed
/// channel that is an elevated administrator on Windows, and root on Unix.
///
/// The connection uses a key that exists only in this process, and the SDK
/// registers it again each time it reconnects.
pub async fn connect(channel: &Channel) -> Result<Agent, AdminError> {
    let session = Session::open(channel.clone()).await?;
    Ok(Agent { session: Arc::new(session) })
}

/// An administrative connection to one Agent.
#[derive(Debug)]
pub struct Agent {
    session: Arc<Session>,
}

impl Agent {
    /// Reads what the Agent can do now.
    ///
    /// A lost connection costs one reconnect. If that fails too, the error says
    /// why, and a later call tries again.
    pub async fn readiness(&self) -> Result<Readiness, AdminError> {
        match self.session.readiness().await {
            Err(error) if error.is_transient() => self.session.readiness().await,
            result => result,
        }
    }

    /// Follows the Agent across lost connections and restarts.
    pub async fn subscribe(&self) -> Result<Events, AdminError> {
        Events::start(Arc::clone(&self.session)).await
    }

    /// Tells the Agent that this Client left, and ends its subscriptions.
    ///
    /// Without it, the Agent keeps the connection open until it times out.
    pub async fn close(self) {
        self.session.close().await;
    }
}
