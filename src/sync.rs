use std::path::PathBuf;

use x11rb::{protocol::xproto::Window, rust_connection::RustConnection};

use crate::config::Config;
use crate::desktop::{EntryState, Index, Policy};
use crate::errors::Error;
use crate::{desktop, png, x11};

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

pub fn window(
    conn: &RustConnection,
    win: Window,
    index: &mut Index,
    config: &Config,
    options: &Options,
) -> Result<Option<PathBuf>, Error> {
    let Some(wm_class) = x11::wm_class(conn, win)? else {
        return Ok(None);
    };

    if !options.wants(&wm_class) {
        return Ok(None);
    }

    if config.ignores(&wm_class.class) {
        return Ok(None);
    }

    if index.covers(&wm_class.class)? {
        return Ok(None);
    }

    let policy = Policy {
        max_age: config.max_age(),
        force: options.force,
    };

    if !policy.force {
        let state = desktop::state(&wm_class.class, policy.max_age)?;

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

    Ok(Some(desktop::write_entry(
        &wm_class.class,
        &icon_path,
        &policy,
    )?))
}

pub fn all(
    conn: &RustConnection,
    root: Window,
    index: &mut Index,
    config: &Config,
    options: &Options,
) -> Result<usize, Error> {
    let mut synced = 0;

    for win in x11::client_list(conn, root)? {
        if window(conn, win, index, config, options)?.is_some() {
            synced += 1;
        }
    }

    Ok(synced)
}
