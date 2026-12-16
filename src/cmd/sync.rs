use crate::config::Config;
use crate::desktop::{self, Index};
use crate::errors::Error;
use crate::shim::Options;
use crate::{shim, x11};

pub fn sync(class: Option<String>, force: bool) -> Result<(), Error> {
    let config = Config::load()?;
    let (conn, root) = x11::open()?;

    let options = Options { class, force };

    let synced = shim::sync_all(
        &conn,
        root,
        &mut Index::load(desktop::application_dirs()?)?,
        &config,
        &options,
    )?;

    println!("Synced {synced} windows");

    Ok(())
}
