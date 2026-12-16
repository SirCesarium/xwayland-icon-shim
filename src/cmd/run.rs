use x11rb::connection::Connection;
use x11rb::protocol::Event;
use x11rb::protocol::xproto::{
    ChangeWindowAttributesAux, ConnectionExt, CreateNotifyEvent, EventMask,
};
use x11rb::rust_connection::RustConnection;

use crate::desktop::Index;
use crate::errors::{Error, describe};
use crate::{sync, x11};

pub fn run() -> Result<(), Error> {
    let (conn, root) = x11::open()?;

    conn.change_window_attributes(
        root,
        &ChangeWindowAttributesAux::new().event_mask(EventMask::SUBSTRUCTURE_NOTIFY),
    )?
    .check()?;

    let icon_atom = conn.intern_atom(false, b"_NET_WM_ICON")?.reply()?.atom;
    let wm_class_atom = conn.intern_atom(false, b"WM_CLASS")?.reply()?.atom;

    let mut index = Index::load();

    warn(
        "syncing open windows",
        sync::all(&conn, root, &mut index).map(drop),
    );

    eprintln!("watching for XWayland windows");

    loop {
        let event = conn.wait_for_event()?;

        match event {
            Event::CreateNotify(event) => {
                warn("handling new window", created(&conn, &event, &mut index))
            }
            Event::PropertyNotify(event)
                if event.atom == icon_atom || event.atom == wm_class_atom =>
            {
                let result = sync::window(&conn, event.window, &mut index).map(drop);

                warn("handling property change", result);
            }
            _ => {}
        }
    }
}

fn created(
    conn: &RustConnection,
    event: &CreateNotifyEvent,
    index: &mut Index,
) -> Result<(), Error> {
    if event.override_redirect {
        return Ok(());
    }

    conn.change_window_attributes(
        event.window,
        &ChangeWindowAttributesAux::new().event_mask(EventMask::PROPERTY_CHANGE),
    )?
    .check()?;

    sync::window(conn, event.window, index).map(drop)
}

fn warn<T>(what: &str, result: Result<T, Error>) {
    if let Err(err) = result {
        eprintln!("{what}: {}", describe(&err));
    }
}
