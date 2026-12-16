use crate::desktop::Index;
use crate::errors::Error;
use crate::{sync, x11};

pub fn sync() -> Result<(), Error> {
    let (conn, root) = x11::open()?;

    let synced = sync::all(&conn, root, &mut Index::load())?;

    println!("Synced {synced} windows");

    Ok(())
}
