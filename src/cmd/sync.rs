use crate::errors::Error;
use crate::{sync, x11};

pub fn sync() -> Result<(), Error> {
    let (conn, root) = x11::connect()?;

    let synced = sync::all(&conn, root)?;

    println!("Synced {synced} windows");

    Ok(())
}
