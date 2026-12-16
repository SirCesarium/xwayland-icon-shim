//! Error type and cause-chain formatting.

use std::error::Error as StdError;
use std::fmt::Write as _;
use std::io::Error as IoError;
use std::path::PathBuf;

use png::EncodingError;
use thiserror::Error;
use toml::de::Error as TomlError;
use x11rb::errors::{ConnectError, ConnectionError, ReplyError};

/// Every error the tool can report, with its source chain preserved.
#[derive(Debug, Error)]
pub enum Error {
    /// The X11 display could not be reached.
    #[error("failed to connect to the X11 display")]
    Connect(#[from] ConnectError),

    /// An X11 connection-level error occurred.
    #[error("X11 connection failed")]
    Send(#[from] ConnectionError),

    /// An X11 request was rejected by the server.
    #[error("X11 request failed")]
    Request(#[from] ReplyError),

    /// A `WM_CLASS` was empty or contained control characters.
    #[error("invalid WM_CLASS: {0:?}")]
    InvalidWmClass(String),

    /// An entry was requested with a relative icon path.
    #[error("icon path is not absolute: {}", .0.display())]
    RelativeIconPath(PathBuf),

    /// An icon theme name was empty or contained control characters.
    #[error("invalid icon name: {0:?}")]
    InvalidIconName(String),

    /// An alias pattern was empty after trimming.
    #[error("invalid alias pattern: {0:?}")]
    InvalidAliasPattern(String),

    /// An alias mapped a pattern to something other than a string or `false`.
    #[error("invalid alias value for pattern {0:?}: use an icon name or false")]
    InvalidAliasValue(String),

    /// Neither the XDG variable nor `HOME` was set.
    #[error("HOME is not set")]
    MissingHome,

    /// Polling the X11 connection failed.
    #[error("failed to wait for X11 events")]
    Poll(#[source] IoError),

    /// The running binary path could not be determined.
    #[error("could not locate the running executable")]
    LocateExecutable(#[source] IoError),

    /// `systemctl` could not be spawned.
    #[error("could not run systemctl --user daemon-reload")]
    RunSystemctl(#[source] IoError),

    /// `systemctl --user daemon-reload` exited with an error.
    #[error("systemctl --user daemon-reload failed: {0}")]
    ReloadSystemd(String),

    /// A file could not be read.
    #[error("failed to read {}", .path.display())]
    Read {
        /// Path that could not be read.
        path: PathBuf,
        /// Underlying I/O error.
        #[source]
        source: IoError,
    },

    /// A TOML file could not be parsed.
    #[error("failed to parse {}", .path.display())]
    Parse {
        /// Path of the invalid file.
        path: PathBuf,
        /// Underlying TOML parse error.
        #[source]
        source: TomlError,
    },

    /// A file could not be written.
    #[error("failed to write {}", .path.display())]
    Write {
        /// Path that could not be written.
        path: PathBuf,
        /// Underlying I/O error.
        #[source]
        source: IoError,
    },

    /// An icon could not be encoded as PNG.
    #[error("failed to encode PNG for {}", .path.display())]
    Encode {
        /// Destination path of the PNG.
        path: PathBuf,
        /// Underlying PNG encoding error.
        #[source]
        source: EncodingError,
    },
}

/// Formats an error together with the full chain of causes.
pub fn describe(err: &dyn StdError) -> String {
    let mut described = err.to_string();
    let mut source = err.source();

    while let Some(cause) = source {
        let _ = write!(described, "\n  caused by: {cause}");
        source = cause.source();
    }

    described
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::expect_used)]

    use std::io::Error as IoError;
    use std::io::ErrorKind;
    use std::path::PathBuf;

    use super::{Error, describe};

    #[test]
    fn describe_joins_the_whole_chain() {
        let error = Error::Read {
            path: PathBuf::from("/tmp/entry.desktop"),
            source: IoError::from(ErrorKind::PermissionDenied),
        };

        let described = describe(&error);

        assert!(described.starts_with("failed to read /tmp/entry.desktop"));
        assert!(described.contains("caused by: permission denied"));
        assert_eq!(described.lines().count(), 2);
    }

    #[test]
    fn describe_handles_errors_without_a_source() {
        let described = describe(&Error::MissingHome);

        assert_eq!(described, "HOME is not set");
    }
}
