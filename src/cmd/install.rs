use std::env;
use std::fs::{create_dir_all, write};
use std::path::Path;
use std::process::Command;

use crate::errors::Error;
use crate::xdg;

const NAME: &str = "xwayland-icon-shim";
const UNIT: &str = include_str!("../../packaging/xwayland-icon-shim.service");

pub fn install() -> Result<(), Error> {
    let exe = env::current_exe().map_err(Error::LocateExecutable)?;
    let dir = xdg::config_home()?.join("systemd").join("user");

    create_dir_all(&dir).map_err(|source| Error::Write {
        path: dir.clone(),
        source,
    })?;

    let unit = dir.join(format!("{NAME}.service"));

    write(&unit, unit_contents(&exe)).map_err(|source| Error::Write {
        path: unit.clone(),
        source,
    })?;

    println!("Wrote {}", unit.display());

    reload();

    println!("Enable it with: systemctl --user enable --now {NAME}");

    Ok(())
}

fn unit_contents(exe: &Path) -> String {
    let mut unit = String::new();

    for line in UNIT.lines() {
        if line.starts_with("ExecStart=") {
            unit.push_str(&format!("ExecStart=\"{}\" run\n", exe.display()));
        } else {
            unit.push_str(line);
            unit.push('\n');
        }
    }

    unit
}

fn reload() {
    let status = Command::new("systemctl")
        .args(["--user", "daemon-reload"])
        .status();

    if let Err(err) = status {
        eprintln!("could not reload systemd: {err}");
    }
}
