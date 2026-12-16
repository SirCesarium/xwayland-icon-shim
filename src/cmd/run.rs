//! `run` subcommand: the long-running daemon.

use std::fs::metadata;
use std::io::{Error as IoError, ErrorKind};
use std::os::fd::AsRawFd;
use std::path::Path;
use std::ptr::from_mut;
use std::time::{Duration, Instant, SystemTime};

use libc::{POLLIN, poll, pollfd};
use x11rb::connection::Connection;
use x11rb::protocol::Event;
use x11rb::protocol::xproto::{
    ChangeWindowAttributesAux, ConnectionExt, CreateNotifyEvent, EventMask,
};
use x11rb::rust_connection::RustConnection;

use crate::aliases::{self, Aliases};
use crate::config::{self, Config};
use crate::desktop::{self, Index};
use crate::errors::{Error, describe};
use crate::shim::Options;
use crate::{log, shim, x11};

const SWEEP: Duration = Duration::from_secs(3_600);
const RELOAD: Duration = Duration::from_secs(1);

/// Runs the daemon loop: watches X11 events, reloads config, and sweeps hourly.
///
/// # Errors
///
/// Returns an error when configuration loading, X11 setup or event handling fails.
pub fn run() -> Result<(), Error> {
    let mut config = Config::load()?;
    let mut aliases = Aliases::load()?;

    log::set(config.log_level);

    let (conn, root) = x11::open()?;

    conn.change_window_attributes(
        root,
        &ChangeWindowAttributesAux::new().event_mask(EventMask::SUBSTRUCTURE_NOTIFY),
    )?
    .check()?;

    let icon_atom = conn.intern_atom(false, b"_NET_WM_ICON")?.reply()?.atom;
    let wm_class_atom = conn.intern_atom(false, b"WM_CLASS")?.reply()?.atom;

    let mut index = Index::load(desktop::application_dirs()?)?;
    let options = Options {
        class: None,
        force: false,
    };

    warn(
        "syncing open windows",
        shim::sync_all(&conn, root, &mut index, &config, &aliases, &options).map(drop),
    );

    log::info(format_args!("watching for XWayland windows"));

    let mut stamps = Stamps::read()?;
    let mut next_sweep = Instant::now() + SWEEP;
    let mut next_reload = Instant::now() + RELOAD;

    loop {
        if let Some(event) = conn.poll_for_event()? {
            handle(
                &conn,
                event,
                &mut index,
                &config,
                &aliases,
                &options,
                icon_atom,
                wm_class_atom,
            );

            continue;
        }

        let now = Instant::now();

        if now >= next_sweep {
            log::debug(format_args!("sweeping open windows"));

            let result =
                shim::sync_all(&conn, root, &mut index, &config, &aliases, &options).map(drop);

            warn("sweeping open windows", result);

            next_sweep = now + SWEEP;

            continue;
        }

        if now >= next_reload {
            if reload(&mut config, &mut aliases, &mut stamps)? {
                log::info(format_args!("config reloaded"));

                let result =
                    shim::sync_all(&conn, root, &mut index, &config, &aliases, &options).map(drop);

                warn("resyncing after reload", result);
            }

            next_reload = now + RELOAD;

            continue;
        }

        wait(&conn, next_sweep.min(next_reload) - now)?;
    }
}

#[derive(PartialEq, Eq)]
struct Stamps {
    config: Option<(Option<SystemTime>, u64)>,
    aliases: Option<(Option<SystemTime>, u64)>,
}

impl Stamps {
    fn read() -> Result<Self, Error> {
        Ok(Self {
            config: stamp(&config::path()?)?,
            aliases: stamp(&aliases::path()?)?,
        })
    }
}

fn stamp(path: &Path) -> Result<Option<(Option<SystemTime>, u64)>, Error> {
    match metadata(path) {
        Ok(meta) => Ok(Some((meta.modified().ok(), meta.len()))),
        Err(source) if source.kind() == ErrorKind::NotFound => Ok(None),
        Err(source) => Err(Error::Read {
            path: path.to_path_buf(),
            source,
        }),
    }
}

fn reload(config: &mut Config, aliases: &mut Aliases, stamps: &mut Stamps) -> Result<bool, Error> {
    if Stamps::read()? == *stamps {
        return Ok(false);
    }

    match Config::load() {
        Ok(loaded) => {
            log::set(loaded.log_level);
            *config = loaded;
        }
        Err(err) => log::warn(format_args!("reloading config: {}", describe(&err))),
    }

    match Aliases::load() {
        Ok(loaded) => *aliases = loaded,
        Err(err) => log::warn(format_args!("reloading aliases: {}", describe(&err))),
    }

    *stamps = Stamps::read()?;

    Ok(true)
}

fn wait(conn: &RustConnection, timeout: Duration) -> Result<(), Error> {
    conn.flush()?;

    let mut fd = pollfd {
        fd: conn.stream().as_raw_fd(),
        events: POLLIN,
        revents: 0,
    };

    let millis = i32::try_from(timeout.as_millis()).unwrap_or(i32::MAX);

    // SAFETY: poll only reads the single pollfd we own and writes back its
    // revents, both alive for the whole call, and the count matches the slice.
    let ready = unsafe { poll(from_mut(&mut fd), 1, millis) };

    if ready >= 0 {
        return Ok(());
    }

    let err = IoError::last_os_error();

    if err.kind() == ErrorKind::Interrupted {
        return Ok(());
    }

    Err(Error::Poll(err))
}

#[allow(clippy::needless_pass_by_value)]
fn handle(
    conn: &RustConnection,
    event: Event,
    index: &mut Index,
    config: &Config,
    aliases: &Aliases,
    options: &Options,
    icon_atom: u32,
    wm_class_atom: u32,
) {
    match event {
        Event::CreateNotify(event) => {
            log::debug(format_args!("created window {:#x}", event.window));

            let result = created(conn, &event, index, config, aliases, options);

            warn("handling new window", result);
        }
        Event::MapNotify(event) if !event.override_redirect => {
            log::debug(format_args!("mapped window {:#x}", event.window));

            let result =
                shim::sync_window(conn, event.window, index, config, aliases, options).map(drop);

            warn("handling mapped window", result);
        }
        Event::PropertyNotify(event) if event.atom == icon_atom || event.atom == wm_class_atom => {
            let atom = if event.atom == icon_atom {
                "_NET_WM_ICON"
            } else {
                "WM_CLASS"
            };

            log::debug(format_args!("{atom} changed on {:#x}", event.window));

            let result =
                shim::sync_window(conn, event.window, index, config, aliases, options).map(drop);

            warn("handling property change", result);
        }
        _ => {}
    }
}

fn created(
    conn: &RustConnection,
    event: &CreateNotifyEvent,
    index: &mut Index,
    config: &Config,
    aliases: &Aliases,
    options: &Options,
) -> Result<(), Error> {
    if event.override_redirect {
        return Ok(());
    }

    conn.change_window_attributes(
        event.window,
        &ChangeWindowAttributesAux::new().event_mask(EventMask::PROPERTY_CHANGE),
    )?
    .check()?;

    shim::sync_window(conn, event.window, index, config, aliases, options).map(drop)
}

fn warn<T>(what: &str, result: Result<T, Error>) {
    if let Err(err) = result {
        log::warn(format_args!("{what}: {}", describe(&err)));
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::expect_used)]

    use std::fs::write;
    use std::path::Path;

    use super::stamp;
    use crate::test_support::TempDir;

    #[test]
    fn stamp_distinguishes_missing_present_and_changed_files() {
        let dir = TempDir::new();
        let path = dir.path().join("config.toml");

        assert_eq!(stamp(&path).unwrap(), None);

        write(&path, "a").unwrap();
        let first = stamp(&path).unwrap();

        assert!(first.is_some());

        write(&path, "ab").unwrap();
        let second = stamp(&path).unwrap();

        assert_ne!(first, second);
        assert_eq!(second.unwrap().1, 2);
        assert_eq!(stamp(Path::new("/nonexistent/x")).unwrap(), None);
    }
}
