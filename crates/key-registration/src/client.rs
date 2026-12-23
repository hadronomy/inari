use std::io;

use iroh::EndpointId;
use tokio::time::timeout;

use crate::{Channel, DEADLINE, Refusal, Registration, Request, frame, os};

/// Registers `key` with the Agent on `channel`.
///
/// The Agent then admits one connection from `key`, within a few seconds.
/// Dropping the future closes the channel. The Agent can have registered the
/// key by then, and forgets it if it never connects.
pub async fn register(channel: &Channel, key: EndpointId) -> Result<Registration, RegisterError> {
    let exchange = async {
        let mut stream = os::connect(channel).await?;
        frame::write(&mut stream, &Request::RegisterKey { key }).await?;
        let reply: Result<Registration, Refusal> = frame::read(&mut stream).await?;
        reply.map_err(|Refusal::Busy| RegisterError::Busy)
    };
    timeout(DEADLINE, exchange)
        .await
        .unwrap_or_else(|elapsed| Err(RegisterError::Unavailable(elapsed.into())))
}

#[derive(Debug, thiserror::Error)]
pub enum RegisterError {
    /// No Agent answered in time.
    #[error("the Agent did not answer on its registration channel")]
    Unavailable(#[source] io::Error),
    /// The operating system does not let this account administer the Agent.
    #[error("this account cannot administer the Agent")]
    AccessDenied,
    /// Another account owns the channel, so the peer is not the Agent. The
    /// client sent nothing.
    #[error("the registration channel belongs to `{owner}`, not to the Agent")]
    UntrustedAgent { owner: String },
    /// Too many registered keys have not connected yet.
    #[error("the Agent has too many registrations in progress")]
    Busy,
}

impl From<io::Error> for RegisterError {
    fn from(error: io::Error) -> Self {
        if error.kind() == io::ErrorKind::PermissionDenied {
            Self::AccessDenied
        } else {
            Self::Unavailable(error)
        }
    }
}
