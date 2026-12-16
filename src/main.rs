use clap::Parser;

use crate::{cli::Cli, cmd::dispatch};

mod cli;
mod cmd;
mod errors;

fn main() -> anyhow::Result<()> {
    dispatch(Cli::parse())
}
