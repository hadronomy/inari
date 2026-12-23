//! One bounded stream of administrative events for every subscriber.

use std::sync::{Mutex, MutexGuard, PoisonError};

use contract::Principal;
use contract::admin::{AdminEvent, Readiness, ReadinessState};
use irpc::channel::{SendError, mpsc};
use tokio::sync::broadcast::{self, error::RecvError};

/// Events that wait for the slowest subscriber. All subscribers share them.
const CAPACITY: usize = 256;

#[derive(Debug)]
pub(super) struct Events {
    /// The lock orders each change with its event, so a subscriber that reads the
    /// readiness and joins the stream under it misses nothing in between.
    readiness: Mutex<Readiness>,
    sender: broadcast::Sender<AdminEvent>,
}

impl Events {
    pub(super) fn new(readiness: Readiness) -> Self {
        Self { readiness: Mutex::new(readiness), sender: broadcast::Sender::new(CAPACITY) }
    }

    pub(super) fn readiness(&self) -> Readiness {
        self.lock().clone()
    }

    pub(super) fn set_state(&self, state: ReadinessState) {
        let mut readiness = self.lock();
        readiness.state = state;
        self.publish(AdminEvent::Readiness(readiness.clone()));
    }

    pub(super) fn administrator_connected(&self, principal: Principal) {
        self.publish(AdminEvent::AdministratorConnected { principal });
    }

    /// Sends events until the subscriber leaves.
    pub(super) async fn stream(&self, subscriber: mpsc::Sender<AdminEvent>) {
        // Both ends of this loop are a subscriber that left.
        let _ = tokio::select! {
            result = self.forward(&subscriber) => result,
            () = subscriber.closed() => Ok(()),
        };
    }

    async fn forward(&self, subscriber: &mpsc::Sender<AdminEvent>) -> Result<(), SendError> {
        let mut events = self.join(subscriber).await?;
        loop {
            match events.recv().await {
                Ok(event) => subscriber.send(event).await?,
                Err(RecvError::Lagged(dropped)) => {
                    // The events that are still queued are older than the
                    // readiness that follows the gap, so they count as missed.
                    let missed = dropped + events.len() as u64;
                    subscriber
                        .send(AdminEvent::Gap { missed })
                        .await?;
                    events = self.join(subscriber).await?;
                },
                Err(RecvError::Closed) => return Ok(()),
            }
        }
    }

    async fn join(
        &self,
        subscriber: &mpsc::Sender<AdminEvent>,
    ) -> Result<broadcast::Receiver<AdminEvent>, SendError> {
        let (readiness, events) = {
            let readiness = self.lock();
            (readiness.clone(), self.sender.subscribe())
        };
        subscriber
            .send(AdminEvent::Readiness(readiness))
            .await?;
        Ok(events)
    }

    fn publish(&self, event: AdminEvent) {
        // It fails only when nobody subscribes.
        let _ = self.sender.send(event);
    }

    fn lock(&self) -> MutexGuard<'_, Readiness> {
        // Every change is one assignment, so a panic cannot leave it half done.
        self.readiness
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use contract::BootId;

    use super::*;

    fn events() -> Arc<Events> {
        Arc::new(Events::new(Readiness {
            state: ReadinessState::Ready,
            boot: BootId::from_random([7; 16]),
            version: "1.0.0".to_owned(),
        }))
    }

    #[tokio::test]
    async fn a_slow_subscriber_gets_a_count_and_a_fresh_readiness() {
        let events = events();
        let (sender, mut receiver) = mpsc::channel(1);
        let stream = tokio::spawn({
            let events = Arc::clone(&events);
            async move { events.stream(sender).await }
        });
        assert_eq!(receiver.recv().await.unwrap(), Some(AdminEvent::Readiness(events.readiness())));

        // The first event waits in the channel and the second in the blocked send.
        // The rest pass through the ring.
        let published = CAPACITY as u64 + 100;
        let principal: Principal = "uid:0".to_owned().try_into().unwrap();
        for _ in 0..published {
            events.administrator_connected(principal.clone());
            tokio::task::yield_now().await;
        }

        let mut received = 0;
        let missed = loop {
            match receiver.recv().await.unwrap().unwrap() {
                AdminEvent::AdministratorConnected { .. } => received += 1,
                AdminEvent::Gap { missed } => break missed,
                AdminEvent::Readiness(readiness) => panic!("{readiness:?} before the gap"),
            }
        };
        assert_eq!(received + missed, published);
        assert_eq!(receiver.recv().await.unwrap(), Some(AdminEvent::Readiness(events.readiness())));

        drop(receiver);
        stream.await.unwrap();
    }
}
