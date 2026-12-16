use std::process::ExitCode;

use clap::Parser;

use crate::cli::Cli;
use crate::cmd::dispatch;
use crate::errors::describe;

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
            eprintln!("error: {}", describe(&err));
            ExitCode::FAILURE
        }
    }
}
