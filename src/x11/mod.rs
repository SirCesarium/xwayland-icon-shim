mod windows;

pub use windows::client_list;
pub use windows::wm_class;
pub use windows::WmClass;

use x11rb::{connection::Connection, protocol::xproto::Window, rust_connection::RustConnection};

pub fn connect() -> anyhow::Result<(RustConnection, Window)> {
    let (conn, screen_num) = x11rb::connect(None)?;
    let root = conn.setup().roots[screen_num].root;

    Ok((conn, root))
}
