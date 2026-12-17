# xwayland-icon-shim

A small daemon that gives `XWayland` applications their real icon on Wayland panels.

Many `XWayland` apps (Wine/Proton games, Electron apps, older toolkits) publish their icon through `_NET_WM_ICON` instead of shipping a matching `.desktop` entry. Wayland compositors ignore that property, so the app shows up with a generic icon. This tool reads `_NET_WM_ICON` and `WM_CLASS` from open windows, extracts the icon to a PNG, and writes a hidden `.desktop` entry (`NoDisplay=true`) that points to it. The compositor then matches the window to the entry and displays the real icon.

## Features

- Generates hidden `.desktop` entries in `$XDG_DATA_HOME/applications` with `StartupWMClass` and an absolute `Icon=` path.
- Extracts the largest complete `_NET_WM_ICON` frame to a PNG under `$XDG_DATA_HOME/xwayland-icon-shim/icons`.
- Never touches user-edited entries: files without the tool marker or with a broken checksum are left alone.
- Skips classes that already have a foreign `.desktop` entry matching the window.
- Optional `aliases.toml` maps `WM_CLASS` glob patterns to theme icon names, or disables replacement with `false`.
- Reloads `config.toml` and `aliases.toml` on change and re-syncs open windows.
- Expires stale entries by TTL (`ttl_days`, default 30 days, `0` disables expiry).

## Install

### From releases

Download the tarball for your architecture from [GitHub Releases](https://github.com/SirCesarium/xwayland-icon-shim/releases/latest), extract it, and move the binary into your `PATH`:

```sh
tar -xzf xwayland-icon-shim-*-x86_64-unknown-linux-gnu.tar.gz
install -m 755 xwayland-icon-shim-*/xwayland-icon-shim ~/.local/bin/
xwayland-icon-shim install
systemctl --user enable --now xwayland-icon-shim
```

The releases page also ships `.deb` and `.rpm` packages for `x86_64` and `aarch64`, along with `SHA256SUMS`.

### From install script

The installer resolves the latest release, verifies its checksum, installs to `~/.local/bin`, writes the systemd user unit and enables the service:

```sh
curl -fsSL https://github.com/SirCesarium/xwayland-icon-shim/releases/latest/download/install.sh | sh
```

Set `BIN_DIR` to install elsewhere, or `VERSION=v0.1.1` to pin a release.

### From crates.io

```sh
cargo install xwayland-icon-shim --locked
xwayland-icon-shim install
systemctl --user enable --now xwayland-icon-shim
```

### From source

```sh
cargo install --path .
xwayland-icon-shim install
systemctl --user enable --now xwayland-icon-shim
```

`cargo install --path .` builds the release binary into `~/.cargo/bin`. Then `xwayland-icon-shim install` writes the systemd user unit and an override pointing at the installed binary, and runs `systemctl --user daemon-reload`.

### Arch Linux

There is no AUR package yet because new AUR account registration is temporarily closed. Until it reopens, Arch Linux users can install from [GitHub Releases](#from-releases) (tarball), from [crates.io](#from-cratesio) with `cargo install xwayland-icon-shim --locked`, or with the [install script](#from-install-script) above.

### Fedora

The package is available from [COPR](https://copr.fedorainfracloud.org/coprs/sircesarium/xwayland-icon-shim/):

```sh
sudo dnf copr enable sircesarium/xwayland-icon-shim
sudo dnf install xwayland-icon-shim
systemctl --user enable --now xwayland-icon-shim
```

### Debian / Ubuntu

The APT repository is published from GitHub Pages:

```sh
sudo install -d /usr/share/keyrings
curl -fsSL https://sircesarium.github.io/xwayland-icon-shim/xwayland-icon-shim.gpg | sudo tee /usr/share/keyrings/xwayland-icon-shim.gpg >/dev/null
echo "deb [signed-by=/usr/share/keyrings/xwayland-icon-shim.gpg] https://sircesarium.github.io/xwayland-icon-shim stable main" | sudo tee /etc/apt/sources.list.d/xwayland-icon-shim.list
sudo apt update
sudo apt install xwayland-icon-shim
systemctl --user enable --now xwayland-icon-shim
```

## Usage

```sh
xwayland-icon-shim list           # list open XWayland windows and their WM_CLASS
xwayland-icon-shim sync [--class WM_CLASS] [--force]
xwayland-icon-shim entries        # list generated desktop entries
xwayland-icon-shim install        # install the systemd user unit
xwayland-icon-shim run            # run the daemon in the foreground
```

### systemd user service

```sh
systemctl --user enable --now xwayland-icon-shim
systemctl --user status xwayland-icon-shim
```

## Configuration

Files live under `$XDG_CONFIG_HOME/xwayland-icon-shim` (usually `~/.config/xwayland-icon-shim`) and are created with commented defaults on first run.

### `config.toml`

```toml
# WM_CLASS values that never get an entry.
ignore = []

# Rewrite an entry once it is this many days old.
# 0 = entries never expire
ttl_days = 30

# error, warn, info or debug
log_level = "info"
```

### `aliases.toml`

```toml
# WM_CLASS pattern = icon theme name, or false to keep the icon published by the window.
# Supports * and ? wildcards; escape them with \ to match literally.
# Exact matches win over patterns, then the most specific pattern wins.

"minecraft*" = "minecraft"
'Minecraft\* *' = false   # keep the extracted PNG for any modded Minecraft (usually, the name starts with "Minecraft*: x.y.z")

# Wine examples
"notepad*.exe" = "accessories-text-editor"
"winecfg*" = "preferences-system"
"control.exe" = "preferences-system"
"regedit*.exe" = "applications-system"
"cmd.exe" = "utilities-terminal"
"explorer.exe" = "folder"
"winemine*.exe" = "applications-games"
"mspaint*.exe" = "image-x-generic"
"iexplore*.exe" = "web-browser"
"wineboot.exe" = "wine"
```

A `false` value keeps the window's extracted icon. Any other non-string value is rejected at load time; if reloading fails, the previous configuration stays active and a warning is logged.

## How it works

1. The daemon subscribes to `SUBSTRUCTURE_NOTIFY` on the root window and reacts to `CreateNotify`, `MapNotify` and `PropertyNotify` for `WM_CLASS` and `_NET_WM_ICON`.
2. For each window it reads `WM_CLASS`, skips ignored classes and classes covered by an existing `.desktop` file, and resolves aliases.
3. Without an alias it reads `_NET_WM_ICON`, picks the largest valid frame, encodes it as PNG, and writes the `.desktop` entry atomically. With an alias it writes the theme icon name instead.
4. An hourly sweep re-checks open windows. Config and alias files are polled every second and reloaded on change.

Generated entries include `X-XWAYLAND-ICON-SHIM=1`, a format version, a timestamp and a checksum, so they can be recognized, refreshed and safely ignored if edited.

## Requirements

- Linux with `XWayland` and an X11 display reachable via `$DISPLAY`.
- A run-time environment where `.desktop` entries in `$XDG_DATA_HOME/applications` are picked up by the compositor.
- Rust 1.85 or newer to build.

## License

MIT. See [LICENSE](LICENSE).
