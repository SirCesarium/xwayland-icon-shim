use x11rb::{connection::Connection, protocol::xproto::Window, rust_connection::RustConnection};

use crate::errors::Error;

mod windows;

pub use windows::{Icon, WmClass, client_list, icon, pid, wm_class};

pub fn connect() -> Result<(RustConnection, Window), Error> {
    let (conn, screen_num) = x11rb::connect(None)?;
    let root = conn.setup().roots[screen_num].root;

    Ok((conn, root))
}
