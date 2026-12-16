use crate::cli::{Cli, Command};
use crate::errors::Error;

pub mod list;
pub mod sync;

pub fn dispatch(cli: Cli) -> Result<(), Error> {
    match cli.command {
        Command::List => list::list(),
        Command::Sync => sync::sync(),
    }
}
