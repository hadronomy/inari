//! `inari` runs the Agent and administers it.

mod agent;
mod cli;
#[cfg(windows)]
mod service;
mod status;

use std::process::ExitCode;

fn main() -> ExitCode {
    cli::run()
}
