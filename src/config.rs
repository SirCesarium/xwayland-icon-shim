//! Configuration loading, defaults and validation.

use std::fmt::{self, Display, Formatter};
use std::fs::{create_dir_all, read_to_string, write};
use std::path::PathBuf;
use std::time::Duration;

use serde::Deserialize;
use toml::de::Error as TomlError;
use toml::from_str;

use crate::errors::Error;
use crate::xdg;

const NAME: &str = "xwayland-icon-shim";
const TEMPLATE: &str = "\
# WM_CLASS values that never get an entry, for windows that only exist while
# another app starts up.
ignore = []

# Rewrite an entry once it is this many days old.
# 0 = entries never expire
ttl_days = 30

# How much the daemon logs: error, warn, info or debug.
log_level = \"info\"
";

#[derive(Debug, Deserialize)]
#[serde(default, deny_unknown_fields)]
/// User configuration loaded from `config.toml`.
pub struct Config {
    /// `WM_CLASS` values that never receive an entry.
    pub ignore: Vec<String>,
    /// Days before an entry is considered stale; `0` disables expiry.
    pub ttl_days: u64,
    /// Minimum level printed to stderr.
    pub log_level: LogLevel,
}

#[derive(Debug, Deserialize, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
#[serde(rename_all = "lowercase")]
/// Log verbosity levels accepted in `config.toml`.
pub enum LogLevel {
    /// Only errors are printed.
    Error,
    /// Errors and warnings are printed.
    Warn,
    /// Errors, warnings and informational messages are printed.
    Info,
    /// Everything, including debug messages, is printed.
    Debug,
}

impl Display for LogLevel {
    fn fmt(&self, formatter: &mut Formatter) -> fmt::Result {
        let name = match self {
            Self::Error => "error",
            Self::Warn => "warn",
            Self::Info => "info",
            Self::Debug => "debug",
        };

        formatter.write_str(name)
    }
}

impl Default for Config {
    fn default() -> Self {
        Self {
            ignore: Vec::new(),
            ttl_days: 30,
            log_level: LogLevel::Info,
        }
    }
}

impl Config {
    /// Loads `config.toml`, creating a commented template when it does not exist.
    ///
    /// # Errors
    ///
    /// Returns an error when the file cannot be created or read, or when its TOML is invalid.
    pub fn load() -> Result<Self, Error> {
        let path = path()?;

        if !path.exists() {
            write_template(&path)?;
        }

        let body = read_to_string(&path).map_err(|source| Error::Read {
            path: path.clone(),
            source,
        })?;

        from_str(&body).map_err(|source: TomlError| Error::Parse { path, source })
    }

    /// Reports whether a `WM_CLASS` is listed in `ignore`, case-insensitively.
    #[must_use]
    pub fn ignores(&self, wm_class: &str) -> bool {
        self.ignore
            .iter()
            .any(|ignored| ignored.eq_ignore_ascii_case(wm_class.trim()))
    }

    /// Returns the entry lifetime, or `None` when entries never expire.
    #[must_use]
    pub fn max_age(&self) -> Option<Duration> {
        (self.ttl_days > 0).then_some(Duration::from_secs(self.ttl_days * 86_400))
    }
}

/// Returns the path of `config.toml` under the XDG config directory.
///
/// # Errors
///
/// Returns an error when `HOME` is not set and `XDG_CONFIG_HOME` is absent.
pub fn path() -> Result<PathBuf, Error> {
    Ok(xdg::config_home()?.join(NAME).join("config.toml"))
}

fn write_template(path: &PathBuf) -> Result<(), Error> {
    if let Some(parent) = path.parent() {
        create_dir_all(parent).map_err(|source| Error::Write {
            path: parent.to_path_buf(),
            source,
        })?;
    }

    write(path, TEMPLATE).map_err(|source| Error::Write {
        path: path.clone(),
        source,
    })
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::expect_used)]

    use std::fs::read_to_string;
    use std::time::Duration;

    use toml::from_str;

    use super::{Config, LogLevel, TEMPLATE, write_template};
    use crate::test_support::TempDir;

    #[test]
    fn an_empty_file_uses_the_defaults() {
        let config: Config = from_str("").unwrap();

        assert_eq!(config.ttl_days, 30);
        assert_eq!(config.log_level, LogLevel::Info);
        assert_eq!(config.ignore, [] as [String; 0]);
        assert_eq!(
            config.max_age(),
            Some(Duration::from_secs(30 * 24 * 60 * 60))
        );
    }

    #[test]
    fn the_written_template_has_the_defaults() {
        let dir = TempDir::new();
        let path = dir.path().join("config.toml");

        write_template(&path).unwrap();

        let written: Config = from_str(&read_to_string(&path).unwrap()).unwrap();
        let defaults: Config = from_str(TEMPLATE).unwrap();

        assert_eq!(written.ttl_days, defaults.ttl_days);
        assert_eq!(written.log_level, defaults.log_level);
        assert_eq!(written.ignore, defaults.ignore);
    }

    #[test]
    fn rejects_misspelled_keys() {
        assert!(from_str::<Config>("ttl_day = 1").is_err());
        assert!(from_str::<Config>("log_level = \"info\"\nnoise = true").is_err());
    }

    #[test]
    fn reports_the_valid_log_levels() {
        let error = from_str::<Config>("log_level = \"trace\"")
            .unwrap_err()
            .to_string();

        for level in ["error", "warn", "info", "debug"] {
            assert!(error.contains(level), "{error} is missing {level}");
        }
    }

    #[test]
    fn ignores_are_case_insensitive_and_trimmed() {
        let config: Config = from_str("ignore = [\"ShimTest\", \"wineboot.exe\"]").unwrap();

        assert!(config.ignores("shimtest"));
        assert!(config.ignores("  ShimTest "));
        assert!(config.ignores("WINEBOOT.EXE"));
        assert!(!config.ignores("Shim"));
        assert!(!config.ignores(""));
    }

    #[test]
    fn ttl_zero_disables_expiry_and_one_means_a_day() {
        let never: Config = from_str("ttl_days = 0").unwrap();
        let day: Config = from_str("ttl_days = 1").unwrap();

        assert_eq!(never.max_age(), None);
        assert_eq!(day.max_age(), Some(Duration::from_secs(24 * 60 * 60)));
    }

    #[test]
    fn rejects_negative_and_fractional_ttl() {
        assert!(from_str::<Config>("ttl_days = -1").is_err());
        assert!(from_str::<Config>("ttl_days = 1.5").is_err());
    }
}
