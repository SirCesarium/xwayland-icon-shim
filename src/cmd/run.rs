use std::io::{Error as IoError, ErrorKind};
use std::os::fd::AsRawFd;
use std::time::{Duration, Instant};

use libc::{POLLIN, poll, pollfd};
use x11rb::connection::Connection;
use x11rb::protocol::Event;
use x11rb::protocol::xproto::{
    ChangeWindowAttributesAux, ConnectionExt, CreateNotifyEvent, EventMask,
};
use x11rb::rust_connection::RustConnection;

use crate::aliases::Aliases;
use crate::config::Config;
use crate::desktop::{self, Index};
use crate::errors::{Error, describe};
use crate::shim::Options;
use crate::{log, shim, x11};

const SWEEP: Duration = Duration::from_secs(3_600);

pub fn run() -> Result<(), Error> {
    let config = Config::load()?;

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

    let mut next_sweep = Instant::now() + SWEEP;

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

            let result = shim::sync_all(&conn, root, &mut index, &config, &aliases, &options).map(drop);

            warn("sweeping open windows", result);

            next_sweep = now + SWEEP;

            continue;
        }

        wait(&conn, next_sweep - now)?;
    }
}

fn wait(conn: &RustConnection, timeout: Duration) -> Result<(), Error> {
    conn.flush()?;

    let mut fd = pollfd {
        fd: conn.stream().as_raw_fd(),
        events: POLLIN,
        revents: 0,
    };

    let millis = timeout.as_millis().min(i32::MAX as u128) as i32;

    // SAFETY: poll only reads the single pollfd we own and writes back its
    // revents, both alive for the whole call, and the count matches the slice.
    let ready = unsafe { poll(&mut fd, 1, millis) };

    if ready >= 0 {
        return Ok(());
    }

    let err = IoError::last_os_error();

    if err.kind() == ErrorKind::Interrupted {
        return Ok(());
    }

    Err(Error::Poll(err))
}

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
