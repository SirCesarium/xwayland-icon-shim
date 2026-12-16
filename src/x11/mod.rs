use x11rb::connect;
use x11rb::{connection::Connection, protocol::xproto::Window, rust_connection::RustConnection};

use crate::errors::Error;

mod windows;

pub use windows::{Icon, WmClass, client_list, icon, wm_class};

pub fn open() -> Result<(RustConnection, Window), Error> {
    let (conn, screen_num) = connect(None)?;
    let root = conn.setup().roots[screen_num].root;

    Ok((conn, root))
}
