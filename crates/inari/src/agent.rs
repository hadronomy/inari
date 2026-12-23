//! The Agent runtime: the composition root of everything that the service runs.

mod administration;
mod admission;
mod events;
#[cfg(test)]
mod tests;

use std::io;
use std::sync::Arc;
use std::time::Instant;

use contract::admin::{ALPN, Readiness, ReadinessState};
use contract::{BootId, LoopbackError, loopback_endpoint};
use iroh::SecretKey;
use iroh::protocol::Router;
use key_registration::{BindError, Channel, Listener, Registration};
use tokio_util::task::AbortOnDropHandle;
use tracing::info;

use self::administration::Administration;
use self::admission::Admissions;
use self::events::Events;

/// A running Agent. Dropping it stops the Agent without a goodbye to its Clients.
#[derive(Debug)]
pub(crate) struct Agent {
    router: Router,
    registrations: AbortOnDropHandle<io::Error>,
}

impl Agent {
    /// Starts the Agent, and returns when it is ready.
    pub(crate) async fn start(channel: &Channel) -> Result<Self, AgentError> {
        // The channel comes first, because its name shows whether another Agent
        // already runs.
        let listener = Listener::bind(channel)?;
        // Clients learn this key through the channel, so each start has its own.
        let endpoint = loopback_endpoint(SecretKey::generate()).await?;
        let port = endpoint
            .bound_sockets()
            .first()
            .ok_or(AgentError::NoSocket)?
            .port();
        let registration = Registration { agent: endpoint.id(), port };

        let boot = boot_id()?;
        let version = env!("CARGO_PKG_VERSION").to_owned();
        let events =
            Arc::new(Events::new(Readiness { state: ReadinessState::Starting, boot, version }));
        let admissions = Arc::new(Admissions::default());
        let administration = Administration::new(Arc::clone(&admissions), Arc::clone(&events));
        let router = Router::builder(endpoint)
            .accept(ALPN, administration)
            .spawn();
        let registrations = tokio::spawn(listener.serve(move |applicant| {
            admissions
                .register(applicant, Instant::now())
                .map(|()| registration)
        }));

        events.set_state(ReadinessState::Ready);
        info!(%boot, port, "the Agent is ready");
        Ok(Self { router, registrations: AbortOnDropHandle::new(registrations) })
    }

    /// Runs until `shutdown` completes, then closes every connection.
    pub(crate) async fn run(
        mut self,
        shutdown: impl Future<Output = ()>,
    ) -> Result<(), AgentError> {
        let result = tokio::select! {
            () = shutdown => Ok(()),
            // An Agent that no administrator can reach has to restart.
            stopped = &mut self.registrations => {
                Err(AgentError::Registration(stopped.unwrap_or_else(io::Error::other)))
            },
        };
        // This only reports a panic of a handler, and the panic hook already did.
        let _ = self.router.shutdown().await;
        result
    }
}

fn boot_id() -> Result<BootId, AgentError> {
    let mut bytes = [0; 16];
    getrandom::fill(&mut bytes)?;
    Ok(BootId::from_random(bytes))
}

#[derive(Debug, thiserror::Error)]
pub(crate) enum AgentError {
    #[error("failed to open the registration channel")]
    Channel(#[from] BindError),
    #[error("failed to open the administrative endpoint")]
    Endpoint(#[from] LoopbackError),
    #[error("the administrative endpoint has no socket")]
    NoSocket,
    #[error("failed to draw a boot identity")]
    Random(#[from] getrandom::Error),
    #[error("the registration channel stopped")]
    Registration(#[source] io::Error),
}
