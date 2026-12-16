use crate::errors::Error;
use crate::{desktop, png, x11};

pub fn sync() -> Result<(), Error> {
    let (conn, root) = x11::connect()?;
    let windows = x11::client_list(&conn, root)?;

    let mut synced = 0;

    for window in windows {
        let Some(wm_class) = x11::wm_class(&conn, window)? else {
            continue;
        };

        if desktop::has_match(&wm_class.class)? {
            continue;
        }

        let Some(icon) = x11::icon(&conn, window)? else {
            continue;
        };

        let icon_path = desktop::icons_dir()?.join(format!(
            "{}-{}x{}.png",
            desktop::entry_id(&wm_class.class),
            icon.width,
            icon.height
        ));

        png::write(&icon_path, &icon)?;

        let entry = desktop::write_entry(&wm_class.class, &icon_path)?;

        println!("{} -> {}", wm_class.class, entry.display());

        synced += 1;
    }

    println!("Synced {synced} windows");

    Ok(())
}
