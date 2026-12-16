use clap::Parser;

use crate::{cli::Cli, cmd::dispatch};

mod cli;
mod cmd;
mod errors;
mod x11;

fn main() -> anyhow::Result<()> {
    dispatch(Cli::parse())
}
