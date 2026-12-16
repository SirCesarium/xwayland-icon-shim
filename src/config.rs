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

#[derive(Deserialize)]
#[serde(default)]
pub struct Config {
    pub ignore: Vec<String>,
    pub ttl_days: u64,
    pub log_level: LogLevel,
}

#[derive(Deserialize, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
#[serde(rename_all = "lowercase")]
pub enum LogLevel {
    Error,
    Warn,
    Info,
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

    pub fn ignores(&self, wm_class: &str) -> bool {
        self.ignore
            .iter()
            .any(|ignored| ignored.eq_ignore_ascii_case(wm_class.trim()))
    }

    pub fn max_age(&self) -> Option<Duration> {
        (self.ttl_days > 0).then_some(Duration::from_secs(self.ttl_days * 86_400))
    }
}

fn path() -> Result<PathBuf, Error> {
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
