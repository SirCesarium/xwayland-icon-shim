use crate::errors::Error;
use crate::x11;

pub fn list() -> Result<(), Error> {
    let (conn, root) = x11::connect()?;

    let windows = x11::client_list(&conn, root)?;

    println!("Found {} windows:", windows.len());

    for win in windows {
        let wm_class = x11::wm_class(&conn, win)?;

        println!(
            "  0x{:x} - {}",
            win,
            wm_class
                .map(|c| c.instance)
                .unwrap_or_else(|| "Unnamed".into())
        );
    }

    Ok(())
}
