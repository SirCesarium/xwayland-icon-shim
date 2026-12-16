//! Decision logic for creating, updating or skipping desktop entries.

use std::path::{Path, PathBuf};

use x11rb::{protocol::xproto::Window, rust_connection::RustConnection};

use crate::aliases::Aliases;
use crate::config::Config;
use crate::desktop::{self, EntryState, Index};
use crate::errors::Error;
use crate::{png, x11};

/// Filters and rewrite behavior passed to a sync run.
pub struct Options {
    /// Process only windows whose `WM_CLASS` matches this value.
    pub class: Option<String>,
    /// Rewrite entries even when they are already up to date.
    pub force: bool,
}

impl Options {
    fn wants(&self, wm_class: &x11::WmClass) -> bool {
        self.class
            .as_deref()
            .is_none_or(|needle| wm_class.matches(needle))
    }
}

/// Generates or updates the desktop entry for a single window.
///
/// Returns the entry path when a file was written. Windows with an existing
/// foreign `.desktop` match, an ignored class, or missing icon data are skipped.
///
/// # Errors
///
/// Returns an error when X11 access, icon encoding or desktop entry writing fails.
pub fn sync_window(
    conn: &RustConnection,
    win: Window,
    index: &mut Index,
    config: &Config,
    aliases: &Aliases,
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
    let alias = aliases.icon_for(&wm_class.class, &wm_class.instance);

    if !options.force {
        let state = desktop::state(&applications, &wm_class.class, config.max_age())?;

        let settled = match state {
            EntryState::Blocked => true,
            EntryState::Current => !needs_rewrite(&applications, &wm_class.class, alias)?,
            EntryState::Missing | EntryState::Stale => false,
        };

        if settled {
            return Ok(None);
        }
    }

    let Some(alias) = alias else {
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

        return desktop::write_entry(&applications, &wm_class.class, &icon_path);
    };

    desktop::write_named_entry(&applications, &wm_class.class, alias)
}

fn needs_rewrite(applications: &Path, class: &str, alias: Option<&str>) -> Result<bool, Error> {
    let Some(current) = desktop::entry_icon(applications, class)? else {
        return Ok(true);
    };

    match alias {
        Some(icon) => Ok(current != icon),
        None => Ok(!Path::new(&current).is_absolute()),
    }
}

/// Syncs every window in `_NET_CLIENT_LIST` and returns how many entries were written.
///
/// # Errors
///
/// Returns an error when listing windows or syncing any window fails.
pub fn sync_all(
    conn: &RustConnection,
    root: Window,
    index: &mut Index,
    config: &Config,
    aliases: &Aliases,
    options: &Options,
) -> Result<usize, Error> {
    let mut synced = 0;

    for win in x11::client_list(conn, root)? {
        if sync_window(conn, win, index, config, aliases, options)?.is_some() {
            synced += 1;
        }
    }

    Ok(synced)
}
