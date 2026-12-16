use std::path::PathBuf;

use x11rb::{protocol::xproto::Window, rust_connection::RustConnection};

use crate::config::Config;
use crate::desktop::{self, EntryState, Index};
use crate::errors::Error;
use crate::{png, x11};

pub struct Options {
    pub class: Option<String>,
    pub force: bool,
}

impl Options {
    fn wants(&self, wm_class: &x11::WmClass) -> bool {
        self.class
            .as_deref()
            .is_none_or(|needle| wm_class.matches(needle))
    }
}

pub fn sync_window(
    conn: &RustConnection,
    win: Window,
    index: &mut Index,
    config: &Config,
    options: &Options,
) -> Result<Option<PathBuf>, Error> {
    let Some(wm_class) = x11::wm_class(conn, win)? else {
        return Ok(None);
    };

    if !options.wants(&wm_class) || config.ignores(&wm_class.class) {
        return Ok(None);
    }

    if index.covers(&wm_class.class)? {
        return Ok(None);
    }

    let applications = desktop::applications_dir()?;

    if !options.force {
        let state = desktop::state(&applications, &wm_class.class, config.max_age())?;

        if matches!(state, EntryState::Current | EntryState::Blocked) {
            return Ok(None);
        }
    }

    let Some(icon) = x11::icon(conn, win)? else {
        return Ok(None);
    };

    let icon_path = desktop::icons_dir()?.join(format!(
        "{}-{}x{}.png",
        desktop::entry_id(&wm_class.class),
        icon.width,
        icon.height
    ));

    png::write(&icon_path, &icon)?;

    desktop::write_entry(&applications, &wm_class.class, &icon_path)
}

pub fn sync_all(
    conn: &RustConnection,
    root: Window,
    index: &mut Index,
    config: &Config,
    options: &Options,
) -> Result<usize, Error> {
    let mut synced = 0;

    for win in x11::client_list(conn, root)? {
        if sync_window(conn, win, index, config, options)?.is_some() {
            synced += 1;
        }
    }

    Ok(synced)
}
