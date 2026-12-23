use std::error::Error;
use std::io::{self, Write as _};
use std::process::ExitCode;

use key_registration::{Channel, ChannelName};
use sdk::admin::AdminError;
use tracing_subscriber::EnvFilter;

use crate::agent::Agent;
use crate::status;

#[derive(Debug, usage::Cli)]
#[usage(
    bin = "inari",
    version,
    about = "Run and administer the Inari Agent on this computer",
    unknown_flags = "error"
)]
struct Cli {
    #[usage(subcommand)]
    command: Command,
}

#[derive(Debug, usage::Subcommands)]
enum Command {
    /// Show whether the Agent is ready.
    ///
    /// The installed Agent answers only an administrator: use an elevated
    /// terminal on Windows and sudo on Unix. The exit code is 0 if the Agent
    /// answered, 3 if it is unavailable, 4 if this account cannot administer it,
    /// and 1 for another failure.
    Status {
        /// Stay connected and print each event.
        #[usage(short = 'w', long = "watch")]
        watch: bool,
        /// Ask the Agent that you started with `inari serve --private <NAME>`.
        #[usage(long = "private", value_name = "NAME")]
        private: Option<ChannelName>,
    },
    /// Run the Agent in this process until it is interrupted.
    Serve {
        /// Run a private Agent that only your account can administer.
        #[usage(long = "private", value_name = "NAME")]
        private: Option<ChannelName>,
    },
    /// Run the Agent for the Windows service manager, which starts this command.
    #[cfg(windows)]
    Service,
}

pub(crate) fn run() -> ExitCode {
    let result = match Cli::parse().command {
        Command::Status { watch, private } => show_status(&channel(private), watch),
        Command::Serve { private } => serve(&channel(private)),
        #[cfg(windows)]
        Command::Service => crate::service::run().map_err(Into::into),
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => report(&*error),
    }
}

type CommandResult = Result<(), Box<dyn Error>>;

fn channel(private: Option<ChannelName>) -> Channel {
    private.map_or(Channel::Installed, Channel::Private)
}

pub(crate) fn runtime() -> io::Result<tokio::runtime::Runtime> {
    // Everything here waits for I/O, so one thread serves it.
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
}

fn show_status(channel: &Channel, watch: bool) -> CommandResult {
    let mut output = io::stdout().lock();
    runtime()?.block_on(async {
        let agent = sdk::admin::connect(channel).await?;
        let result = tokio::select! {
            result = status::show(&agent, watch, &mut output) => result,
            interrupted = tokio::signal::ctrl_c() => interrupted.map_err(Into::into),
        };
        agent.close().await;
        result
    })
}

fn serve(channel: &Channel) -> CommandResult {
    let filter = EnvFilter::try_from_env("INARI_LOG").unwrap_or_else(|_| EnvFilter::new("info"));
    tracing_subscriber::fmt()
        .with_writer(io::stderr)
        .with_env_filter(filter)
        // The subscriber reports its own failures with `eprintln!`, which panics
        // when stderr is closed. A log reader that leaves must not stop the Agent.
        .log_internal_errors(false)
        .init();
    runtime()?.block_on(async {
        let agent = Agent::start(channel).await?;
        Ok(agent.run(stop_signal()).await?)
    })
}

/// Completes when the terminal or the service manager asks the process to stop.
async fn stop_signal() {
    // A signal that cannot be watched keeps its default action, which also stops
    // the process.
    let interrupt = async {
        if tokio::signal::ctrl_c().await.is_err() {
            std::future::pending::<()>().await;
        }
    };
    #[cfg(unix)]
    let terminate = async {
        use tokio::signal::unix::{SignalKind, signal};
        match signal(SignalKind::terminate()) {
            Ok(mut terminate) => terminate.recv().await,
            Err(_) => std::future::pending().await,
        };
    };
    #[cfg(windows)]
    let terminate = std::future::pending::<()>();
    tokio::select! {
        () = interrupt => {},
        () = terminate => {},
    }
}

fn report(error: &(dyn Error + 'static)) -> ExitCode {
    let mut message = format!("error: {error}");
    let mut source = error.source();
    while let Some(cause) = source {
        message.push_str(&format!("\n  caused by: {cause}"));
        source = cause.source();
    }
    let code = match error.downcast_ref::<AdminError>() {
        Some(AdminError::Unavailable(_)) => 3,
        Some(AdminError::AccessDenied) => {
            message.push_str(ADMINISTRATOR_HINT);
            4
        },
        _ => 1,
    };
    // Nothing is left to do if stderr is closed too.
    let _ = writeln!(io::stderr(), "{message}");
    ExitCode::from(code)
}

const ADMINISTRATOR_HINT: &str = if cfg!(windows) {
    "\n  help: open the terminal with \"Run as administrator\""
} else {
    "\n  help: run the command with sudo"
};
