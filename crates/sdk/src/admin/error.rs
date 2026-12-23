use std::error::Error;

use contract::LoopbackError;
use contract::admin::CloseCode;
use iroh::endpoint::{Connection, ConnectionError};
use irpc::rpc::ErrorCode;
use key_registration::RegisterError;

/// Why an administrative operation failed.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum AdminError {
    /// No Agent answered. It can be stopped, starting, or restarting.
    #[error("the Agent is unavailable")]
    Unavailable(#[source] Box<dyn Error + Send + Sync>),
    /// The Agent serves its maximum of administrators.
    #[error("the Agent has too many administrative connections")]
    Busy,
    /// The operating system does not let this account administer the Agent.
    #[error("this account cannot administer the Agent")]
    AccessDenied,
    /// Another account answers in the place of the Agent. The SDK sent it nothing.
    #[error("the Agent's registration channel belongs to `{owner}`")]
    UntrustedAgent { owner: String },
    /// The Agent did not know the key. It can restart between the registration
    /// and the connection.
    #[error("the Agent does not know this key")]
    NotRegistered,
    /// The Agent speaks another version of the administrative protocol.
    #[error("the Agent and this program use different protocol versions")]
    Incompatible,
}

/// The TLS alert `no_application_protocol`, as QUIC carries it.
const NO_COMMON_PROTOCOL: u64 = 0x100 + 120;

impl AdminError {
    /// Whether the same operation can succeed later without a change by the user.
    pub fn is_transient(&self) -> bool {
        match self {
            Self::Unavailable(_) | Self::Busy | Self::NotRegistered => true,
            Self::AccessDenied | Self::UntrustedAgent { .. } | Self::Incompatible => false,
        }
    }

    pub(super) fn from_connect(error: iroh::endpoint::ConnectError) -> Self {
        let mut source: Option<&(dyn Error + 'static)> = Some(&error);
        while let Some(cause) = source {
            if let Some(ConnectionError::ConnectionClosed(close)) = cause.downcast_ref()
                && u64::from(close.error_code) == NO_COMMON_PROTOCOL
            {
                return Self::Incompatible;
            }
            source = cause.source();
        }
        Self::Unavailable(error.into())
    }

    /// The Agent explains a refusal in the close code, so that comes before the
    /// error of the request that happened to be open.
    pub(super) fn from_request(connection: &Connection, error: irpc::Error) -> Self {
        if let Some(ConnectionError::ApplicationClosed(close)) = connection.close_reason() {
            match CloseCode::from_code(close.error_code) {
                Some(CloseCode::NotRegistered) => return Self::NotRegistered,
                Some(CloseCode::Busy) => return Self::Busy,
                Some(CloseCode::Stopping) | None => {},
            }
        }
        if error.remote_code() == Some(ErrorCode::RequestDecodeFailed) {
            return Self::Incompatible;
        }
        Self::Unavailable(error.into())
    }
}

impl From<RegisterError> for AdminError {
    fn from(error: RegisterError) -> Self {
        match error {
            RegisterError::Unavailable(source) => Self::Unavailable(source.into()),
            RegisterError::AccessDenied => Self::AccessDenied,
            RegisterError::UntrustedAgent { owner } => Self::UntrustedAgent { owner },
            RegisterError::Busy => Self::Busy,
        }
    }
}

impl From<LoopbackError> for AdminError {
    fn from(error: LoopbackError) -> Self {
        Self::Unavailable(error.into())
    }
}
