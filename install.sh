#!/bin/sh
set -eu

repo="SirCesarium/xwayland-icon-shim"
name="xwayland-icon-shim"

fail() {
    printf 'error: %s\n' "$1" >&2
    exit 1
}

command -v curl >/dev/null 2>&1 || fail "curl is required"
command -v tar >/dev/null 2>&1 || fail "tar is required"

if command -v sha256sum >/dev/null 2>&1; then
    checksum() {
        sha256sum "$1" | awk '{print $1}'
    }
elif command -v shasum >/dev/null 2>&1; then
    checksum() {
        shasum -a 256 "$1" | awk '{print $1}'
    }
else
    fail "sha256sum or shasum is required"
fi

[ "$(uname -s)" = "Linux" ] || fail "this installer only supports Linux"

case "$(uname -m)" in
    x86_64 | amd64)
        target="x86_64-unknown-linux-gnu"
        ;;
    aarch64 | arm64)
        target="aarch64-unknown-linux-gnu"
        ;;
    *)
        fail "unsupported architecture: $(uname -m)"
        ;;
esac

version="${VERSION:-}"
if [ -z "$version" ]; then
    url="$(curl -fsSL -o /dev/null -w '%{url_effective}' "https://github.com/${repo}/releases/latest")" \
        || fail "could not resolve the latest release"
    version="${url##*/}"
fi

case "$version" in
    v*) ;;
    *) version="v${version}" ;;
esac

release_version="${version#v}"
asset="${name}-${release_version}-${target}.tar.gz"
base="https://github.com/${repo}/releases/download/${version}"

tmp="$(mktemp -d)"
trap 'rm -rf "$tmp"' EXIT

printf 'Downloading %s %s (%s)\n' "$name" "$version" "$target"
curl -fsSL -o "${tmp}/${asset}" "${base}/${asset}" || fail "could not download ${asset}"
curl -fsSL -o "${tmp}/SHA256SUMS" "${base}/SHA256SUMS" || fail "could not download SHA256SUMS"

expected="$(awk -v f="$asset" '$2 == f { print $1 }' "${tmp}/SHA256SUMS")"
[ -n "$expected" ] || fail "no checksum found for ${asset}"

actual="$(checksum "${tmp}/${asset}")"
[ "$actual" = "$expected" ] || fail "checksum mismatch for ${asset}"

tar -xzf "${tmp}/${asset}" -C "$tmp"

bin_dir="${BIN_DIR:-${HOME}/.local/bin}"
mkdir -p "$bin_dir"
install -m 755 "${tmp}/${name}-${release_version}-${target}/${name}" "${bin_dir}/${name}"

"${bin_dir}/${name}" install
systemctl --user enable "${name}"
systemctl --user restart "${name}"

printf 'Installed %s to %s/%s\n' "$name" "$bin_dir" "$name"
case ":${PATH}:" in
    *":${bin_dir}:"*) ;;
    *) printf 'Note: %s is not in PATH\n' "$bin_dir" ;;
esac
