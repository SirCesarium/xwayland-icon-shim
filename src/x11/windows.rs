use x11rb::{
    errors::ReplyError,
    protocol::{
        ErrorKind,
        xproto::{AtomEnum, ConnectionExt, MapState, Window},
    },
    rust_connection::RustConnection,
};

use crate::errors::Error;

pub fn client_list(conn: &RustConnection, root: Window) -> Result<Vec<Window>, Error> {
    let atom = conn.intern_atom(false, b"_NET_CLIENT_LIST")?.reply()?.atom;

    let prop = conn
        .get_property(false, root, atom, AtomEnum::WINDOW, 0, u32::MAX)?
        .reply()?;

    match prop.value32() {
        Some(values) => Ok(values.collect()),
        None => mapped_children(conn, root),
    }
}

fn mapped_children(conn: &RustConnection, root: Window) -> Result<Vec<Window>, Error> {
    let children = conn.query_tree(root)?.reply()?.children;

    let mut mapped = Vec::new();

    for win in children {
        let reply = conn.get_window_attributes(win)?.reply();

        let Some(attrs) = per_window(reply)? else {
            continue;
        };

        if attrs.map_state == MapState::VIEWABLE {
            mapped.push(win);
        }
    }

    Ok(mapped)
}

pub struct WmClass {
    pub instance: String,
    pub class: String,
}

pub fn wm_class(conn: &RustConnection, win: Window) -> Result<Option<WmClass>, Error> {
    let reply = conn
        .get_property(
            false,
            win,
            AtomEnum::WM_CLASS,
            AtomEnum::STRING,
            0,
            u32::MAX,
        )?
        .reply();

    let Some(prop) = per_window(reply)? else {
        return Ok(None);
    };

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

const MAX_ICON_PIXELS: usize = 16 * 1024 * 1024;

pub struct Icon {
    pub width: u32,
    pub height: u32,
    pub pixels: Vec<u32>,
}

pub fn icon(conn: &RustConnection, win: Window) -> Result<Option<Icon>, Error> {
    let atom = conn.intern_atom(false, b"_NET_WM_ICON")?.reply()?.atom;

    let reply = conn
        .get_property(false, win, atom, AtomEnum::CARDINAL, 0, u32::MAX)?
        .reply();

    let Some(prop) = per_window(reply)? else {
        return Ok(None);
    };

    let Some(values) = prop.value32() else {
        return Ok(None);
    };

    Ok(largest_icon(values))
}

fn largest_icon(values: impl Iterator<Item = u32>) -> Option<Icon> {
    let values: Vec<u32> = values.collect();

    let mut best: Option<Icon> = None;
    let mut cursor = 0;

    while cursor + 2 <= values.len() {
        let width = values[cursor] as usize;
        let height = values[cursor + 1] as usize;
        let start = cursor + 2;

        let count = width.checked_mul(height)?;

        if width == 0 || height == 0 || count > MAX_ICON_PIXELS {
            break;
        }

        let end = start.checked_add(count)?;
        if end > values.len() {
            break;
        }

        let bigger = best
            .as_ref()
            .is_none_or(|current| count > current.width as usize * current.height as usize);

        if bigger {
            best = Some(Icon {
                width: width as u32,
                height: height as u32,
                pixels: values[start..end].to_vec(),
            });
        }

        cursor = end;
    }

    best
}

pub fn pid(conn: &RustConnection, win: Window) -> Result<Option<u32>, Error> {
    let atom = conn.intern_atom(false, b"_NET_WM_PID")?.reply()?.atom;

    let reply = conn
        .get_property(false, win, atom, AtomEnum::CARDINAL, 0, 1)?
        .reply();

    let Some(prop) = per_window(reply)? else {
        return Ok(None);
    };

    Ok(prop.value32().and_then(|mut values| values.next()))
}

fn per_window<T>(reply: Result<T, ReplyError>) -> Result<Option<T>, Error> {
    match reply {
        Ok(value) => Ok(Some(value)),
        Err(err) if is_gone(&err) => Ok(None),
        Err(err) => Err(err.into()),
    }
}

fn is_gone(err: &ReplyError) -> bool {
    matches!(err, ReplyError::X11Error(err) if err.error_kind == ErrorKind::Window)
}
