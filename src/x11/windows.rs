use anyhow::{Context, Result};
use x11rb::{
    protocol::xproto::{AtomEnum, ConnectionExt, MapState, Window},
    rust_connection::RustConnection,
};

pub fn client_list(conn: &RustConnection, root: Window) -> Result<Vec<Window>> {
    let atom = conn
        .intern_atom(false, b"_NET_CLIENT_LIST")
        .context("interning _NET_CLIENT_LIST")?
        .reply()
        .context("reading intern_atom reply")?
        .atom;

    let prop = conn
        .get_property(false, root, atom, AtomEnum::WINDOW, 0, u32::MAX)
        .context("reading _NET_CLIENT_LIST")?
        .reply()
        .context("reading _NET_CLIENT_LIST reply")?;

    match prop.value32() {
        Some(values) => Ok(values.collect()),
        None => mapped_children(conn, root),
    }
}

fn mapped_children(conn: &RustConnection, root: Window) -> Result<Vec<Window>> {
    let children = conn
        .query_tree(root)
        .context("querying window tree")?
        .reply()
        .context("reading query_tree reply")?
        .children;

    let mut mapped = Vec::new();

    for win in children {
        let attrs = conn
            .get_window_attributes(win)
            .context("reading window attributes")?
            .reply();

        if let Ok(attrs) = attrs {
            if attrs.map_state == MapState::VIEWABLE {
                mapped.push(win);
            }
        }
    }

    Ok(mapped)
}

pub struct WmClass {
    pub instance: String,
    pub class: String,
}

pub fn wm_class(conn: &RustConnection, win: Window) -> Result<Option<WmClass>> {
    let prop = conn
        .get_property(
            false,
            win,
            AtomEnum::WM_CLASS,
            AtomEnum::STRING,
            0,
            u32::MAX,
        )
        .context("reading WM_CLASS")?
        .reply()
        .context("reading WM_CLASS reply")?;

    let mut parts = prop.value.split(|b| *b == 0).filter(|s| !s.is_empty());

    let Some(instance) = parts.next() else {
        return Ok(None);
    };

    let class = parts.next().unwrap_or(instance);

    Ok(Some(WmClass {
        instance: String::from_utf8_lossy(instance).into_owned(),
        class: String::from_utf8_lossy(class).into_owned(),
    }))
}
