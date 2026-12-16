//! Reading `WM_CLASS` and `_NET_WM_ICON` from X11 windows.

use x11rb::{
    errors::ReplyError,
    protocol::{
        ErrorKind,
        xproto::{AtomEnum, ConnectionExt, MapState, Window},
    },
    rust_connection::RustConnection,
};

use crate::errors::Error;

/// Returns the windows in `_NET_CLIENT_LIST`, falling back to mapped root children.
///
/// # Errors
///
/// Returns an error when the X11 requests fail.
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

/// The two strings stored in the `WM_CLASS` property.
pub struct WmClass {
    /// Instance name (first string).
    pub instance: String,
    /// Class name (second string, falling back to the instance).
    pub class: String,
}

impl WmClass {
    /// Compares a filter value against both instance and class, ignoring case.
    #[must_use]
    pub fn matches(&self, needle: &str) -> bool {
        let needle = needle.trim();

        self.instance.eq_ignore_ascii_case(needle) || self.class.eq_ignore_ascii_case(needle)
    }
}

/// Reads `WM_CLASS` from a window, returning `None` when it is absent or gone.
///
/// # Errors
///
/// Returns an error when the X11 request fails for a reason other than a destroyed window.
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

/// A decoded icon from `_NET_WM_ICON`.
pub struct Icon {
    /// Width in pixels.
    pub width: u32,
    /// Height in pixels.
    pub height: u32,
    /// Pixels as packed ARGB values, row-major.
    pub pixels: Vec<u32>,
}

/// Reads `_NET_WM_ICON` from a window and returns its largest complete frame.
///
/// # Errors
///
/// Returns an error when the X11 request fails for a reason other than a destroyed window.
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
        let width = values[cursor];
        let height = values[cursor + 1];
        let start = cursor + 2;

        let count = usize::try_from(width)
            .ok()?
            .checked_mul(usize::try_from(height).ok()?)?;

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
                width,
                height,
                pixels: values[start..end].to_vec(),
            });
        }

        cursor = end;
    }

    best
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

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::expect_used)]

    use std::iter::empty;

    use super::{MAX_ICON_PIXELS, WmClass, largest_icon};

    fn values(width: u32, height: u32, pixels: usize) -> Vec<u32> {
        let mut values = vec![width, height];
        values.resize(2 + pixels, 0xff00_0000);

        values
    }

    #[test]
    fn picks_the_largest_available_icon() {
        let mut data = values(16, 16, 256);
        data.extend(values(32, 32, 1024));
        data.extend(values(8, 8, 64));

        let icon = largest_icon(data.into_iter()).unwrap();

        assert_eq!((icon.width, icon.height), (32, 32));
        assert_eq!(icon.pixels.len(), 1024);
    }

    #[test]
    fn keeps_the_last_complete_icon_when_the_next_one_is_cut_short() {
        let mut data = values(16, 16, 256);
        data.extend([32, 32, 0, 0, 0]);

        let icon = largest_icon(data.into_iter()).unwrap();

        assert_eq!((icon.width, icon.height), (16, 16));
    }

    #[test]
    fn ignores_trailing_values_after_a_complete_icon() {
        let mut data = values(16, 16, 256);
        data.extend([7]);

        let icon = largest_icon(data.into_iter()).unwrap();

        assert_eq!((icon.width, icon.height), (16, 16));
    }

    #[test]
    fn rejects_empty_and_degenerate_icons() {
        assert!(largest_icon(empty()).is_none());
        assert!(largest_icon([16].into_iter()).is_none());
        assert!(largest_icon(values(0, 16, 0).into_iter()).is_none());
        assert!(largest_icon(values(16, 0, 0).into_iter()).is_none());
    }

    #[test]
    fn rejects_icons_that_would_exhaust_memory() {
        let mut data = values(16, 16, 256);
        data.extend(values(4097, 4097, 0));

        let icon = largest_icon(data.into_iter()).unwrap();

        assert_eq!((icon.width, icon.height), (16, 16));

        assert!(largest_icon(values(u32::MAX, u32::MAX, 0).into_iter()).is_none());
        assert_eq!(MAX_ICON_PIXELS, 16 * 1024 * 1024);
    }

    #[test]
    fn matches_instance_or_class_without_case() {
        let wm_class = WmClass {
            instance: "Minecraft 1.21.1".into(),
            class: "Minecraft".into(),
        };

        assert!(wm_class.matches("Minecraft 1.21.1"));
        assert!(wm_class.matches("minecraft"));
        assert!(wm_class.matches("  Minecraft\n"));
        assert!(!wm_class.matches("Mine"));
        assert!(!wm_class.matches(""));
    }
}
