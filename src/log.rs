//! Minimal stderr logging filtered by the configured log level.

use std::fmt::Arguments;
use std::sync::atomic::{AtomicU8, Ordering};

use crate::config::LogLevel;

static LEVEL: AtomicU8 = AtomicU8::new(LogLevel::Info as u8);

/// Sets the minimum level that is printed.
pub fn set(level: LogLevel) {
    LEVEL.store(level as u8, Ordering::Relaxed);
}

/// Logs a warning when the configured level includes warnings.
pub fn warn(message: Arguments) {
    emit(LogLevel::Warn, message);
}

/// Logs an informational message when the configured level includes info.
pub fn info(message: Arguments) {
    emit(LogLevel::Info, message);
}

/// Logs a debug message when the configured level includes debug.
pub fn debug(message: Arguments) {
    emit(LogLevel::Debug, message);
}

fn emit(level: LogLevel, message: Arguments) {
    if level as u8 > LEVEL.load(Ordering::Relaxed) {
        return;
    }

    eprintln!("{level}: {message}");
}
