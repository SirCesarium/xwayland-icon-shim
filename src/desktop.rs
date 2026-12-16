use std::collections::HashSet;
use std::env;
use std::fs::{create_dir_all, metadata, read_dir, read_to_string, rename, write};
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use crate::errors::Error;
use crate::xdg;

const MARKER: &str = "X-XWAYLAND-ICON-SHIM";
const GENERATED: &str = "X-XWAYLAND-ICON-SHIM-GENERATED";
const CHECKSUM: &str = "X-XWAYLAND-ICON-SHIM-CHECKSUM";
const FORMAT: &str = "X-XWAYLAND-ICON-SHIM-FORMAT";
const FORMAT_VERSION: u32 = 1;

pub struct Policy {
    pub max_age: Option<Duration>,
    pub force: bool,
}

pub fn write_entry(wm_class: &str, icon: &Path, policy: &Policy) -> Result<PathBuf, Error> {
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

    let name = entry_name(wm_class);
    let target = dir.join(&name);
    let temp = dir.join(format!(".{name}.tmp"));

    let body = contents(wm_class, icon);

    if let Ok(existing) = read_to_string(&target) {
        let identical = without_generated(&existing) == without_generated(&body);

        if identical && !policy.force && !expired(&existing, policy.max_age) {
            return Ok(target);
        }

        if !is_ours(&existing) || !is_unmodified(&existing) {
            return Ok(target);
        }
    }

    write(&temp, body).map_err(|source| Error::Write {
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

    let body = format!(
        "[Desktop Entry]\n\
         Type=Application\n\
         Name={wm_class}\n\
         Exec=true\n\
         Icon={icon}\n\
         StartupWMClass={wm_class}\n\
         NoDisplay=true\n\
         {MARKER}=1\n\
         {FORMAT}={FORMAT_VERSION}\n\
         {GENERATED}={generated_at}\n"
    );

    format!("{body}{CHECKSUM}={}\n", checksum(&body))
}

fn checksum(body: &str) -> String {
    format!("{:08x}", hash(&without_volatile(body)))
}

fn without_generated(body: &str) -> String {
    body.lines()
        .filter(|line| !line.trim_start().starts_with(GENERATED))
        .collect::<Vec<_>>()
        .join("\n")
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
    let Ok(body) = read_to_string(entry_path(wm_class)?) else {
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

    let Ok(files) = read_dir(applications_dir()?) else {
        return Ok(generated);
    };

    for file in files.flatten() {
        let path = file.path();

        if path.extension().and_then(|ext| ext.to_str()) != Some("desktop") {
            continue;
        }

        let Ok(body) = read_to_string(&path) else {
            continue;
        };

        if !is_ours(&body) {
            continue;
        }

        let class = body
            .lines()
            .find_map(|line| line.strip_prefix("StartupWMClass="))
            .map(str::trim)
            .unwrap_or_default()
            .to_owned();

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
    ids: HashSet<String>,
    startup_classes: HashSet<String>,
    dirs: Vec<PathBuf>,
    stamps: Vec<Option<SystemTime>>,
}

impl Index {
    pub fn load() -> Self {
        let mut index = Self {
            ids: HashSet::new(),
            startup_classes: HashSet::new(),
            dirs: application_dirs().unwrap_or_default(),
            stamps: Vec::new(),
        };

        index.stamps = index.directory_stamps();
        index.rescan();

        index
    }

    pub fn covers(&mut self, wm_class: &str) -> bool {
        self.refresh();

        let needle = wm_class.to_ascii_lowercase();

        self.ids.contains(&needle) || self.startup_classes.contains(&needle)
    }

    fn refresh(&mut self) {
        let stamps = self.directory_stamps();

        if stamps == self.stamps {
            return;
        }

        self.stamps = stamps;
        self.rescan();
    }

    fn directory_stamps(&self) -> Vec<Option<SystemTime>> {
        self.dirs.iter().map(|dir| modified(dir)).collect()
    }

    fn rescan(&mut self) {
        self.ids.clear();
        self.startup_classes.clear();

        for dir in &self.dirs {
            let Ok(entries) = read_dir(dir) else {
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

                if is_ours(&body) {
                    continue;
                }

                if let Some(stem) = path.file_stem().and_then(|stem| stem.to_str()) {
                    self.ids.insert(stem.to_ascii_lowercase());
                }

                for value in body
                    .lines()
                    .filter_map(|line| line.strip_prefix("StartupWMClass="))
                {
                    self.startup_classes
                        .insert(value.trim().to_ascii_lowercase());
                }
            }
        }
    }
}

fn modified(dir: &Path) -> Option<SystemTime> {
    metadata(dir).and_then(|meta| meta.modified()).ok()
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
