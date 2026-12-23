use std::sync::Arc;
use std::time::Duration;

use contract::Principal;
use contract::admin::{AdminEvent, Readiness};
use irpc::channel::mpsc as remote;
use tokio::sync::mpsc;
use tokio::time::sleep;
use tokio_util::task::AbortOnDropHandle;
use tracing::debug;

use super::AdminError;
use super::session::Session;

const BUFFER: usize = 16;
const FIRST_RETRY: Duration = Duration::from_millis(100);
const LAST_RETRY: Duration = Duration::from_secs(2);

/// What happened on the Agent, or to the connection.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Event {
    /// The readiness now. It is the first event, and it follows each gap.
    Readiness(Readiness),
    /// An Agent Administrator opened a connection.
    AdministratorConnected { principal: Principal },
    /// The connection is lost. The SDK reconnects until it succeeds.
    Disconnected,
    /// Events are missing. The count is unknown after a reconnect.
    Gap { missed: Option<u64> },
}

impl From<AdminEvent> for Event {
    fn from(event: AdminEvent) -> Self {
        match event {
            AdminEvent::Readiness(readiness) => Self::Readiness(readiness),
            AdminEvent::AdministratorConnected { principal } => {
                Self::AdministratorConnected { principal }
            },
            AdminEvent::Gap { missed } => Self::Gap { missed: Some(missed) },
        }
    }
}

/// A subscription that outlives connections and Agent restarts.
#[derive(Debug)]
pub struct Events {
    receiver: mpsc::Receiver<Result<Event, AdminError>>,
    _driver: AbortOnDropHandle<()>,
}

impl Events {
    pub(super) async fn start(session: Arc<Session>) -> Result<Self, AdminError> {
        let stream = session.subscribe().await?;
        let (sender, receiver) = mpsc::channel(BUFFER);
        let driver = tokio::spawn(async move {
            // A closed session looks like a lost connection, so without this limit
            // the driver would reconnect forever. The only error is a caller that
            // dropped the receiver.
            let _ = session
                .closed()
                .run_until(drive(&session, stream, &sender))
                .await;
        });
        Ok(Self { receiver, _driver: AbortOnDropHandle::new(driver) })
    }

    /// Waits for the next event.
    ///
    /// An error is final, because it needs a change by the user. The stream
    /// returns `None` after an error, and after [`Agent::close`](super::Agent::close).
    /// Dropping the future loses no event.
    pub async fn next(&mut self) -> Option<Result<Event, AdminError>> {
        self.receiver.recv().await
    }
}

type Sender = mpsc::Sender<Result<Event, AdminError>>;
type Closed = mpsc::error::SendError<Result<Event, AdminError>>;

async fn drive(
    session: &Session,
    mut stream: remote::Receiver<AdminEvent>,
    events: &Sender,
) -> Result<(), Closed> {
    loop {
        // A full buffer stops this loop from reading. The Agent then drops events
        // and reports them as a gap, so a slow caller costs no memory.
        while let Ok(Some(event)) = stream.recv().await {
            events.send(Ok(event.into())).await?;
        }
        events
            .send(Ok(Event::Disconnected))
            .await?;
        stream = match resubscribe(session).await {
            Ok(stream) => stream,
            Err(error) => return events.send(Err(error)).await,
        };
        events
            .send(Ok(Event::Gap { missed: None }))
            .await?;
    }
}

async fn resubscribe(session: &Session) -> Result<remote::Receiver<AdminEvent>, AdminError> {
    let mut delay = FIRST_RETRY;
    loop {
        sleep(delay).await;
        match session.subscribe().await {
            Err(error) if error.is_transient() => debug!(%error, "failed to reconnect"),
            result => return result,
        }
        delay = (delay * 2).min(LAST_RETRY);
    }
}
