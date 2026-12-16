use std::env;
use std::fs::{create_dir_all, read_dir, read_to_string, rename, write};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use crate::errors::Error;

const MARKER: &str = "X-XWAYLAND-ICON-SHIM";

pub fn write_entry(wm_class: &str, icon: &Path) -> Result<PathBuf, Error> {
    if wm_class.is_empty() || wm_class.chars().any(char::is_control) {
        return Err(Error::InvalidWmClass(wm_class.to_owned()));
    }

    if !icon.is_absolute() {
        return Err(Error::RelativeIconPath(icon.to_path_buf()));
    }

    let dir = applications_dir()?;
    create_dir_all(&dir).map_err(|source| Error::Write {
        path: dir.clone(),
        source,
    })?;

    let name = format!("xwayland-icon-shim-{}.desktop", entry_id(wm_class));
    let target = dir.join(&name);
    let temp = dir.join(format!(".{name}.tmp"));

    write(&temp, contents(wm_class, icon)).map_err(|source| Error::Write {
        path: temp.clone(),
        source,
    })?;

    rename(&temp, &target).map_err(|source| Error::Write {
        path: target.clone(),
        source,
    })?;

    Ok(target)
}

fn contents(wm_class: &str, icon: &Path) -> String {
    let icon = icon.to_string_lossy();
    let generated_at = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|elapsed| elapsed.as_secs())
        .unwrap_or_default();

    format!(
        "[Desktop Entry]\n\
         Type=Application\n\
         Name={wm_class}\n\
         Icon={icon}\n\
         StartupWMClass={wm_class}\n\
         NoDisplay=true\n\
         {MARKER}=1\n\
         {MARKER}-GENERATED={generated_at}\n"
    )
}

pub fn applications_dir() -> Result<PathBuf, Error> {
    Ok(data_dir()?.join("applications"))
}

pub fn entry_id(wm_class: &str) -> String {
    format!("{}-{:08x}", slug(wm_class), hash(wm_class))
}

fn hash(value: &str) -> u32 {
    let mut hash: u32 = 0x811c_9dc5;

    for byte in value.as_bytes() {
        hash ^= u32::from(*byte);
        hash = hash.wrapping_mul(0x0100_0193);
    }

    hash
}

fn slug(wm_class: &str) -> String {
    let mut slug = String::with_capacity(wm_class.len());
    let mut pending_separator = false;

    for ch in wm_class.chars() {
        if ch.is_ascii_alphanumeric() {
            if pending_separator && !slug.is_empty() {
                slug.push('-');
            }

            slug.push(ch.to_ascii_lowercase());
            pending_separator = false;
        } else {
            pending_separator = true;
        }
    }

    slug
}

pub fn icons_dir() -> Result<PathBuf, Error> {
    Ok(data_dir()?.join("xwayland-icon-shim").join("icons"))
}

pub fn has_match(wm_class: &str) -> Result<bool, Error> {
    let needle = wm_class.to_ascii_lowercase();

    for dir in application_dirs()? {
        let Ok(entries) = read_dir(&dir) else {
            continue;
        };

        for entry in entries.flatten() {
            let path = entry.path();

            if path.extension().and_then(|ext| ext.to_str()) != Some("desktop") {
                continue;
            }

            let Ok(body) = read_to_string(&path) else {
                continue;
            };

            if body
                .lines()
                .any(|line| line.trim() == format!("{MARKER}=1"))
            {
                continue;
            }

            let id_matches = path
                .file_stem()
                .and_then(|stem| stem.to_str())
                .is_some_and(|stem| stem.eq_ignore_ascii_case(&needle));

            let startup_matches = body
                .lines()
                .filter_map(|line| line.strip_prefix("StartupWMClass="))
                .any(|value| value.trim().eq_ignore_ascii_case(&needle));

            if id_matches || startup_matches {
                return Ok(true);
            }
        }
    }

    Ok(false)
}

fn application_dirs() -> Result<Vec<PathBuf>, Error> {
    let mut dirs = vec![applications_dir()?];

    let data_dirs =
        env::var("XDG_DATA_DIRS").unwrap_or_else(|_| "/usr/local/share:/usr/share".into());

    for base in data_dirs.split(':').filter(|base| !base.is_empty()) {
        dirs.push(Path::new(base).join("applications"));
    }

    Ok(dirs)
}

fn data_dir() -> Result<PathBuf, Error> {
    match env::var_os("XDG_DATA_HOME") {
        Some(dir) if !dir.is_empty() => Ok(PathBuf::from(dir)),
        _ => {
            let home = env::var_os("HOME").ok_or(Error::MissingHome)?;
            Ok(PathBuf::from(home).join(".local/share"))
        }
    }
}
