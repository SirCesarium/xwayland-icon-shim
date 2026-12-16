use std::error::Error as StdError;
use std::fmt::Write as _;
use std::io::Error as IoError;
use std::path::PathBuf;

use png::EncodingError;
use thiserror::Error;
use toml::de::Error as TomlError;
use x11rb::errors::{ConnectError, ConnectionError, ReplyError};

#[derive(Debug, Error)]
pub enum Error {
    #[error("failed to connect to the X11 display")]
    Connect(#[from] ConnectError),

    #[error("X11 connection failed")]
    Send(#[from] ConnectionError),

    #[error("X11 request failed")]
    Request(#[from] ReplyError),

    #[error("invalid WM_CLASS: {0:?}")]
    InvalidWmClass(String),

    #[error("icon path is not absolute: {}", .0.display())]
    RelativeIconPath(PathBuf),

    #[error("invalid icon name: {0:?}")]
    InvalidIconName(String),

    #[error("invalid alias pattern: {0:?}")]
    InvalidAliasPattern(String),

    #[error("invalid alias value for pattern {0:?}: use an icon name or false")]
    InvalidAliasValue(String),

    #[error("HOME is not set")]
    MissingHome,

    #[error("failed to wait for X11 events")]
    Poll(#[source] IoError),

    #[error("could not locate the running executable")]
    LocateExecutable(#[source] IoError),

    #[error("could not run systemctl --user daemon-reload")]
    RunSystemctl(#[source] IoError),

    #[error("systemctl --user daemon-reload failed: {0}")]
    ReloadSystemd(String),

    #[error("failed to read {}", .path.display())]
    Read {
        path: PathBuf,
        #[source]
        source: IoError,
    },

    #[error("failed to parse {}", .path.display())]
    Parse {
        path: PathBuf,
        #[source]
        source: TomlError,
    },

    #[error("failed to write {}", .path.display())]
    Write {
        path: PathBuf,
        #[source]
        source: IoError,
    },

    #[error("failed to encode PNG for {}", .path.display())]
    Encode {
        path: PathBuf,
        #[source]
        source: EncodingError,
    },
}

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
