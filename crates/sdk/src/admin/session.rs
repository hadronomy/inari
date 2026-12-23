use std::time::Duration;

use contract::admin::{ALPN, AdminEvent, AdminRequest, GetReadiness, Readiness, Subscribe};
use contract::loopback_endpoint;
use iroh::endpoint::{Connection, EndpointClosed};
use iroh::{Endpoint, SecretKey};
use irpc::Client;
use irpc::channel::mpsc;
use key_registration::{Channel, register};
use tokio::sync::Mutex;
use tokio::time::timeout;

use super::AdminError;

const DEADLINE: Duration = Duration::from_secs(5);
const EVENT_BUFFER: usize = 16;

/// Owns the transport key and at most one live connection.
#[derive(Debug)]
pub(super) struct Session {
    channel: Channel,
    endpoint: Endpoint,
    /// The lock is held while dialing, so concurrent callers share one dial.
    connection: Mutex<Option<Connection>>,
}

impl Session {
    pub(super) async fn open(channel: Channel) -> Result<Self, AdminError> {
        let endpoint = loopback_endpoint(SecretKey::generate()).await?;
        let session = Self { channel, endpoint, connection: Mutex::new(None) };
        match session.connection().await {
            Ok(_) => Ok(session),
            Err(error) => {
                session.close().await;
                Err(error)
            },
        }
    }

    pub(super) async fn readiness(&self) -> Result<Readiness, AdminError> {
        read_readiness(&self.connection().await?).await
    }

    pub(super) async fn subscribe(&self) -> Result<mpsc::Receiver<AdminEvent>, AdminError> {
        let connection = self.connection().await?;
        request(&connection, client(&connection).server_streaming(Subscribe, EVENT_BUFFER)).await
    }

    pub(super) async fn close(&self) {
        self.endpoint.close().await;
    }

    /// Completes when `close` starts.
    pub(super) fn closed(&self) -> EndpointClosed {
        self.endpoint.closed()
    }

    async fn connection(&self) -> Result<Connection, AdminError> {
        let mut current = self.connection.lock().await;
        if let Some(connection) = &*current
            && connection.close_reason().is_none()
        {
            return Ok(connection.clone());
        }
        let connection = self.dial().await?;
        Ok(current.insert(connection).clone())
    }

    async fn dial(&self) -> Result<Connection, AdminError> {
        let registration = register(&self.channel, self.endpoint.id()).await?;
        let connection = timeout(
            DEADLINE,
            self.endpoint
                .connect(registration.address(), ALPN),
        )
        .await
        .map_err(|elapsed| AdminError::Unavailable(elapsed.into()))?
        .map_err(AdminError::from_connect)?;
        // The Agent admits a key after the handshake. An answer proves that it
        // did, so a caller never receives a connection that is about to close.
        read_readiness(&connection).await?;
        Ok(connection)
    }
}

fn client(connection: &Connection) -> Client<AdminRequest> {
    Client::boxed(connection.clone())
}

async fn read_readiness(connection: &Connection) -> Result<Readiness, AdminError> {
    request(connection, client(connection).rpc(GetReadiness)).await
}

async fn request<T>(
    connection: &Connection,
    response: impl Future<Output = irpc::Result<T>>,
) -> Result<T, AdminError> {
    timeout(DEADLINE, response)
        .await
        .map_err(|elapsed| AdminError::Unavailable(elapsed.into()))?
        .map_err(|error| AdminError::from_request(connection, error))
}
