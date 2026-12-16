use std::fmt::Arguments;
use std::sync::atomic::{AtomicU8, Ordering};

use crate::config::LogLevel;

static LEVEL: AtomicU8 = AtomicU8::new(LogLevel::Info as u8);

pub fn set(level: LogLevel) {
    LEVEL.store(level as u8, Ordering::Relaxed);
}

pub fn warn(message: Arguments) {
    emit(LogLevel::Warn, message);
}

pub fn info(message: Arguments) {
    emit(LogLevel::Info, message);
}

pub fn debug(message: Arguments) {
    emit(LogLevel::Debug, message);
}

fn emit(level: LogLevel, message: Arguments) {
    if level as u8 > LEVEL.load(Ordering::Relaxed) {
        return;
    }

    eprintln!("{level}: {message}");
}
