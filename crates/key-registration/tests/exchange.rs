//! Both ends of a private channel, through the public interface.

use iroh::{EndpointId, SecretKey};
use key_registration::{Channel, Listener, Refusal, RegisterError, Registration, register};

fn private(name: &str) -> Channel {
    let name = format!("{name}-{}", std::process::id());
    Channel::Private(
        name.parse()
            .expect("a valid channel name"),
    )
}

fn key() -> EndpointId {
    SecretKey::generate().public()
}

#[tokio::test]
async fn registers_a_key_and_names_its_account() {
    let channel = private("registers");
    let registration = Registration { agent: key(), port: 4433 };
    let (sender, mut applicants) = tokio::sync::mpsc::unbounded_channel();
    let listener = Listener::bind(&channel).unwrap();
    let server = tokio::spawn(listener.serve(move |applicant| {
        sender.send(applicant).unwrap();
        Ok(registration)
    }));

    let keys = [key(), key()];
    for key in keys {
        assert_eq!(register(&channel, key).await.unwrap(), registration);
    }
    let first = applicants.recv().await.unwrap();
    let second = applicants.recv().await.unwrap();
    assert_eq!([first.key, second.key], keys);
    assert_eq!(first.principal, second.principal);
    assert!(!first.principal.as_str().is_empty());
    server.abort();
}

#[tokio::test]
async fn reports_a_busy_agent() {
    let channel = private("busy");
    let listener = Listener::bind(&channel).unwrap();
    let server = tokio::spawn(listener.serve(|_| Err(Refusal::Busy)));
    assert!(matches!(register(&channel, key()).await, Err(RegisterError::Busy)));
    server.abort();
}

#[tokio::test]
async fn reports_an_absent_agent_at_once() {
    let started = std::time::Instant::now();
    let result = register(&private("absent"), key()).await;
    assert!(matches!(result, Err(RegisterError::Unavailable(_))), "{result:?}");
    assert!(started.elapsed().as_millis() < 500);
}

#[tokio::test(start_paused = true)]
async fn gives_up_on_a_silent_agent() {
    let channel = private("silent");
    let _listener = Listener::bind(&channel).unwrap();
    let result = register(&channel, key()).await;
    assert!(matches!(result, Err(RegisterError::Unavailable(_))), "{result:?}");
}
