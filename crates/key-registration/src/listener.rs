use std::io;
use std::sync::Arc;
use std::time::Duration;

use contract::Principal;
use interprocess::local_socket::tokio::prelude::*;
use interprocess::local_socket::tokio::{Listener as LocalListener, Stream};
use iroh::EndpointId;
use tokio::task::JoinSet;
use tokio::time::{sleep, timeout};
use tracing::{debug, warn};

use crate::{Channel, DEADLINE, Refusal, Registration, Request, frame, os};

const MAX_EXCHANGES: usize = 8;
const MAX_ACCEPT_FAILURES: u32 = 10;
const ACCEPT_RETRY_DELAY: Duration = Duration::from_millis(100);

/// A caller that the operating system let through, and the key it asks for.
#[derive(Debug)]
pub struct Applicant {
    pub key: EndpointId,
    pub principal: Principal,
}

/// The Agent's end of a [`Channel`].
///
/// While it exists, no other process can open the same channel as a server.
#[derive(Debug)]
pub struct Listener(LocalListener);

impl Listener {
    pub fn bind(channel: &Channel) -> Result<Self, BindError> {
        os::listen(channel).map(Self)
    }

    /// Answers registrations, and calls `register` for each one.
    ///
    /// It returns only if the operating system stops accepting callers. Dropping
    /// the future ends the exchanges that are in progress.
    pub async fn serve<F>(self, register: F) -> io::Error
    where
        F: Fn(Applicant) -> Result<Registration, Refusal> + Send + Sync + 'static,
    {
        let register = Arc::new(register);
        let mut exchanges = JoinSet::new();
        let mut failures = 0;
        loop {
            while exchanges.try_join_next().is_some() {}
            if exchanges.len() >= MAX_EXCHANGES {
                exchanges.join_next().await;
            }
            match self.0.accept().await {
                Ok(stream) => {
                    failures = 0;
                    let register = Arc::clone(&register);
                    exchanges.spawn(async move { answer(stream, &*register).await });
                },
                // A caller that leaves early can fail one accept. A broken
                // listener fails all of them.
                Err(error) if failures < MAX_ACCEPT_FAILURES => {
                    failures += 1;
                    debug!(%error, "failed to accept a registration");
                    sleep(ACCEPT_RETRY_DELAY).await;
                },
                Err(error) => return error,
            }
        }
    }
}

async fn answer(
    mut stream: Stream,
    register: &impl Fn(Applicant) -> Result<Registration, Refusal>,
) {
    let exchange = async {
        let Request::RegisterKey { key } = frame::read(&mut stream).await?;
        // Windows can name the caller only after the server read from it.
        let principal = os::principal(&stream)?;
        frame::write(&mut stream, &register(Applicant { key, principal })).await
    };
    match timeout(DEADLINE, exchange).await {
        Ok(Ok(())) => {},
        Ok(Err(error)) => warn!(%error, "a registration failed"),
        Err(_) => warn!("a registration missed its deadline"),
    }
}

#[derive(Debug, thiserror::Error)]
pub enum BindError {
    /// Another process already serves this channel.
    #[error("another process already holds the registration channel")]
    Occupied,
    /// The directory of the socket is open to other accounts.
    #[error("`{path}` must be a directory that only the Agent account can enter")]
    ExposedDirectory { path: std::path::PathBuf },
    #[error("failed to open the registration channel")]
    Io(#[from] io::Error),
}
