use std::error::Error;
use std::io::{self, Write};

use sdk::admin::{Agent, Event, Readiness};

pub(crate) async fn show(
    agent: &Agent,
    watch: bool,
    output: &mut impl Write,
) -> Result<(), Box<dyn Error>> {
    if !watch {
        write_readiness(&agent.readiness().await?, output)?;
        return Ok(());
    }
    let mut events = agent.subscribe().await?;
    while let Some(event) = events.next().await {
        write_event(&event?, output)?;
    }
    Ok(())
}

fn write_readiness(readiness: &Readiness, output: &mut impl Write) -> io::Result<()> {
    let Readiness { state, version, boot } = readiness;
    writeln!(output, "Agent    {state}\nVersion  {version}\nBoot     {boot}")
}

fn write_event(event: &Event, output: &mut impl Write) -> io::Result<()> {
    match event {
        Event::Readiness(Readiness { state, version, boot }) => {
            writeln!(output, "{state}  version {version}  boot {boot}")?;
        },
        Event::AdministratorConnected { principal } => {
            writeln!(output, "administrator connected  {principal}")?;
        },
        Event::Disconnected => writeln!(output, "disconnected  reconnecting")?,
        Event::Gap { missed: Some(missed) } => writeln!(output, "gap  {missed} events missed")?,
        Event::Gap { missed: None } => writeln!(output, "gap  events can be missing")?,
    }
    // A pipe buffers whole blocks, and a watcher wants each line now.
    output.flush()
}

#[cfg(test)]
mod tests {
    use sdk::admin::{BootId, ReadinessState};

    use super::*;

    #[test]
    fn prints_each_event_on_one_line() {
        let readiness = Readiness {
            state: ReadinessState::Ready,
            boot: BootId::from_random([0xab; 16]),
            version: "1.2.3".to_owned(),
        };
        let mut output = Vec::new();
        write_readiness(&readiness, &mut output).unwrap();
        for event in [
            Event::Readiness(readiness),
            Event::AdministratorConnected { principal: "uid:0".to_owned().try_into().unwrap() },
            Event::Disconnected,
            Event::Gap { missed: Some(3) },
            Event::Gap { missed: None },
        ] {
            write_event(&event, &mut output).unwrap();
        }
        assert_eq!(
            String::from_utf8(output).unwrap(),
            "\
Agent    ready
Version  1.2.3
Boot     abababababababababababababababab
ready  version 1.2.3  boot abababababababababababababababab
administrator connected  uid:0
disconnected  reconnecting
gap  3 events missed
gap  events can be missing
"
        );
    }
}
