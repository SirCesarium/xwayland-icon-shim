use std::collections::{HashMap, HashSet};
use std::env;
use std::fs::{create_dir_all, read_dir, read_to_string, rename, write};
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use crate::errors::Error;
use crate::xdg;

const MARKER: &str = "X-XWAYLAND-ICON-SHIM";
const GENERATED: &str = "X-XWAYLAND-ICON-SHIM-GENERATED";
const CHECKSUM: &str = "X-XWAYLAND-ICON-SHIM-CHECKSUM";
const FORMAT: &str = "X-XWAYLAND-ICON-SHIM-FORMAT";
const FORMAT_VERSION: u32 = 1;

pub fn write_entry(wm_class: &str, icon: &Path) -> Result<Option<PathBuf>, Error> {
    if wm_class.is_empty() || wm_class.chars().any(char::is_control) {
        return Err(Error::InvalidWmClass(wm_class.to_owned()));
    }

    if !icon.is_absolute() {
        return Err(Error::RelativeIconPath(icon.to_path_buf()));
    }

    let dir = applications_dir()?;
    let name = entry_name(wm_class);
    let target = dir.join(&name);

    let edited = read_optional(&target)?
        .is_some_and(|existing| !is_ours(&existing) || !is_unmodified(&existing));

    if edited {
        return Ok(None);
    }

    create_dir_all(&dir).map_err(|source| Error::Write {
        path: dir.clone(),
        source,
    })?;

    let temp = dir.join(format!(".{name}.tmp"));

    write(&temp, contents(wm_class, icon)).map_err(|source| Error::Write {
        path: temp.clone(),
        source,
    })?;

    rename(&temp, &target).map_err(|source| Error::Write {
        path: target.clone(),
        source,
    })?;

    Ok(Some(target))
}

fn contents(wm_class: &str, icon: &Path) -> String {
    let class = escape(wm_class);
    let icon = escape(&icon.to_string_lossy());
    let generated_at = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|elapsed| elapsed.as_secs())
        .unwrap_or_default();

    let body = format!(
        "[Desktop Entry]\n\
         Type=Application\n\
         Name={class}\n\
         Exec=true\n\
         Icon={icon}\n\
         StartupWMClass={class}\n\
         NoDisplay=true\n\
         {MARKER}=1\n\
         {FORMAT}={FORMAT_VERSION}\n\
         {GENERATED}={generated_at}\n"
    );

    format!("{body}{CHECKSUM}={}\n", checksum(&body))
}

fn escape(value: &str) -> String {
    let mut escaped = String::with_capacity(value.len());

    for ch in value.chars() {
        match ch {
            '\\' => escaped.push_str("\\\\"),
            '\n' => escaped.push_str("\\n"),
            '\t' => escaped.push_str("\\t"),
            '\r' => escaped.push_str("\\r"),
            _ => escaped.push(ch),
        }
    }

    escaped
}

fn unescape(value: &str) -> String {
    let mut plain = String::with_capacity(value.len());
    let mut chars = value.chars();

    while let Some(ch) = chars.next() {
        if ch != '\\' {
            plain.push(ch);
            continue;
        }

        match chars.next() {
            Some('s') => plain.push(' '),
            Some('n') => plain.push('\n'),
            Some('t') => plain.push('\t'),
            Some('r') => plain.push('\r'),
            Some(other) => plain.push(other),
            None => plain.push('\\'),
        }
    }

    plain
}

fn checksum(body: &str) -> String {
    format!("{:08x}", hash(&without_volatile(body)))
}

fn without_volatile(body: &str) -> String {
    body.lines()
        .filter(|line| {
            let line = line.trim_start();

            !line.starts_with(GENERATED) && !line.starts_with(CHECKSUM)
        })
        .collect::<Vec<_>>()
        .join("\n")
}

fn is_unmodified(body: &str) -> bool {
    let prefix = format!("{CHECKSUM}=");

    let Some(stored) = body
        .lines()
        .find_map(|line| line.trim().strip_prefix(&prefix))
    else {
        return true;
    };

    stored.trim() == checksum(body)
}

fn format_version(body: &str) -> Option<u32> {
    let prefix = format!("{FORMAT}=");

    body.lines()
        .find_map(|line| line.trim().strip_prefix(&prefix))
        .and_then(|value| value.trim().parse().ok())
}

fn expired(body: &str, max_age: Option<Duration>) -> bool {
    let Some(max_age) = max_age else {
        return false;
    };

    let prefix = format!("{GENERATED}=");

    let Some(generated) = body
        .lines()
        .find_map(|line| line.trim().strip_prefix(&prefix))
        .and_then(|value| value.trim().parse::<u64>().ok())
    else {
        return true;
    };

    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|elapsed| elapsed.as_secs())
        .unwrap_or_default();

    now.saturating_sub(generated) > max_age.as_secs()
}

pub fn entry_path(wm_class: &str) -> Result<PathBuf, Error> {
    Ok(applications_dir()?.join(entry_name(wm_class)))
}

fn entry_name(wm_class: &str) -> String {
    format!("xwayland-icon-shim-{}.desktop", entry_id(wm_class))
}

pub enum EntryState {
    Missing,
    Current,
    Blocked,
    Stale,
}

pub fn state(wm_class: &str, max_age: Option<Duration>) -> Result<EntryState, Error> {
    let Some(body) = read_optional(&entry_path(wm_class)?)? else {
        return Ok(EntryState::Missing);
    };

    if !is_ours(&body) || !is_unmodified(&body) {
        return Ok(EntryState::Blocked);
    }

    if format_version(&body) != Some(FORMAT_VERSION) || expired(&body, max_age) {
        return Ok(EntryState::Stale);
    }

    Ok(EntryState::Current)
}

pub fn applications_dir() -> Result<PathBuf, Error> {
    Ok(xdg::data_home()?.join("applications"))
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
    Ok(xdg::data_home()?.join("xwayland-icon-shim").join("icons"))
}

pub struct Generated {
    pub class: String,
    pub icon: PathBuf,
    pub path: PathBuf,
}

pub fn generated_entries() -> Result<Vec<Generated>, Error> {
    let mut generated = Vec::new();

    let dir = applications_dir()?;

    let files = match read_dir(&dir) {
        Ok(files) => files,
        Err(source) if source.kind() == ErrorKind::NotFound => return Ok(generated),
        Err(source) => return Err(Error::Read { path: dir, source }),
    };

    for file in files.flatten() {
        let path = file.path();

        if path.extension().and_then(|ext| ext.to_str()) != Some("desktop") {
            continue;
        }

        let Some(body) = read_optional(&path)? else {
            continue;
        };

        if !is_ours(&body) {
            continue;
        }

        let class = body
            .lines()
            .find_map(|line| line.strip_prefix("StartupWMClass="))
            .map(|value| unescape(value.trim()))
            .unwrap_or_default();

        let icon = body
            .lines()
            .find_map(|line| line.strip_prefix("Icon="))
            .map(str::trim)
            .unwrap_or_default();

        generated.push(Generated {
            class,
            icon: PathBuf::from(icon),
            path,
        });
    }

    generated.sort_by_cached_key(|entry| entry.class.to_lowercase());

    Ok(generated)
}

fn is_ours(body: &str) -> bool {
    let marker = format!("{MARKER}=1");

    body.lines().any(|line| line.trim() == marker)
}

pub struct Index {
    dirs: Vec<PathBuf>,
    files: HashMap<PathBuf, Known>,
}

struct Known {
    modified: Option<SystemTime>,
    len: u64,
    id: String,
    startup: Option<String>,
}

impl Index {
    pub fn load() -> Result<Self, Error> {
        let mut index = Self {
            dirs: application_dirs()?,
            files: HashMap::new(),
        };

        index.refresh()?;

        Ok(index)
    }

    pub fn covers(&mut self, wm_class: &str) -> Result<bool, Error> {
        self.refresh()?;

        let needle = wm_class.to_ascii_lowercase();

        Ok(self
            .files
            .values()
            .any(|known| known.id == needle || known.startup.as_deref() == Some(needle.as_str())))
    }

    fn refresh(&mut self) -> Result<(), Error> {
        let mut seen = HashSet::new();

        for dir in &self.dirs {
            let files = match read_dir(dir) {
                Ok(files) => files,
                Err(source) if source.kind() == ErrorKind::NotFound => continue,
                Err(source) => {
                    return Err(Error::Read {
                        path: dir.clone(),
                        source,
                    });
                }
            };

            for file in files {
                let file = file.map_err(|source| Error::Read {
                    path: dir.clone(),
                    source,
                })?;
                let path = file.path();

                if path.extension().and_then(|ext| ext.to_str()) != Some("desktop") {
                    continue;
                }

                seen.insert(path.clone());

                let meta = file.metadata().map_err(|source| Error::Read {
                    path: path.clone(),
                    source,
                })?;

                let modified = meta.modified().ok();

                if self
                    .files
                    .get(&path)
                    .is_some_and(|known| known.modified == modified && known.len == meta.len())
                {
                    continue;
                }

                let Some(body) = read_optional(&path)? else {
                    self.files.remove(&path);
                    continue;
                };

                if is_ours(&body) {
                    self.files.remove(&path);
                    continue;
                }

                let id = path
                    .file_stem()
                    .and_then(|stem| stem.to_str())
                    .unwrap_or_default()
                    .to_ascii_lowercase();

                let startup = body
                    .lines()
                    .find_map(|line| line.strip_prefix("StartupWMClass="))
                    .map(|value| unescape(value.trim()).to_ascii_lowercase());

                self.files.insert(
                    path,
                    Known {
                        modified,
                        len: meta.len(),
                        id,
                        startup,
                    },
                );
            }
        }

        self.files.retain(|path, _| seen.contains(path));

        Ok(())
    }
}

fn read_optional(path: &Path) -> Result<Option<String>, Error> {
    match read_to_string(path) {
        Ok(body) => Ok(Some(body)),
        Err(source) if source.kind() == ErrorKind::NotFound => Ok(None),
        Err(source) => Err(Error::Read {
            path: path.to_path_buf(),
            source,
        }),
    }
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
