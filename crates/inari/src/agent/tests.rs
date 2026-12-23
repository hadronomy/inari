//! The whole path: a Client registers through the OS channel and calls the Agent.

use std::time::Duration;

use contract::Principal;
use contract::admin::{AdminEvent, AdminRequest, CloseCode, ReadinessState, Subscribe};
use iroh::endpoint::ConnectionError;
use iroh::{Endpoint, EndpointAddr};
use key_registration::Applicant;
use sdk::admin::{self, AdminError, Event};
use tokio::sync::oneshot;
use tokio::task::JoinHandle;
use tokio::time::timeout;

use super::*;

struct Running {
    stop: oneshot::Sender<()>,
    task: JoinHandle<Result<(), AgentError>>,
}

impl Running {
    async fn start(channel: &Channel) -> Self {
        let agent = Agent::start(channel)
            .await
            .expect("start an Agent");
        let (stop, stopped) = oneshot::channel();
        let task = tokio::spawn(agent.run(async {
            let _ = stopped.await;
        }));
        Self { stop, task }
    }

    async fn stop(self) {
        self.stop
            .send(())
            .expect("the Agent runs");
        self.task
            .await
            .expect("no panic")
            .expect("a clean stop");
    }
}

fn channel(name: &str) -> Channel {
    let name = format!("{name}-{}", std::process::id());
    Channel::Private(
        name.parse()
            .expect("a valid channel name"),
    )
}

fn address(endpoint: &Endpoint) -> EndpointAddr {
    EndpointAddr::new(endpoint.id()).with_ip_addr(endpoint.bound_sockets()[0])
}

async fn next(events: &mut admin::Events) -> Event {
    timeout(Duration::from_secs(10), events.next())
        .await
        .expect("an event in time")
        .expect("an open subscription")
        .expect("a working subscription")
}

#[tokio::test]
async fn an_administrator_reads_the_readiness() {
    let channel = channel("readiness");
    let agent = Running::start(&channel).await;
    let client = admin::connect(&channel).await.unwrap();
    let readiness = client.readiness().await.unwrap();
    assert_eq!(readiness.state, ReadinessState::Ready);
    assert_eq!(readiness.version, env!("CARGO_PKG_VERSION"));
    client.close().await;
    agent.stop().await;
}

#[tokio::test]
async fn a_subscription_survives_an_agent_restart() {
    let channel = channel("restart");
    let agent = Running::start(&channel).await;
    let client = admin::connect(&channel).await.unwrap();
    let mut events = client.subscribe().await.unwrap();
    let Event::Readiness(before) = next(&mut events).await else {
        panic!("a subscription starts with the readiness");
    };

    let other = admin::connect(&channel).await.unwrap();
    assert!(matches!(next(&mut events).await, Event::AdministratorConnected { .. }));
    other.close().await;

    agent.stop().await;
    assert_eq!(next(&mut events).await, Event::Disconnected);
    let agent = Running::start(&channel).await;
    assert_eq!(next(&mut events).await, Event::Gap { missed: None });
    let Event::Readiness(after) = next(&mut events).await else {
        panic!("a gap is followed by the readiness");
    };
    assert_ne!(before.boot, after.boot);
    assert_eq!(client.readiness().await.unwrap().boot, after.boot);

    client.close().await;
    agent.stop().await;
}

#[tokio::test]
async fn closing_the_client_ends_its_subscriptions() {
    let channel = channel("close");
    let agent = Running::start(&channel).await;
    let client = admin::connect(&channel).await.unwrap();
    let mut events = client.subscribe().await.unwrap();
    assert!(matches!(next(&mut events).await, Event::Readiness(_)));

    client.close().await;
    timeout(Duration::from_secs(5), async {
        // The lost connection can arrive just before the end.
        while let Some(event) = events.next().await {
            assert_eq!(event.unwrap(), Event::Disconnected);
        }
    })
    .await
    .expect("the subscription ends");
    agent.stop().await;
}

#[tokio::test]
async fn an_absent_agent_is_unavailable() {
    assert!(matches!(admin::connect(&channel("absent")).await, Err(AdminError::Unavailable(_))));
}

#[tokio::test]
async fn an_unregistered_key_reaches_no_request() {
    let channel = channel("unregistered");
    let agent = Agent::start(&channel).await.unwrap();
    let address = address(agent.router.endpoint());

    let stranger = loopback_endpoint(SecretKey::generate())
        .await
        .unwrap();
    let connection = stranger
        .connect(address, ALPN)
        .await
        .unwrap();
    let ConnectionError::ApplicationClosed(close) = connection.closed().await else {
        panic!("the Agent closes the connection");
    };
    assert_eq!(CloseCode::from_code(close.error_code), Some(CloseCode::NotRegistered));
    stranger.close().await;
}

#[tokio::test]
async fn the_agent_refuses_administrators_above_its_maximum() {
    let channel = channel("maximum");
    let agent = Running::start(&channel).await;
    let mut clients = Vec::new();
    for _ in 0..16 {
        clients.push(admin::connect(&channel).await.unwrap());
    }
    assert!(matches!(admin::connect(&channel).await, Err(AdminError::Busy)));

    clients.pop().unwrap().close().await;
    // The Agent frees the slot when the goodbye arrives.
    let replacement = timeout(Duration::from_secs(5), async {
        loop {
            match admin::connect(&channel).await {
                Err(AdminError::Busy) => tokio::time::sleep(Duration::from_millis(20)).await,
                result => break result,
            }
        }
    });
    assert!(replacement.await.unwrap().is_ok());
    agent.stop().await;
}

#[tokio::test]
async fn a_second_agent_cannot_take_the_channel() {
    let channel = channel("second");
    let agent = Running::start(&channel).await;
    assert!(matches!(Agent::start(&channel).await, Err(AgentError::Channel(BindError::Occupied))));
    agent.stop().await;
}

#[tokio::test]
async fn another_contract_major_is_incompatible() {
    let channel = channel("major");
    let listener = Listener::bind(&channel).unwrap();
    let endpoint = loopback_endpoint(SecretKey::generate())
        .await
        .unwrap();
    endpoint.set_alpns(vec![b"inari/admin/0".to_vec()]);
    let registration =
        Registration { agent: endpoint.id(), port: endpoint.bound_sockets()[0].port() };
    let _registrations =
        AbortOnDropHandle::new(tokio::spawn(listener.serve(move |_| Ok(registration))));
    let _accept = AbortOnDropHandle::new(tokio::spawn({
        let endpoint = endpoint.clone();
        async move {
            while let Some(incoming) = endpoint.accept().await {
                let _ = incoming.await;
            }
        }
    }));

    let result = admin::connect(&channel).await;
    assert!(matches!(result, Err(AdminError::Incompatible)), "{result:?}");
    endpoint.close().await;
}

#[tokio::test]
async fn a_subscriber_that_stops_reading_gets_a_gap() {
    let events = Arc::new(Events::new(Readiness {
        state: ReadinessState::Ready,
        boot: boot_id().unwrap(),
        version: "1.0.0".to_owned(),
    }));
    let admissions = Arc::new(Admissions::default());
    let endpoint = loopback_endpoint(SecretKey::generate())
        .await
        .unwrap();
    let address = address(&endpoint);
    let router = Router::builder(endpoint)
        .accept(ALPN, Administration::new(Arc::clone(&admissions), Arc::clone(&events)))
        .spawn();

    let client = loopback_endpoint(SecretKey::generate())
        .await
        .unwrap();
    let principal: Principal = "uid:0".to_owned().try_into().unwrap();
    admissions
        .register(Applicant { key: client.id(), principal: principal.clone() }, Instant::now())
        .unwrap();
    let connection = client
        .connect(address, ALPN)
        .await
        .unwrap();
    let mut stream = irpc::Client::<AdminRequest>::boxed(connection)
        .server_streaming(Subscribe, 1)
        .await
        .unwrap();
    assert!(matches!(stream.recv().await.unwrap(), Some(AdminEvent::Readiness(_))));

    // Enough to fill the QUIC window of 256 KiB several times.
    for _ in 0..100_000 {
        events.administrator_connected(principal.clone());
        tokio::task::yield_now().await;
    }
    let gap = timeout(Duration::from_secs(20), async {
        loop {
            match stream.recv().await.unwrap() {
                Some(AdminEvent::Gap { missed }) => break missed,
                Some(_) => {},
                None => panic!("the subscription ended without a gap"),
            }
        }
    });
    assert!(gap.await.unwrap() > 0);
    assert!(matches!(stream.recv().await.unwrap(), Some(AdminEvent::Readiness(_))));

    client.close().await;
    router.shutdown().await.unwrap();
}

#[tokio::test]
async fn readiness_stays_inside_its_latency_budget() {
    let channel = channel("latency");
    let agent = Running::start(&channel).await;
    let client = admin::connect(&channel).await.unwrap();
    let mut times = Vec::new();
    for _ in 0..500 {
        let start = Instant::now();
        client.readiness().await.unwrap();
        times.push(start.elapsed());
    }
    times.sort_unstable();
    let p99 = times[494];
    println!("readiness p50 {:?}, p99 {p99:?}", times[250]);
    assert!(p99 <= Duration::from_millis(50), "{p99:?}");
    client.close().await;
    agent.stop().await;
}
