//! Serves the administrative protocol to admitted keys.

use std::sync::Arc;
use std::time::Instant;

use contract::admin::{AdminMessage, AdminRequest, CloseCode};
use iroh::endpoint::Connection;
use iroh::protocol::{AcceptError, ProtocolHandler};
use irpc::WithChannels;
use irpc::rpc::{ReadRequestError, read_request};
use tokio::sync::Semaphore;
use tokio::task::JoinSet;
use tokio_util::sync::CancellationToken;
use tracing::{debug, info, warn};

use super::admission::Admissions;
use super::events::Events;

const MAX_CONNECTIONS: usize = 16;

#[derive(Debug)]
pub(super) struct Administration {
    admissions: Arc<Admissions>,
    events: Arc<Events>,
    slots: Semaphore,
    stopping: CancellationToken,
}

impl Administration {
    pub(super) fn new(admissions: Arc<Admissions>, events: Arc<Events>) -> Self {
        Self {
            admissions,
            events,
            slots: Semaphore::new(MAX_CONNECTIONS),
            stopping: CancellationToken::new(),
        }
    }

    /// Answers requests until the Client leaves. Dropping the future ends the
    /// subscriptions of the connection.
    async fn serve(&self, connection: &Connection) -> Result<(), ReadRequestError> {
        let mut subscriptions = JoinSet::new();
        loop {
            let request = match read_request::<AdminRequest>(connection).await {
                Ok(Some(request)) => request,
                Ok(None) => return Ok(()),
                // irpc told the Client which request failed. The others on this
                // connection are still good.
                Err(
                    error @ (ReadRequestError::DecodeFailed { .. }
                    | ReadRequestError::Malformed { .. }
                    | ReadRequestError::MaxSizeExceeded { .. }),
                ) => {
                    warn!(%error, "refused a bad request");
                    continue;
                },
                Err(error) => return Err(error),
            };
            while subscriptions.try_join_next().is_some() {}
            match request {
                AdminMessage::Readiness(WithChannels { tx, .. }) => {
                    // It fails only when the Client stopped waiting.
                    let _ = tx.send(self.events.readiness()).await;
                },
                AdminMessage::Subscribe(WithChannels { tx, .. }) => {
                    let events = Arc::clone(&self.events);
                    subscriptions.spawn(async move { events.stream(tx).await });
                },
            }
        }
    }
}

impl ProtocolHandler for Administration {
    async fn accept(&self, connection: Connection) -> Result<(), AcceptError> {
        // Any process on this host can reach the endpoint. This is the only gate,
        // and nothing reads a request before it.
        let key = connection.remote_id();
        let Some(principal) = self
            .admissions
            .admit(key, Instant::now())
        else {
            warn!(key = %key.fmt_short(), "refused a key that is not registered");
            close(&connection, CloseCode::NotRegistered);
            return Ok(());
        };
        let Ok(_slot) = self.slots.try_acquire() else {
            warn!(%principal, "refused a connection above the maximum");
            close(&connection, CloseCode::Busy);
            return Ok(());
        };
        info!(%principal, "an administrator connected");
        self.events
            .administrator_connected(principal);

        tokio::select! {
            () = self.stopping.cancelled() => close(&connection, CloseCode::Stopping),
            result = self.serve(&connection) => {
                if let Err(error) = result {
                    debug!(%error, "lost an administrative connection");
                }
            },
        }
        Ok(())
    }

    async fn shutdown(&self) {
        self.stopping.cancel();
        // The router aborts the handlers after this call. Holding every slot
        // proves that each one already sent its close code.
        let _ = self
            .slots
            .acquire_many(MAX_CONNECTIONS as u32)
            .await;
    }
}

fn close(connection: &Connection, code: CloseCode) {
    connection.close(code.into(), b"");
}
