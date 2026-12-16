//! Generates hidden desktop entries with real icons for `XWayland` windows.

use std::process::ExitCode;

use clap::Parser;

use crate::cli::Cli;
use crate::cmd::dispatch;
use crate::errors::describe;

pub mod aliases;
pub mod cli;
pub mod cmd;
pub mod config;
pub mod desktop;
pub mod errors;
pub mod log;
pub mod png;
pub mod shim;
pub mod x11;
pub mod xdg;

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
