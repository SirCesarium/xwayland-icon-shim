use std::io::Error as IoError;
use std::path::PathBuf;

use png::EncodingError;
use thiserror::Error;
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

    #[error("HOME is not set")]
    MissingHome,

    #[error("could not locate the running executable")]
    LocateExecutable(#[source] IoError),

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
