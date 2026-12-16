use crate::config::Config;
use crate::desktop::Index;
use crate::errors::Error;
use crate::sync::Options;
use crate::{sync, x11};

pub fn sync(class: Option<String>, force: bool) -> Result<(), Error> {
    let config = Config::load()?;
    let (conn, root) = x11::open()?;

    let options = Options { class, force };

    let synced = sync::all(&conn, root, &mut Index::load()?, &config, &options)?;

    println!("Synced {synced} windows");

    Ok(())
}
