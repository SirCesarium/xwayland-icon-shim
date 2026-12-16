//! `sync` subcommand.

use crate::aliases::Aliases;
use crate::config::Config;
use crate::desktop::{self, Index};
use crate::errors::Error;
use crate::shim::Options;
use crate::{shim, x11};

/// Performs a one-shot sync of open windows and prints how many were written.
///
/// # Errors
///
/// Returns an error when configuration loading or X11 access fails.
pub fn sync(class: Option<String>, force: bool) -> Result<(), Error> {
    let config = Config::load()?;
    let aliases = Aliases::load()?;
    let (conn, root) = x11::open()?;

    let options = Options { class, force };

    let synced = shim::sync_all(
        &conn,
        root,
        &mut Index::load(desktop::application_dirs()?)?,
        &config,
        &aliases,
        &options,
    )?;

    println!("Synced {synced} windows");

    Ok(())
}
