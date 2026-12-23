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
    /// Every event is published under this lock. A subscriber that joins the
    /// stream under it gets a readiness and a position that belong together.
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
        self.publish(&readiness, AdminEvent::Readiness(readiness.clone()));
    }

    pub(super) fn administrator_connected(&self, principal: Principal) {
        self.publish(&self.lock(), AdminEvent::AdministratorConnected { principal });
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
        let (readiness, mut events) = self.join(&self.lock());
        subscriber
            .send(AdminEvent::Readiness(readiness))
            .await?;
        loop {
            match events.recv().await {
                Ok(event) => subscriber.send(event).await?,
                Err(RecvError::Lagged(dropped)) => {
                    let (missed, readiness) = {
                        let current = self.lock();
                        // The events that are still queued are older than the
                        // readiness that follows the gap, so they count as missed.
                        let missed = dropped + events.len() as u64;
                        let (readiness, joined) = self.join(&current);
                        events = joined;
                        (missed, readiness)
                    };
                    // The new position is taken before these sends, because they
                    // can block for as long as the subscriber does not read.
                    subscriber
                        .send(AdminEvent::Gap { missed })
                        .await?;
                    subscriber
                        .send(AdminEvent::Readiness(readiness))
                        .await?;
                },
                Err(RecvError::Closed) => return Ok(()),
            }
        }
    }

    fn join(
        &self,
        current: &MutexGuard<'_, Readiness>,
    ) -> (Readiness, broadcast::Receiver<AdminEvent>) {
        (Readiness::clone(current), self.sender.subscribe())
    }

    fn publish(&self, _current: &MutexGuard<'_, Readiness>, event: AdminEvent) {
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
    use std::time::Duration;

    use contract::BootId;
    use tokio::task::JoinHandle;
    use tokio::time::timeout;

    use super::*;

    /// More events than the ring holds, so a subscriber that does not read lags.
    const BURST: u64 = CAPACITY as u64 + 100;

    fn events() -> Arc<Events> {
        Arc::new(Events::new(Readiness {
            state: ReadinessState::Ready,
            boot: BootId::from_random([7; 16]),
            version: "1.0.0".to_owned(),
        }))
    }

    /// Joins with room for one event, so the next send waits for the reader.
    async fn subscribe(events: &Arc<Events>) -> (mpsc::Receiver<AdminEvent>, JoinHandle<()>) {
        let (sender, mut receiver) = mpsc::channel(1);
        let stream = tokio::spawn({
            let events = Arc::clone(events);
            async move { events.stream(sender).await }
        });
        assert_eq!(receiver.recv().await.unwrap(), Some(AdminEvent::Readiness(events.readiness())));
        (receiver, stream)
    }

    async fn publish_burst(events: &Events) {
        let principal: Principal = "uid:0".to_owned().try_into().unwrap();
        for _ in 0..BURST {
            events.administrator_connected(principal.clone());
            tokio::task::yield_now().await;
        }
    }

    #[tokio::test]
    async fn a_slow_subscriber_gets_a_count_and_a_fresh_readiness() {
        let events = events();
        let (mut receiver, stream) = subscribe(&events).await;
        // The first event waits in the channel and the second in the blocked send.
        // The rest pass through the ring.
        publish_burst(&events).await;

        let mut received = 0;
        let missed = loop {
            match receiver.recv().await.unwrap().unwrap() {
                AdminEvent::AdministratorConnected { .. } => received += 1,
                AdminEvent::Gap { missed } => break missed,
                AdminEvent::Readiness(readiness) => panic!("{readiness:?} before the gap"),
            }
        };
        assert_eq!(received + missed, BURST);
        assert_eq!(receiver.recv().await.unwrap(), Some(AdminEvent::Readiness(events.readiness())));

        drop(receiver);
        stream.await.unwrap();
    }

    #[tokio::test]
    async fn events_behind_a_blocked_gap_are_counted() {
        let events = events();
        let (mut receiver, stream) = subscribe(&events).await;
        publish_burst(&events).await;
        // One read moves the second event into the channel, and the gap blocks
        // behind it while the next burst arrives.
        assert!(matches!(
            receiver.recv().await.unwrap(),
            Some(AdminEvent::AdministratorConnected { .. })
        ));
        publish_burst(&events).await;

        let mut accounted = 1;
        timeout(Duration::from_secs(5), async {
            while accounted < 2 * BURST {
                match receiver.recv().await.unwrap().unwrap() {
                    AdminEvent::AdministratorConnected { .. } => accounted += 1,
                    AdminEvent::Gap { missed } => accounted += missed,
                    AdminEvent::Readiness(_) => {},
                }
            }
        })
        .await
        .expect("every event is received or counted");
        assert_eq!(accounted, 2 * BURST);

        drop(receiver);
        stream.await.unwrap();
    }
}
