//! XDG base directory resolution.

use std::env;
use std::path::PathBuf;

use crate::errors::Error;

/// Returns `$XDG_DATA_HOME`, defaulting to `~/.local/share`.
///
/// # Errors
///
/// Returns an error when `HOME` is not set and `XDG_DATA_HOME` is absent.
pub fn data_home() -> Result<PathBuf, Error> {
    home("XDG_DATA_HOME", ".local/share")
}

/// Returns `$XDG_CONFIG_HOME`, defaulting to `~/.config`.
///
/// # Errors
///
/// Returns an error when `HOME` is not set and `XDG_CONFIG_HOME` is absent.
pub fn config_home() -> Result<PathBuf, Error> {
    home("XDG_CONFIG_HOME", ".config")
}

fn home(variable: &str, fallback: &str) -> Result<PathBuf, Error> {
    if let Some(dir) = env::var_os(variable).filter(|dir| !dir.is_empty()) {
        return Ok(PathBuf::from(dir));
    }

    let home = env::var_os("HOME").ok_or(Error::MissingHome)?;

    Ok(PathBuf::from(home).join(fallback))
}
