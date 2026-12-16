use crate::cli::{Cli, Command};
use crate::errors::Error;

pub mod entries;
pub mod install;
pub mod list;
pub mod run;
pub mod sync;

pub fn dispatch(cli: Cli) -> Result<(), Error> {
    match cli.command {
        Command::Entries => entries::entries(),
        Command::Install => install::install(),
        Command::List => list::list(),
        Command::Run => run::run(),
        Command::Sync { class, force } => sync::sync(class, force),
    }
}
