//! `list` subcommand.

use crate::errors::Error;
use crate::x11;

/// Prints the currently open `XWayland` windows and their `WM_CLASS` values.
///
/// # Errors
///
/// Returns an error when connecting to X11 or reading window properties fails.
pub fn list() -> Result<(), Error> {
    let (conn, root) = x11::open()?;

    let windows = x11::client_list(&conn, root)?;

    println!("Found {} windows:", windows.len());

    for win in windows {
        let wm_class = x11::wm_class(&conn, win)?;

        println!(
            "  0x{:x} - {}",
            win,
            wm_class.map_or_else(|| "Unnamed".into(), |c| c.instance)
        );
    }

    Ok(())
}
