use crate::config::Config;
use crate::desktop::Index;
use crate::errors::Error;
use crate::{sync, x11};

pub fn sync() -> Result<(), Error> {
    let config = Config::load()?;
    let (conn, root) = x11::open()?;

    let synced = sync::all(&conn, root, &mut Index::load(), &config)?;

    println!("Synced {synced} windows");

    Ok(())
}
