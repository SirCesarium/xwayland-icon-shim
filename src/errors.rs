use std::path::PathBuf;

use thiserror::Error;

#[derive(Debug, Error)]
pub enum Error {
    #[error("failed to connect to the X11 display")]
    Connect(#[from] x11rb::errors::ConnectError),

    #[error("X11 connection failed")]
    Send(#[from] x11rb::errors::ConnectionError),

    #[error("X11 request failed")]
    Request(#[from] x11rb::errors::ReplyError),

    #[error("invalid WM_CLASS: {0:?}")]
    InvalidWmClass(String),

    #[error("icon path is not absolute: {}", .0.display())]
    RelativeIconPath(PathBuf),

    #[error("HOME is not set")]
    MissingHome,

    #[error("failed to write {}", .path.display())]
    Write {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },

    #[error("failed to encode PNG for {}", .path.display())]
    Encode {
        path: PathBuf,
        #[source]
        source: png::EncodingError,
    },
}
