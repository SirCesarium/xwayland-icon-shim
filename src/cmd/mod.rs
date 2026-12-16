use anyhow::Context;

use crate::cli::{Cli, Command};

pub mod fix;

pub fn dispatch(cli: Cli) -> anyhow::Result<()> {
    match cli.command {
        Command::Fix => fix::fix(),
    }
    .context("executing subcommand")
}
