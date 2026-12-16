//! Generates hidden desktop entries with real icons for `XWayland` windows.

use std::process::ExitCode;

use clap::Parser;

use crate::cli::Cli;
use crate::cmd::dispatch;
use crate::errors::describe;

mod aliases;
mod cli;
mod cmd;
mod config;
mod desktop;
mod errors;
mod log;
mod png;
mod shim;
mod x11;
mod xdg;

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod test_support;

fn main() -> ExitCode {
    let command = Cli::parse();

    match dispatch(command) {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) => {
            eprintln!("error: {}", describe(&err));
            ExitCode::FAILURE
        }
    }
}
