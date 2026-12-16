//! Desktop entry generation, validation, checksums and foreign-entry indexing.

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

/// Writes a desktop entry whose icon is an absolute PNG path.
///
/// Returns `None` when an existing entry was edited by the user, so it is left untouched.
///
/// # Errors
///
/// Returns an error when the class is invalid, the icon path is relative, or disk access fails.
pub fn write_entry(dir: &Path, wm_class: &str, icon: &Path) -> Result<Option<PathBuf>, Error> {
    if !icon.is_absolute() {
        return Err(Error::RelativeIconPath(icon.to_path_buf()));
    }

    write_inner(dir, wm_class, &icon.to_string_lossy())
}

/// Writes a desktop entry whose icon is a theme icon name.
///
/// Returns `None` when an existing entry was edited by the user, so it is left untouched.
///
/// # Errors
///
/// Returns an error when the class or icon name is invalid, or disk access fails.
pub fn write_named_entry(dir: &Path, wm_class: &str, icon: &str) -> Result<Option<PathBuf>, Error> {
    if icon.is_empty() || icon.chars().any(char::is_control) {
        return Err(Error::InvalidIconName(icon.to_owned()));
    }

    write_inner(dir, wm_class, icon)
}

fn write_inner(dir: &Path, wm_class: &str, icon: &str) -> Result<Option<PathBuf>, Error> {
    if wm_class.is_empty() || wm_class.chars().any(char::is_control) {
        return Err(Error::InvalidWmClass(wm_class.to_owned()));
    }

    let name = entry_name(wm_class);
    let target = dir.join(&name);

    let edited = read_optional(&target)?
        .is_some_and(|existing| !is_ours(&existing) || !is_unmodified(&existing));

    if edited {
        return Ok(None);
    }

    create_dir_all(dir).map_err(|source| Error::Write {
        path: dir.to_path_buf(),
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

/// Reads the `Icon=` value of an entry, returning `None` when the file or field is absent.
///
/// # Errors
///
/// Returns an error when the entry exists but cannot be read.
pub fn entry_icon(dir: &Path, wm_class: &str) -> Result<Option<String>, Error> {
    let Some(body) = read_optional(&entry_path(dir, wm_class))? else {
        return Ok(None);
    };

    Ok(body
        .lines()
        .find_map(|line| line.strip_prefix("Icon="))
        .map(|value| unescape(value.trim())))
}

fn contents(wm_class: &str, icon: &str) -> String {
    let class = escape(wm_class);
    let icon = escape(icon);
    let generated_at = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs();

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
        .unwrap_or_default()
        .as_secs();

    now.saturating_sub(generated) > max_age.as_secs()
}

/// Returns the desktop entry path for a `WM_CLASS`.
#[must_use]
pub fn entry_path(dir: &Path, wm_class: &str) -> PathBuf {
    dir.join(entry_name(wm_class))
}

fn entry_name(wm_class: &str) -> String {
    format!("xwayland-icon-shim-{}.desktop", entry_id(wm_class))
}

#[derive(Debug, PartialEq, Eq)]
/// Classification of a generated entry, used to decide whether to rewrite it.
pub enum EntryState {
    /// No entry exists yet.
    Missing,
    /// The entry is ours, unmodified, current format and not expired.
    Current,
    /// The file exists but is not ours or was edited by the user.
    Blocked,
    /// The entry is ours but expired or written in an older format.
    Stale,
}

/// Classifies the entry for a `WM_CLASS` as missing, current, blocked or stale.
///
/// # Errors
///
/// Returns an error when the entry exists but cannot be read.
pub fn state(dir: &Path, wm_class: &str, max_age: Option<Duration>) -> Result<EntryState, Error> {
    let Some(body) = read_optional(&entry_path(dir, wm_class))? else {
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

/// Returns `$XDG_DATA_HOME/applications`, where generated entries are written.
///
/// # Errors
///
/// Returns an error when `HOME` is not set and `XDG_DATA_HOME` is absent.
pub fn applications_dir() -> Result<PathBuf, Error> {
    Ok(xdg::data_home()?.join("applications"))
}

/// Builds the stable identifier used for entry and icon file names.
#[must_use]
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

/// Returns the directory where extracted icon PNGs are stored.
///
/// # Errors
///
/// Returns an error when `HOME` is not set and `XDG_DATA_HOME` is absent.
pub fn icons_dir() -> Result<PathBuf, Error> {
    Ok(xdg::data_home()?.join("xwayland-icon-shim").join("icons"))
}

/// A desktop entry generated by this tool.
pub struct Generated {
    /// `WM_CLASS` stored in `StartupWMClass`.
    pub class: String,
    /// `Icon=` value, either a theme name or an absolute path.
    pub icon: PathBuf,
    /// Path of the `.desktop` file.
    pub path: PathBuf,
}

/// Lists the entries generated by this tool in `dir`, sorted by `WM_CLASS`.
///
/// # Errors
///
/// Returns an error when the directory or an entry cannot be read.
pub fn generated_entries(dir: &Path) -> Result<Vec<Generated>, Error> {
    let mut generated = Vec::new();

    let files = match read_dir(dir) {
        Ok(files) => files,
        Err(source) if source.kind() == ErrorKind::NotFound => return Ok(generated),
        Err(source) => {
            return Err(Error::Read {
                path: dir.to_path_buf(),
                source,
            });
        }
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
            .map_or_else(String::new, |value| unescape(value.trim()));

        let icon = body
            .lines()
            .find_map(|line| line.strip_prefix("Icon="))
            .map_or("", str::trim);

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

/// Cache of foreign desktop entries used to detect classes that already have icons.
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
    /// Builds an index over the given application directories.
    ///
    /// # Errors
    ///
    /// Returns an error when an application directory cannot be read.
    pub fn load(dirs: Vec<PathBuf>) -> Result<Self, Error> {
        let mut index = Self {
            dirs,
            files: HashMap::new(),
        };

        index.refresh()?;

        Ok(index)
    }

    /// Refreshes the index and reports whether a foreign entry already covers `wm_class`.
    ///
    /// # Errors
    ///
    /// Returns an error when an application directory cannot be read.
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

/// Returns the application directories to scan for existing desktop entries.
///
/// # Errors
///
/// Returns an error when the user applications directory cannot be resolved.
pub fn application_dirs() -> Result<Vec<PathBuf>, Error> {
    let mut dirs = vec![applications_dir()?];

    let data_dirs =
        env::var("XDG_DATA_DIRS").unwrap_or_else(|_| "/usr/local/share:/usr/share".into());

    for base in data_dirs.split(':').filter(|base| !base.is_empty()) {
        dirs.push(Path::new(base).join("applications"));
    }

    Ok(dirs)
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::expect_used)]

    use std::fs::{
        Permissions, metadata, read_dir, read_to_string, remove_file, set_permissions, write,
    };
    use std::os::unix::fs::PermissionsExt;
    use std::path::{Path, PathBuf};
    use std::thread::sleep;
    use std::time::{Duration, SystemTime, UNIX_EPOCH};

    use super::{
        CHECKSUM, EntryState, FORMAT, GENERATED, Index, contents, entry_id, escape, expired,
        generated_entries, is_unmodified, state, unescape, write_entry,
    };
    use crate::errors::Error;
    use crate::test_support::TempDir;

    fn icon() -> PathBuf {
        PathBuf::from("/icons/test.png")
    }

    fn now() -> u64 {
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_secs()
    }

    fn generation(body: &str, seconds: u64) -> String {
        body.lines()
            .map(|line| {
                if line.starts_with(GENERATED) {
                    format!("{GENERATED}={seconds}")
                } else {
                    line.to_owned()
                }
            })
            .collect::<Vec<_>>()
            .join("\n")
    }

    fn without(body: &str, key: &str) -> String {
        body.lines()
            .filter(|line| !line.starts_with(key))
            .collect::<Vec<_>>()
            .join("\n")
    }

    fn drop_read_permission(path: &Path) -> bool {
        let mut permissions = metadata(path).unwrap().permissions();

        permissions.set_mode(0o000);

        set_permissions(path, permissions).unwrap();

        read_to_string(path).is_err()
    }

    fn restore_permissions(path: &Path) {
        set_permissions(path, Permissions::from_mode(0o644)).unwrap();
    }

    #[test]
    fn rejects_classes_that_cannot_be_written() {
        let dir = TempDir::new();

        for class in ["", "line\nbreak", "bell\u{7}", "tab\there"] {
            let result = write_entry(dir.path(), class, &icon());

            assert!(
                matches!(result, Err(Error::InvalidWmClass(_))),
                "{class:?} should have been rejected"
            );
        }
    }

    #[test]
    fn rejects_relative_icon_paths() {
        let dir = TempDir::new();

        let result = write_entry(dir.path(), "ShimTest", Path::new("icons/test.png"));

        assert!(matches!(result, Err(Error::RelativeIconPath(_))));
    }

    #[test]
    fn writes_a_valid_entry() {
        let dir = TempDir::new();

        let path = write_entry(dir.path(), "ShimTest", &icon())
            .unwrap()
            .unwrap();
        let body = read_to_string(&path).unwrap();

        assert!(body.starts_with("[Desktop Entry]\n"));
        assert!(body.contains("\nName=ShimTest\n"));
        assert!(body.contains("\nStartupWMClass=ShimTest\n"));
        assert!(body.contains("\nIcon=/icons/test.png\n"));
        assert!(body.contains("\nNoDisplay=true\n"));
        assert!(body.contains("\nExec=true\n"));
        assert!(body.contains(&format!("\n{CHECKSUM}=")));
    }

    #[test]
    fn leaves_no_temporary_file_behind() {
        let dir = TempDir::new();

        write_entry(dir.path(), "ShimTest", &icon()).unwrap();

        let leftovers = read_dir(dir.path())
            .unwrap()
            .flatten()
            .filter(|file| file.path().extension().and_then(|ext| ext.to_str()) == Some("tmp"))
            .count();

        assert_eq!(leftovers, 0);
    }

    #[test]
    fn never_rewrites_an_entry_the_user_edited() {
        let dir = TempDir::new();

        let path = write_entry(dir.path(), "ShimTest", &icon())
            .unwrap()
            .unwrap();

        let edited = read_to_string(&path)
            .unwrap()
            .replace("Name=ShimTest", "Name=Tocado");

        write(&path, &edited).unwrap();

        assert!(
            write_entry(dir.path(), "ShimTest", &icon())
                .unwrap()
                .is_none()
        );

        assert_eq!(read_to_string(&path).unwrap(), edited);
    }

    #[test]
    fn recreates_an_entry_that_was_deleted() {
        let dir = TempDir::new();

        let path = write_entry(dir.path(), "ShimTest", &icon())
            .unwrap()
            .unwrap();

        remove_file(&path).unwrap();

        let again = write_entry(dir.path(), "ShimTest", &icon()).unwrap();

        assert_eq!(again, Some(path.clone()));
        assert!(read_to_string(&path).unwrap().contains("\nName=ShimTest\n"));
    }

    #[test]
    fn adopts_an_entry_from_a_previous_format() {
        let dir = TempDir::new();

        let path = write_entry(dir.path(), "ShimTest", &icon())
            .unwrap()
            .unwrap();
        let legacy = without(&without(&read_to_string(&path).unwrap(), CHECKSUM), FORMAT);

        write(&path, &legacy).unwrap();

        assert!(matches!(
            state(dir.path(), "ShimTest", None).unwrap(),
            EntryState::Stale
        ));

        assert!(
            write_entry(dir.path(), "ShimTest", &icon())
                .unwrap()
                .is_some()
        );

        assert!(is_unmodified(&read_to_string(&path).unwrap()));
    }

    #[test]
    fn checksum_catches_any_edit_but_the_volatile_keys() {
        let body = contents("ShimTest", &icon().to_string_lossy());

        assert!(is_unmodified(&body));

        for tampered in [
            body.replace("NoDisplay=true", "NoDisplay=false"),
            body.replace("Name=ShimTest", "Name=Other"),
            body.replace("/icons/test.png", "/icons/other.png"),
            format!("{body}X-Extra=1\n"),
            without(&body, "Exec"),
        ] {
            assert_ne!(tampered, body);
            assert!(!is_unmodified(&tampered), "{tampered:?} was accepted");
        }

        assert!(is_unmodified(&generation(&body, now() + 1_000)));
    }

    #[test]
    fn expiration_respects_the_boundary_and_garbage() {
        let body = contents("ShimTest", &icon().to_string_lossy());
        let fresh = generation(&body, now());

        assert!(!expired(&fresh, Some(Duration::ZERO)));
        assert!(!expired(&fresh, None));

        assert!(expired(
            &generation(&body, now().saturating_sub(1)),
            Some(Duration::ZERO)
        ));

        assert!(!expired(&generation(&body, now().saturating_sub(1)), None));

        assert!(expired(
            &without(&body, GENERATED),
            Some(Duration::from_secs(24 * 60 * 60))
        ));

        let garbage = body.lines().map(|line| {
            if line.starts_with(GENERATED) {
                format!("{GENERATED}=not-a-number")
            } else {
                line.to_owned()
            }
        });

        assert!(expired(
            &garbage.collect::<Vec<_>>().join("\n"),
            Some(Duration::ZERO)
        ));
    }

    #[test]
    fn state_separates_the_four_kinds_of_entry() {
        let dir = TempDir::new();
        let day = Duration::from_secs(24 * 60 * 60);

        assert_eq!(
            state(dir.path(), "ShimTest", None).unwrap(),
            EntryState::Missing
        );

        let path = write_entry(dir.path(), "ShimTest", &icon())
            .unwrap()
            .unwrap();

        assert_eq!(
            state(dir.path(), "ShimTest", None).unwrap(),
            EntryState::Current
        );

        let body = read_to_string(&path).unwrap();

        write(&path, generation(&body, now().saturating_sub(86_000))).unwrap();

        assert_eq!(
            state(dir.path(), "ShimTest", Some(day)).unwrap(),
            EntryState::Current
        );

        write(&path, generation(&body, now().saturating_sub(90_000))).unwrap();

        assert_eq!(
            state(dir.path(), "ShimTest", Some(day)).unwrap(),
            EntryState::Stale
        );

        let downgraded =
            without(&body, CHECKSUM).replace(&format!("{FORMAT}=1"), &format!("{FORMAT}=0"));

        write(&path, downgraded).unwrap();

        assert_eq!(
            state(dir.path(), "ShimTest", None).unwrap(),
            EntryState::Stale
        );

        write(&path, body.replace("Name=ShimTest", "Name=Tocado")).unwrap();

        assert_eq!(
            state(dir.path(), "ShimTest", None).unwrap(),
            EntryState::Blocked
        );
    }

    #[test]
    fn escapes_round_trip_through_the_file() {
        let dir = TempDir::new();
        let class = "Shim\\Test;with=equals and ñ";

        assert_eq!(unescape(&escape(class)), class);

        let path = write_entry(dir.path(), class, &icon()).unwrap().unwrap();
        let body = read_to_string(&path).unwrap();

        assert!(body.contains("\nName=Shim\\\\Test;with=equals and ñ\n"));

        let entries = generated_entries(dir.path()).unwrap();

        assert_eq!(entries[0].class, class);
    }

    #[test]
    fn entry_ids_are_stable_and_disambiguate_slugs() {
        assert_eq!(entry_id("Minecraft 1.21.1"), "minecraft-1-21-1-4034c40f");
        assert_eq!(entry_id("ShimTest"), "shimtest-be0894cc");
        assert_eq!(entry_id("ShimTest"), entry_id("ShimTest"));

        assert_ne!(entry_id("A B"), entry_id("A/B"));
        assert_ne!(entry_id("A B"), entry_id("a_b"));
    }

    #[test]
    fn generated_entries_lists_only_ours_and_unescapes_them() {
        let dir = TempDir::new();

        write_entry(dir.path(), "Zeta", &icon()).unwrap();
        write_entry(dir.path(), "alpha\\one", &icon()).unwrap();

        write(
            dir.path().join("foreign.desktop"),
            "[Desktop Entry]\nType=Application\nName=Foreign\nExec=true\n",
        )
        .unwrap();

        write(dir.path().join("notes.txt"), "not a desktop entry").unwrap();

        let entries = generated_entries(dir.path()).unwrap();

        let classes: Vec<&str> = entries.iter().map(|entry| entry.class.as_str()).collect();

        assert_eq!(classes, ["alpha\\one", "Zeta"]);
        assert!(entries[0].icon.ends_with("test.png"));
        assert_eq!(entries[0].path.extension().unwrap(), "desktop");
    }

    #[test]
    fn detects_in_place_edits_of_foreign_entries() {
        let dir = TempDir::new();
        let path = dir.path().join("otra.desktop");

        write(&path, "StartupWMClass=OtraApp\n").unwrap();

        let mut index = Index::load(vec![dir.path().to_path_buf()]).unwrap();

        assert!(index.covers("OtraApp").unwrap());
        assert!(!index.covers("ShimApp").unwrap());

        sleep(Duration::from_millis(20));

        write(&path, "StartupWMClass=ShimApp\n").unwrap();

        assert!(index.covers("ShimApp").unwrap());
        assert!(!index.covers("OtraApp").unwrap());
    }

    #[test]
    fn index_matches_ids_classes_and_ignores_our_own_entries() {
        let dir = TempDir::new();

        write(
            dir.path().join("Slack.desktop"),
            "StartupWMClass=SlackDesktop\n",
        )
        .unwrap();

        let mut index = Index::load(vec![dir.path().to_path_buf()]).unwrap();

        assert!(index.covers("slack").unwrap());
        assert!(index.covers("slackdesktop").unwrap());
        assert!(!index.covers("Slack Desktop").unwrap());

        write_entry(dir.path(), "ShimTest", &icon()).unwrap();

        assert!(!index.covers("ShimTest").unwrap());
    }

    #[test]
    fn index_tolerates_missing_directories_and_reads_every_dir() {
        let first = TempDir::new();
        let second = TempDir::new();

        write(
            second.path().join("remote.desktop"),
            "StartupWMClass=RemoteApp\n",
        )
        .unwrap();

        let mut index = Index::load(vec![
            first.path().join("does-not-exist"),
            second.path().to_path_buf(),
        ])
        .unwrap();

        assert!(index.covers("RemoteApp").unwrap());
        assert!(!index.covers("Other").unwrap());
    }

    #[test]
    fn permission_denied_is_an_error_not_a_missing_file() {
        let dir = TempDir::new();

        let path = write_entry(dir.path(), "ShimTest", &icon())
            .unwrap()
            .unwrap();

        if !drop_read_permission(&path) {
            return;
        }

        assert!(matches!(
            state(dir.path(), "ShimTest", None),
            Err(Error::Read { .. })
        ));

        assert!(matches!(
            write_entry(dir.path(), "ShimTest", &icon()),
            Err(Error::Read { .. })
        ));

        assert!(matches!(
            generated_entries(dir.path()),
            Err(Error::Read { .. })
        ));

        assert!(matches!(
            Index::load(vec![dir.path().to_path_buf()]),
            Err(Error::Read { .. })
        ));

        restore_permissions(&path);
    }
}
