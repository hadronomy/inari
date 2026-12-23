//! The `inari` executable as an administrator uses it.

use std::io::{BufRead as _, BufReader};
use std::process::{Child, Command, Output, Stdio};

fn inari(arguments: &[&str]) -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_inari"));
    command
        .args(arguments)
        .env_remove("INARI_LOG");
    command
}

fn output(arguments: &[&str]) -> Output {
    inari(arguments)
        .output()
        .expect("run inari")
}

struct Agent(Child);

impl Agent {
    fn start(name: &str) -> Self {
        let mut child = inari(&["serve", "--private", name])
            .stderr(Stdio::piped())
            .spawn()
            .expect("start an Agent");
        let log = BufReader::new(
            child
                .stderr
                .take()
                .expect("a piped stderr"),
        );
        let ready = log
            .lines()
            .map_while(Result::ok)
            .any(|line| line.contains("the Agent is ready"));
        assert!(ready, "the Agent stopped before it was ready");
        Self(child)
    }
}

impl Drop for Agent {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

#[test]
fn shows_the_readiness_of_a_private_agent() {
    let name = format!("status-{}", std::process::id());
    let _agent = Agent::start(&name);
    let output = output(&["status", "--private", &name]);
    let text = String::from_utf8(output.stdout).expect("UTF-8 output");
    assert!(output.status.success(), "{text}");
    assert!(text.starts_with("Agent    ready\nVersion  "), "{text}");
}

#[test]
fn follows_a_private_agent_across_a_crash() {
    let name = format!("watch-{}", std::process::id());
    let agent = Agent::start(&name);
    let mut watch = inari(&["status", "--watch", "--private", &name])
        .stdout(Stdio::piped())
        .spawn()
        .expect("start a watcher");
    let mut lines = BufReader::new(
        watch
            .stdout
            .take()
            .expect("a piped stdout"),
    )
    .lines();
    let mut next = || {
        lines
            .next()
            .expect("a line")
            .expect("UTF-8 output")
    };

    let first = next();
    assert!(first.starts_with("ready  version "), "{first}");
    // Dropping the Agent kills it, so the watcher gets no goodbye.
    drop(agent);
    assert_eq!(next(), "disconnected  reconnecting");
    let _agent = Agent::start(&name);
    assert_eq!(next(), "gap  events can be missing");
    let second = next();
    assert!(second.starts_with("ready  version "), "{second}");
    assert_ne!(first, second, "a restart has a new boot identity");

    watch.kill().expect("stop the watcher");
    watch.wait().expect("reap the watcher");
}

#[test]
fn an_absent_agent_has_its_own_exit_code() {
    let output = output(&["status", "--private", "nobody-serves-this"]);
    assert_eq!(output.status.code(), Some(3));
    let text = String::from_utf8(output.stderr).expect("UTF-8 output");
    assert!(text.starts_with("error: the Agent is unavailable\n"), "{text}");
}
