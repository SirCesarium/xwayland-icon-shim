use x11rb::connection::Connection;
use x11rb::protocol::Event;
use x11rb::protocol::xproto::{
    ChangeWindowAttributesAux, ConnectionExt, CreateNotifyEvent, EventMask,
};
use x11rb::rust_connection::RustConnection;

use crate::errors::Error;
use crate::{sync, x11};

pub fn run() -> Result<(), Error> {
    let (conn, root) = x11::connect()?;

    conn.change_window_attributes(
        root,
        &ChangeWindowAttributesAux::new().event_mask(EventMask::SUBSTRUCTURE_NOTIFY),
    )?
    .check()?;

    let icon_atom = conn.intern_atom(false, b"_NET_WM_ICON")?.reply()?.atom;
    let wm_class_atom = conn.intern_atom(false, b"WM_CLASS")?.reply()?.atom;

    catch_up(&conn, root);

    eprintln!("watching for XWayland windows");

    loop {
        let event = conn.wait_for_event()?;

        match event {
            Event::CreateNotify(event) => warn("handling new window", created(&conn, &event)),
            Event::PropertyNotify(event)
                if event.atom == icon_atom || event.atom == wm_class_atom =>
            {
                warn(
                    "handling property change",
                    sync::window(&conn, event.window).map(drop),
                );
            }
            _ => {}
        }
    }
}

fn catch_up(conn: &RustConnection, root: u32) {
    warn("syncing open windows", sync::all(conn, root).map(drop));
}

fn created(conn: &RustConnection, event: &CreateNotifyEvent) -> Result<(), Error> {
    if event.override_redirect {
        return Ok(());
    }

    conn.change_window_attributes(
        event.window,
        &ChangeWindowAttributesAux::new().event_mask(EventMask::PROPERTY_CHANGE),
    )?
    .check()?;

    sync::window(conn, event.window).map(drop)
}

fn warn<T>(what: &str, result: Result<T, Error>) {
    if let Err(err) = result {
        eprintln!("{what}: {err}");
    }
}
