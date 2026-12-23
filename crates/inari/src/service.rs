//! The Agent as a Windows service.
//!
//! A service has no terminal, so a failure to start becomes a service-specific
//! exit code. Windows writes that code to the System event log.

use std::ffi::OsString;
use std::time::Duration;

use key_registration::{BindError, Channel};
use tokio_util::sync::CancellationToken;
use windows_service::service::{
    ServiceControl, ServiceControlAccept, ServiceExitCode, ServiceState, ServiceStatus, ServiceType,
};
use windows_service::service_control_handler::{
    self, ServiceControlHandlerResult, ServiceStatusHandle,
};
use windows_service::{define_windows_service, service_dispatcher};

use crate::agent::{Agent, AgentError};
use crate::cli::runtime;

/// The pipe owner derives from this name. A change here needs a new service SID
/// in `key-registration`.
const NAME: &str = "InariAgent";
const START_TIME: Duration = Duration::from_secs(10);
const STOP_TIME: Duration = Duration::from_secs(10);

define_windows_service!(service_entry, service_main);

/// Hands the process to the service manager until the service stops.
pub(crate) fn run() -> windows_service::Result<()> {
    service_dispatcher::start(NAME, service_entry)
}

fn service_main(_arguments: Vec<OsString>) {
    let stop = CancellationToken::new();
    let handler = {
        let stop = stop.clone();
        move |control| {
            if matches!(control, ServiceControl::Stop | ServiceControl::Preshutdown) {
                stop.cancel();
            } else if control != ServiceControl::Interrogate {
                return ServiceControlHandlerResult::NotImplemented;
            }
            ServiceControlHandlerResult::NoError
        }
    };
    // Without a status handle there is nobody to report to. The service manager
    // sees the process end.
    let Ok(status) = service_control_handler::register(NAME, handler) else {
        return;
    };
    let exit = match serve(status, stop) {
        Ok(()) => ServiceExitCode::NO_ERROR,
        Err(failure) => ServiceExitCode::ServiceSpecific(failure as u32),
    };
    report(status, ServiceState::Stopped, exit);
}

/// The service-specific exit codes.
#[derive(Clone, Copy, Debug)]
#[repr(u32)]
enum Failure {
    /// The runtime, the endpoint, or a system call failed.
    Start = 1,
    /// Another process holds the registration channel. On a healthy host that
    /// is a second Agent. It can also be a program that imitates the Agent.
    ChannelOccupied = 2,
    /// The registration channel stopped while the Agent ran.
    ChannelLost = 3,
}

impl From<AgentError> for Failure {
    fn from(error: AgentError) -> Self {
        match error {
            AgentError::Channel(BindError::Occupied) => Self::ChannelOccupied,
            AgentError::Registration(_) => Self::ChannelLost,
            AgentError::Channel(_)
            | AgentError::Endpoint(_)
            | AgentError::NoSocket
            | AgentError::Random(_) => Self::Start,
        }
    }
}

fn serve(status: ServiceStatusHandle, stop: CancellationToken) -> Result<(), Failure> {
    report(status, ServiceState::StartPending, ServiceExitCode::NO_ERROR);
    runtime()
        .map_err(|_| Failure::Start)?
        .block_on(async {
            let agent = Agent::start(&Channel::Installed).await?;
            report(status, ServiceState::Running, ServiceExitCode::NO_ERROR);
            let stopping = async {
                stop.cancelled().await;
                report(status, ServiceState::StopPending, ServiceExitCode::NO_ERROR);
            };
            Ok(agent.run(stopping).await?)
        })
}

fn report(status: ServiceStatusHandle, state: ServiceState, exit_code: ServiceExitCode) {
    let running = state == ServiceState::Running;
    let wait_hint = match state {
        ServiceState::StartPending => START_TIME,
        ServiceState::StopPending => STOP_TIME,
        ServiceState::Stopped
        | ServiceState::Running
        | ServiceState::ContinuePending
        | ServiceState::PausePending
        | ServiceState::Paused => Duration::ZERO,
    };
    // It fails only if the service manager is gone, and then nobody reads it.
    let _ = status.set_service_status(ServiceStatus {
        service_type: ServiceType::OWN_PROCESS,
        current_state: state,
        controls_accepted: if running {
            ServiceControlAccept::STOP | ServiceControlAccept::PRESHUTDOWN
        } else {
            ServiceControlAccept::empty()
        },
        exit_code,
        checkpoint: 0,
        wait_hint,
        process_id: None,
    });
}
