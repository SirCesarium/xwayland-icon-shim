//! `install` subcommand.

use std::env;
use std::fs::{create_dir_all, write};
use std::path::{Path, PathBuf};
use std::process::Command;

use crate::errors::Error;
use crate::xdg;

const NAME: &str = "xwayland-icon-shim";
const UNIT: &str = include_str!("../../packaging/xwayland-icon-shim.service");

/// Installs the systemd user unit and an override that runs this binary.
///
/// # Errors
///
/// Returns an error when the unit files cannot be written or systemd cannot be reloaded.
pub fn install() -> Result<(), Error> {
    let exe = env::current_exe().map_err(Error::LocateExecutable)?;
    let dir = xdg::config_home()?.join("systemd").join("user");

    let unit = dir.join(format!("{NAME}.service"));
    let override_file = dir.join(format!("{NAME}.service.d")).join("exec.conf");

    place(&unit, UNIT.as_bytes())?;
    place(&override_file, override_contents(&exe).as_bytes())?;

    println!("Wrote {}", unit.display());
    println!("Wrote {}", override_file.display());

    reload()?;

    println!("Enable it with: systemctl --user enable --now {NAME}");

    Ok(())
}

fn override_contents(exe: &Path) -> String {
    format!(
        "[Service]\nExecStart=\nExecStart=\"{}\" run\n",
        exe.display()
    )
}

fn place(path: &PathBuf, body: &[u8]) -> Result<(), Error> {
    if let Some(parent) = path.parent() {
        create_dir_all(parent).map_err(|source| Error::Write {
            path: parent.to_path_buf(),
            source,
        })?;
    }

    write(path, body).map_err(|source| Error::Write {
        path: path.clone(),
        source,
    })
}

fn reload() -> Result<(), Error> {
    let status = Command::new("systemctl")
        .args(["--user", "daemon-reload"])
        .status()
        .map_err(Error::RunSystemctl)?;

    if status.success() {
        return Ok(());
    }

    Err(Error::ReloadSystemd(status.to_string()))
}
