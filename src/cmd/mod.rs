use anyhow::Context;

use crate::cli::{Cli, Command};

pub mod list;

pub fn dispatch(cli: Cli) -> anyhow::Result<()> {
    match cli.command {
        Command::List => list::list(),
    }
    .context("executing subcommand")
}
