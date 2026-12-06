use std::{
    sync::{Arc, Mutex},
    time::Duration,
};

use inari_agent_client::{
    AgentClient, AgentClientError, AgentClientOptions, AgentClientResult, AgentConnection,
    AgentEvent, Device, DeviceId, EnrollmentPreview, IdentityStore, InvitationLink, Job,
    LocalAgentService, LocalIdentityStore, PairingDecision, PairingRequest, PairingRequestId,
    PrintJob, ServiceControlResult, ServiceState, SetupSnapshot,
};
#[cfg(windows)]
use tokio::io::AsyncReadExt as _;
use tokio::{
    runtime::Runtime,
    sync::{broadcast, mpsc, oneshot, watch},
    task::JoinSet,
    time,
};
use tokio_util::sync::CancellationToken;

pub struct SetupResult {
    pub agent_endpoint: Option<String>,
    pub snapshot: SetupSnapshot,
    pub diagnostic: Option<String>,
    pub identity_retry_available: bool,
}

#[derive(Clone)]
pub enum AgentRuntimeUpdate {
    Connection(AgentConnection),
    PrintJobs(Arc<[PrintJob]>),
    Event(AgentEvent),
    #[cfg(windows)]
    Activation(Option<String>),
}

#[derive(Clone, Debug)]
enum AgentRuntimeEvent {
    Event(AgentEvent),
    #[cfg(windows)]
    Activation(Option<String>),
}

pub(crate) struct AgentRuntimeSubscription {
    connection: watch::Receiver<AgentConnection>,
    events: broadcast::Receiver<AgentRuntimeEvent>,
    initial_connection_pending: bool,
    print_jobs: watch::Receiver<Arc<[PrintJob]>>,
    initial_print_jobs_pending: bool,
}

impl AgentRuntimeSubscription {
    pub(crate) async fn recv(&mut self) -> Result<AgentRuntimeUpdate, broadcast::error::RecvError> {
        if std::mem::take(&mut self.initial_connection_pending) {
            return Ok(AgentRuntimeUpdate::Connection(*self.connection.borrow_and_update()));
        }
        if std::mem::take(&mut self.initial_print_jobs_pending) {
            return Ok(AgentRuntimeUpdate::PrintJobs(
                self.print_jobs
                    .borrow_and_update()
                    .clone(),
            ));
        }

        tokio::select! {
            biased;
            changed = self.connection.changed() => {
                changed.map_err(|_| broadcast::error::RecvError::Closed)?;
                Ok(AgentRuntimeUpdate::Connection(*self.connection.borrow_and_update()))
            }
            changed = self.print_jobs.changed() => {
                changed.map_err(|_| broadcast::error::RecvError::Closed)?;
                Ok(AgentRuntimeUpdate::PrintJobs(self.print_jobs.borrow_and_update().clone()))
            }
            event = self.events.recv() => {
                Ok(match event? {
                    AgentRuntimeEvent::Event(event) => AgentRuntimeUpdate::Event(event),
                    #[cfg(windows)]
                    AgentRuntimeEvent::Activation(invitation) => AgentRuntimeUpdate::Activation(invitation),
                })
            }
        }
    }
}

pub struct AgentRuntime {
    runtime: Mutex<Option<Runtime>>,
    tasks: Mutex<Option<JoinSet<()>>>,
    client: Arc<AgentClient>,
    service: LocalAgentService,
    cancellation: CancellationToken,
    connection: watch::Sender<AgentConnection>,
    print_jobs: watch::Sender<Arc<[PrintJob]>>,
    updates: broadcast::Sender<AgentRuntimeEvent>,
}

impl AgentRuntime {
    pub fn start() -> anyhow::Result<Arc<Self>> {
        let runtime = Self::with_identity_store(LocalIdentityStore)?;
        runtime.start_event_supervisor();
        runtime.start_activation_server();
        Ok(runtime)
    }

    pub(crate) fn with_identity_store(
        identity_store: impl IdentityStore + 'static,
    ) -> anyhow::Result<Arc<Self>> {
        let runtime = Runtime::new()?;
        let client = AgentClient::new(AgentClientOptions::default(), identity_store)?;
        let (updates, _) = broadcast::channel(128);
        let (connection, _) = watch::channel(AgentConnection::Checking);
        let (print_jobs, _) = watch::channel(Arc::default());
        let runtime = Arc::new(Self {
            runtime: Mutex::new(Some(runtime)),
            tasks: Mutex::new(Some(JoinSet::new())),
            client: Arc::new(client),
            service: LocalAgentService::installed(),
            cancellation: CancellationToken::new(),
            connection,
            print_jobs,
            updates,
        });
        Ok(runtime)
    }

    /// Start with the current connection, then receive state changes and live events.
    pub(crate) fn subscribe(&self) -> AgentRuntimeSubscription {
        AgentRuntimeSubscription {
            connection: self.connection.subscribe(),
            events: self.updates.subscribe(),
            initial_connection_pending: true,
            print_jobs: self.print_jobs.subscribe(),
            initial_print_jobs_pending: !self.print_jobs.borrow().is_empty(),
        }
    }

    pub fn setup(&self) -> oneshot::Receiver<SetupResult> {
        self.spawn(|client| async move { read_setup(&client).await })
    }

    /// Forget the cached identity and read setup again, in one task.
    ///
    /// Sequenced deliberately: run as two tasks, the read could reach the
    /// client before the cache was cleared and fail against the very state the
    /// retry exists to clear.
    pub fn retry_setup(&self) -> oneshot::Receiver<SetupResult> {
        self.spawn(|client| async move {
            client.forget_identity().await;
            read_setup(&client).await
        })
    }

    pub fn devices(&self) -> oneshot::Receiver<AgentClientResult<Vec<Device>>> {
        self.spawn(|client| async move { client.devices().await })
    }

    pub fn jobs(&self) -> oneshot::Receiver<AgentClientResult<Vec<Job>>> {
        self.spawn(|client| async move { client.jobs().await })
    }

    pub fn review_client_pairing(
        &self,
        id: PairingRequestId,
    ) -> oneshot::Receiver<AgentClientResult<PairingRequest>> {
        self.spawn(move |client| async move { client.review_client_pairing(&id).await })
    }

    pub fn decide_client_pairing(
        &self,
        id: PairingRequestId,
        decision: PairingDecision,
    ) -> oneshot::Receiver<AgentClientResult<PairingRequest>> {
        self.spawn(move |client| async move {
            client
                .decide_client_pairing(&id, decision)
                .await
        })
    }

    pub fn open_api_reference(&self) {
        let client = self.client.clone();
        self.spawn_owned(async move {
            match client.api_reference().await {
                Ok(endpoint) => {
                    if let Err(error) = open::that_detached(endpoint.as_str()) {
                        tracing::warn!(%error, "could not open the local API reference");
                    }
                },
                Err(error) => tracing::warn!(%error, "could not resolve the Agent Endpoint"),
            }
        });
    }

    pub fn preview(
        &self,
        invitation: InvitationLink,
    ) -> oneshot::Receiver<AgentClientResult<EnrollmentPreview>> {
        self.spawn(move |client| async move { client.preview(&invitation).await })
    }

    pub fn begin_setup(
        &self,
        invitation: InvitationLink,
    ) -> oneshot::Receiver<AgentClientResult<SetupSnapshot>> {
        self.spawn(move |client| async move { client.begin_setup(&invitation).await })
    }

    pub fn confirm_devices(
        &self,
        device_ids: Vec<DeviceId>,
    ) -> oneshot::Receiver<AgentClientResult<SetupSnapshot>> {
        self.spawn(move |client| async move { client.confirm_devices(device_ids).await })
    }

    pub fn cancel_setup(&self) -> oneshot::Receiver<AgentClientResult<SetupSnapshot>> {
        self.spawn(|client| async move { client.cancel_setup().await })
    }

    pub fn service_state(&self) -> oneshot::Receiver<ServiceControlResult<ServiceState>> {
        let service = self.service.clone();
        self.spawn_future(async move { service.state().await })
    }

    pub fn start_service(&self) -> oneshot::Receiver<ServiceControlResult<ServiceState>> {
        let service = self.service.clone();
        self.spawn_future(async move { service.start().await })
    }

    pub fn restart_service(&self) -> oneshot::Receiver<ServiceControlResult<ServiceState>> {
        let service = self.service.clone();
        self.spawn_future(async move { service.restart().await })
    }

    pub fn restart_setup(&self) -> oneshot::Receiver<Result<(), super::SetupProgressError>> {
        #[cfg(windows)]
        {
            self.spawn(|client| async move {
                client
                    .restart_setup()
                    .await
                    .map_err(Into::into)
            })
        }
        #[cfg(not(windows))]
        {
            let service = self.service.clone();
            self.spawn_future(async move {
                let state = service.restart().await?;
                if state != ServiceState::Running {
                    return Err(inari_agent_client::ServiceControlError::UnexpectedState.into());
                }
                Ok(())
            })
        }
    }

    pub fn follow_setup(
        &self,
        mode: super::SetupProgressMode,
    ) -> mpsc::Receiver<Result<SetupSnapshot, super::SetupProgressError>> {
        let client = self.client.clone();
        let cancellation = self.cancellation.clone();
        let (updates, receiver) = mpsc::channel(4);
        self.spawn_owned(async move {
            if mode != super::SetupProgressMode::Observe {
                client.forget_identity().await;
            }
            tokio::select! {
                () = cancellation.cancelled() => {},
                () = super::setup::follow(
                    || {
                        let client = client.clone();
                        async move { client.setup().await }
                    },
                    updates, mode == super::SetupProgressMode::AfterRestart,
                    Duration::from_secs(90), Duration::from_secs(1),
                ) => {},
            }
        });
        receiver
    }

    fn spawn<T, F, Fut>(&self, operation: F) -> oneshot::Receiver<T>
    where
        T: Send + 'static,
        F: FnOnce(Arc<AgentClient>) -> Fut + Send + 'static,
        Fut: Future<Output = T> + Send + 'static,
    {
        let client = self.client.clone();
        self.spawn_future(operation(client))
    }

    fn spawn_future<T>(
        &self,
        future: impl Future<Output = T> + Send + 'static,
    ) -> oneshot::Receiver<T>
    where
        T: Send + 'static,
    {
        let (sender, receiver) = oneshot::channel();
        let cancellation = self.cancellation.clone();
        self.spawn_owned(async move {
            tokio::select! {
                () = cancellation.cancelled() => {}
                value = future => {
                    let _ = sender.send(value);
                }
            }
        });
        receiver
    }

    fn start_event_supervisor(&self) {
        let client = self.client.clone();
        let cancellation = self.cancellation.clone();
        let updates = self.updates.clone();
        let connection = self.connection.clone();
        let print_jobs = self.print_jobs.clone();
        self.spawn_owned(async move {
            let mut attempt = 0_u32;
            loop {
                if cancellation.is_cancelled() {
                    return;
                }

                match client.events().await {
                    Ok(mut stream) => {
                        attempt = 0;
                        connection.send_replace(AgentConnection::Connected);
                        loop {
                            tokio::select! {
                                () = cancellation.cancelled() => return,
                                message = stream.next() => {
                                    match message {
                                        Ok(Some(update)) => {
                                            print_jobs.send_if_modified(|current| {
                                                if current.as_ref() == update.print_jobs.as_slice() {
                                                    return false;
                                                }
                                                *current = update.print_jobs.into();
                                                true
                                            });
                                            if let Some(event) = update.event {
                                                let _ = updates.send(AgentRuntimeEvent::Event(event));
                                            }
                                        },
                                        Ok(None) | Err(_) => {
                                            connection.send_replace(AgentConnection::Reconnecting);
                                            break;
                                        },
                                    }
                                }
                            }
                        }
                    },
                    Err(_) => {
                        let state = if attempt == 0 {
                            AgentConnection::Unavailable
                        } else {
                            AgentConnection::Reconnecting
                        };
                        connection.send_replace(state);
                    },
                }

                attempt = attempt.saturating_add(1);
                let base = 250_u64.saturating_mul(1_u64 << attempt.min(5));
                let jitter = fastrand::u64(0..=base / 3);
                tokio::select! {
                    () = cancellation.cancelled() => return,
                    () = time::sleep(Duration::from_millis((base + jitter).min(10_000))) => {}
                }
            }
        });
    }

    fn start_activation_server(&self) {
        #[cfg(windows)]
        {
            let cancellation = self.cancellation.clone();
            let updates = self.updates.clone();
            self.spawn_owned(async move {
                if let Err(error) = serve_activations(cancellation, updates).await {
                    tracing::warn!(%error, "Device Center activation server stopped");
                }
            });
        }
    }

    fn spawn_owned(&self, future: impl Future<Output = ()> + Send + 'static) {
        let runtime = self
            .runtime
            .lock()
            .expect("runtime lock poisoned");
        let mut tasks = self
            .tasks
            .lock()
            .expect("task lock poisoned");
        if let (Some(runtime), Some(tasks)) = (runtime.as_ref(), tasks.as_mut()) {
            tasks.spawn_on(future, runtime.handle());
        }
    }
}

async fn read_setup(client: &AgentClient) -> SetupResult {
    let (agent_endpoint, result) = match client.endpoint().await {
        Ok(endpoint) => (Some(endpoint.to_string()), client.setup().await),
        Err(error) => (None, Err(error)),
    };
    match result {
        Ok(snapshot) => SetupResult {
            agent_endpoint,
            snapshot,
            diagnostic: None,
            identity_retry_available: false,
        },
        Err(error) => {
            let diagnostic = error_chain(&error);
            tracing::warn!(%diagnostic, "could not read Device Center setup state");
            SetupResult {
                agent_endpoint,
                snapshot: setup_failure(&error),
                diagnostic: Some(diagnostic),
                identity_retry_available: matches!(
                    error,
                    AgentClientError::IdentityUnavailable(_) | AgentClientError::IdentityLocked(_)
                ),
            }
        },
    }
}

fn setup_failure(error: &AgentClientError) -> SetupSnapshot {
    SetupSnapshot::unavailable_with(agent_failure_message(error))
}

pub(crate) fn agent_failure_message(error: &AgentClientError) -> &'static str {
    match error {
        AgentClientError::MalformedIdentity => {
            "Device Center cannot use its saved identity. Ask an administrator to reset it, then try again."
        },
        AgentClientError::IdentityUnavailable(_) => {
            "Device Center cannot use its saved sign-in information. Unlock the computer, then try again."
        },
        // Says plainly that nothing is being retried, because nothing is: the
        // failed read is held until the operator asks for it again.
        AgentClientError::IdentityLocked(_) => {
            "Device Center stopped asking for its saved sign-in information. Select Check again to allow access."
        },
        AgentClientError::IdentityRequired | AgentClientError::PairingUnavailable(_) => {
            "Device Center could not create a trusted connection. Select Check again. If this error continues, ask an administrator to verify the Agent installation."
        },
        AgentClientError::InvalidResponse(_) => {
            "The agent returned an invalid response. Restart the agent service."
        },
        AgentClientError::Unavailable(_)
        | AgentClientError::Rejected
        | AgentClientError::EventStreamUnavailable(_)
        | AgentClientError::InvalidInvitation
        | AgentClientError::EventStreamClosed => {
            "Device Center could not reach the agent. Start the service, then try again."
        },
    }
}

fn error_chain(error: &(dyn std::error::Error + 'static)) -> String {
    let mut message = error.to_string();
    let mut source = error.source();
    while let Some(error) = source {
        message.push_str(": ");
        message.push_str(&error.to_string());
        source = error.source();
    }
    message
}

#[cfg(windows)]
async fn serve_activations(
    cancellation: CancellationToken,
    updates: broadcast::Sender<AgentRuntimeEvent>,
) -> std::io::Result<()> {
    use tokio::net::windows::named_pipe::ServerOptions;

    const PIPE: &str = r"\\.\pipe\Inari.DeviceCenter.Activation";
    const MAX_MESSAGE: u64 = 4_097;

    let mut first = true;
    loop {
        let server = ServerOptions::new()
            .access_inbound(true)
            .access_outbound(false)
            .first_pipe_instance(first)
            .create(PIPE)?;
        first = false;
        tokio::select! {
            () = cancellation.cancelled() => return Ok(()),
            result = server.connect() => result?,
        }

        let mut bytes = Vec::new();
        server
            .take(MAX_MESSAGE)
            .read_to_end(&mut bytes)
            .await?;
        let activation = match bytes.split_first() {
            Some((&0, _)) => Some(None),
            Some((&1, invitation)) => std::str::from_utf8(invitation)
                .ok()
                .map(|value| Some(value.to_owned())),
            _ => None,
        };
        if let Some(activation) = activation {
            let _ = updates.send(AgentRuntimeEvent::Activation(activation));
        }
    }
}

impl Drop for AgentRuntime {
    fn drop(&mut self) {
        self.cancellation.cancel();
        let tasks = self
            .tasks
            .lock()
            .expect("task lock poisoned")
            .take();
        if let Some(runtime) = self
            .runtime
            .lock()
            .expect("runtime lock poisoned")
            .take()
        {
            if let Some(mut tasks) = tasks {
                runtime.block_on(async {
                    let joined = async {
                        while let Some(result) = tasks.join_next().await {
                            if let Err(error) = result {
                                tracing::warn!(%error, "local-agent task ended unexpectedly");
                            }
                        }
                    };
                    if time::timeout(Duration::from_secs(3), joined)
                        .await
                        .is_err()
                    {
                        tasks.abort_all();
                    }
                });
            }
            runtime.shutdown_timeout(Duration::from_secs(3));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use inari_agent_client::{AgentEventKind, EventResource, SetupAccess};

    #[expect(
        clippy::unwrap_in_result,
        reason = "the Result is the subscription's answer; a poisoned lock, a stopped runtime or a timeout is a broken fixture"
    )]
    fn receive(
        runtime: &AgentRuntime,
        subscription: &mut AgentRuntimeSubscription,
    ) -> Result<AgentRuntimeUpdate, broadcast::error::RecvError> {
        runtime
            .runtime
            .lock()
            .unwrap()
            .as_ref()
            .unwrap()
            .block_on(async {
                time::timeout(Duration::from_millis(50), subscription.recv())
                    .await
                    .unwrap()
            })
    }

    fn event(sequence: u64) -> AgentRuntimeEvent {
        AgentRuntimeEvent::Event(AgentEvent {
            sequence,
            occurred_at: chrono::DateTime::UNIX_EPOCH,
            resource: EventResource::Device(DeviceId::parse("dev_front_desk").unwrap()),
            kind: AgentEventKind::DeviceUpdated,
            summary: "Device updated".into(),
        })
    }

    #[test]
    fn a_late_subscriber_receives_the_current_connection() {
        let runtime = AgentRuntime::with_identity_store(LocalIdentityStore).unwrap();
        runtime
            .connection
            .send_replace(AgentConnection::Connected);
        let mut subscription = runtime.subscribe();
        let result = runtime
            .runtime
            .lock()
            .unwrap()
            .as_ref()
            .unwrap()
            .block_on(async {
                time::timeout(Duration::from_millis(50), subscription.recv()).await
            });

        assert!(matches!(
            result,
            Ok(Ok(AgentRuntimeUpdate::Connection(AgentConnection::Connected)))
        ));
    }

    #[test]
    fn receipt_history_is_retained_for_new_windows_and_replaced_by_current_state() {
        let runtime = AgentRuntime::with_identity_store(LocalIdentityStore).unwrap();
        let job = PrintJob {
            id: inari_agent_client::JobId::parse("job_receipt").unwrap(),
            intent_id: "pi_v1_receipt".into(),
            device_id: DeviceId::parse("dev_pos80").unwrap(),
            origin_kind: inari_agent_client::PrintOriginKind::Pos,
            database: "odoo".into(),
            document_kind: Some("customer_receipt".into()),
            pos_configuration_id: Some("4".into()),
            state: inari_agent_client::PrintJobState::Accepted,
            state_version: 1,
            occurred_at: chrono::DateTime::UNIX_EPOCH,
        };
        runtime
            .print_jobs
            .send_replace(vec![job].into());
        let mut subscription = runtime.subscribe();
        let _ = receive(&runtime, &mut subscription).unwrap();
        assert!(matches!(receive(&runtime, &mut subscription),
            Ok(AgentRuntimeUpdate::PrintJobs(jobs)) if jobs.len() == 1 && jobs[0].state_version == 1));
        let mut job = runtime.print_jobs.borrow()[0].clone();
        job.state = inari_agent_client::PrintJobState::OutputConfirmed(
            inari_agent_client::OutputEvidence::Spooler,
        );
        job.state_version = 3;
        runtime
            .print_jobs
            .send_replace(vec![job].into());
        assert!(matches!(receive(&runtime, &mut subscription),
            Ok(AgentRuntimeUpdate::PrintJobs(jobs)) if jobs.len() == 1 && jobs[0].state_version == 3));
    }

    #[test]
    fn the_first_receive_uses_the_latest_connection() {
        let runtime = AgentRuntime::with_identity_store(LocalIdentityStore).unwrap();
        let mut subscription = runtime.subscribe();
        runtime
            .connection
            .send_replace(AgentConnection::Unavailable);
        runtime
            .connection
            .send_replace(AgentConnection::Connected);

        assert!(matches!(
            receive(&runtime, &mut subscription),
            Ok(AgentRuntimeUpdate::Connection(AgentConnection::Connected))
        ));

        runtime.updates.send(event(1)).unwrap();
        assert!(matches!(
            receive(&runtime, &mut subscription),
            Ok(AgentRuntimeUpdate::Event(AgentEvent { sequence: 1, .. }))
        ));
    }

    #[test]
    fn subscribers_receive_connection_changes_and_live_events() {
        let runtime = AgentRuntime::with_identity_store(LocalIdentityStore).unwrap();
        let mut first = runtime.subscribe();
        let mut second = runtime.subscribe();
        for subscription in [&mut first, &mut second] {
            assert!(matches!(
                receive(&runtime, subscription),
                Ok(AgentRuntimeUpdate::Connection(AgentConnection::Checking))
            ));
        }

        for state in
            [AgentConnection::Connected, AgentConnection::Reconnecting, AgentConnection::Connected]
        {
            runtime.connection.send_replace(state);
            for subscription in [&mut first, &mut second] {
                assert!(matches!(
                    receive(&runtime, subscription),
                    Ok(AgentRuntimeUpdate::Connection(actual)) if actual == state
                ));
            }
        }

        runtime.updates.send(event(1)).unwrap();
        for subscription in [&mut first, &mut second] {
            assert!(matches!(
                receive(&runtime, subscription),
                Ok(AgentRuntimeUpdate::Event(AgentEvent { sequence: 1, .. }))
            ));
        }
    }

    #[test]
    fn connection_state_stays_current_when_live_events_lag() {
        let runtime = AgentRuntime::with_identity_store(LocalIdentityStore).unwrap();
        let mut subscription = runtime.subscribe();
        let _ = receive(&runtime, &mut subscription).unwrap();
        for sequence in 0..129 {
            runtime
                .updates
                .send(event(sequence))
                .unwrap();
        }
        runtime
            .connection
            .send_replace(AgentConnection::Connected);
        runtime
            .connection
            .send_replace(AgentConnection::Reconnecting);

        assert!(matches!(
            receive(&runtime, &mut subscription),
            Ok(AgentRuntimeUpdate::Connection(AgentConnection::Reconnecting))
        ));
        assert!(matches!(
            receive(&runtime, &mut subscription),
            Err(broadcast::error::RecvError::Lagged(1))
        ));
        runtime
            .connection
            .send_replace(AgentConnection::Connected);
        assert!(matches!(
            receive(&runtime, &mut subscription),
            Ok(AgentRuntimeUpdate::Connection(AgentConnection::Connected))
        ));
        assert!(matches!(
            receive(&runtime, &mut subscription),
            Ok(AgentRuntimeUpdate::Event(AgentEvent { sequence: 1, .. }))
        ));
    }

    #[test]
    fn runtime_shutdown_closes_the_subscription() {
        let runtime = AgentRuntime::with_identity_store(LocalIdentityStore).unwrap();
        let mut subscription = runtime.subscribe();
        let _ = receive(&runtime, &mut subscription).unwrap();
        let events = runtime.updates.clone();
        drop(runtime);

        let result = Runtime::new().unwrap().block_on(async {
            time::timeout(Duration::from_millis(50), subscription.recv())
                .await
                .unwrap()
        });
        assert!(matches!(result, Err(broadcast::error::RecvError::Closed)));
        drop(events);
    }

    #[cfg(windows)]
    #[test]
    fn windows_activations_reach_the_subscription() {
        let runtime = AgentRuntime::with_identity_store(LocalIdentityStore).unwrap();
        let mut subscription = runtime.subscribe();
        let _ = receive(&runtime, &mut subscription).unwrap();
        runtime
            .updates
            .send(AgentRuntimeEvent::Activation(None))
            .unwrap();

        assert!(matches!(
            receive(&runtime, &mut subscription),
            Ok(AgentRuntimeUpdate::Activation(None))
        ));
    }

    #[test]
    fn damaged_identity_fails_closed_with_recovery_guidance() {
        let snapshot = setup_failure(&AgentClientError::MalformedIdentity);

        assert_eq!(snapshot.access, SetupAccess::Unknown);
        assert!(
            snapshot
                .guidance
                .as_deref()
                .is_some_and(|guidance| guidance.contains("saved identity"))
        );
    }

    #[test]
    fn unavailable_agent_never_grants_setup_access() {
        let snapshot = setup_failure(&AgentClientError::InvalidInvitation);

        assert_eq!(snapshot.access, SetupAccess::Unknown);
        assert!(snapshot.completed_at.is_none());
    }

    #[test]
    fn post_install_invalid_response_uses_operator_copy() {
        let snapshot = setup_failure(&AgentClientError::InvalidResponse(Box::new(
            std::io::Error::other("invalid response"),
        )));

        assert_eq!(
            snapshot.guidance.as_deref(),
            Some("The agent returned an invalid response. Restart the agent service.")
        );
    }
}
