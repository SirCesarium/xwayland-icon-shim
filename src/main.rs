use std::error::Error as StdError;
use std::process::ExitCode;

use clap::Parser;

use crate::cli::Cli;
use crate::cmd::dispatch;
use crate::errors::Error;

mod cli;
mod cmd;
mod desktop;
mod errors;
mod png;
mod sync;
mod x11;

fn main() -> ExitCode {
    let command = Cli::parse();

    match dispatch(command) {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) => {
            report(&err);
            ExitCode::FAILURE
        }
    }
}

fn report(err: &Error) {
    eprintln!("error: {err}");

    let mut source = err.source();

    while let Some(cause) = source {
        eprintln!("  caused by: {cause}");
        source = cause.source();
    }
}
