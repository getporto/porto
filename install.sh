#!/bin/sh
set -eu

repo="getporto/porto"
version="${PORTO_VERSION:-latest}"
install_dir="${PORTO_INSTALL_DIR:-${HOME}/.local/bin}"

fail() {
  printf 'Porto install error: %s\n' "$1" >&2
  exit 1
}

case "$version" in
  latest) ;;
  v[0-9]*.[0-9]*.[0-9]*)
    case "$version" in
      *[!0-9.]*|*..*|*.) fail "PORTO_VERSION must be latest or vX.Y.Z (got: $version)" ;;
    esac
    ;;
  *) fail "PORTO_VERSION must be latest or vX.Y.Z (got: $version)" ;;
esac

os="$(uname -s)"
arch="$(uname -m)"
case "$os:$arch" in
  Linux:x86_64|Linux:amd64) target="x86_64-unknown-linux-gnu" ;;
  Darwin:x86_64) target="x86_64-apple-darwin" ;;
  Darwin:arm64|Darwin:aarch64) target="aarch64-apple-darwin" ;;
  *) fail "Unsupported platform: $os/$arch. Supported: Linux x86_64, macOS x86_64/arm64. Use install.ps1 on Windows x64." ;;
esac

asset="porto-${target}.tar.gz"
if [ "$version" = "latest" ]; then
  base_url="https://github.com/${repo}/releases/latest/download"
else
  base_url="https://github.com/${repo}/releases/download/${version}"
fi

if command -v curl >/dev/null 2>&1; then
  fetch() { curl -fsSL --retry 3 -o "$2" "$1"; }
elif command -v wget >/dev/null 2>&1; then
  fetch() { wget -q -O "$2" "$1"; }
else
  fail "curl or wget is required."
fi

tmp="$(mktemp -d "${TMPDIR:-/tmp}/porto-install.XXXXXX")"
cleanup() { rm -rf "$tmp"; }
trap cleanup EXIT INT TERM

fetch "${base_url}/${asset}" "${tmp}/${asset}"
fetch "${base_url}/SHA256SUMS" "${tmp}/SHA256SUMS"

expected="$(awk -v name="$asset" '$2 == name { print $1; exit }' "${tmp}/SHA256SUMS")"
[ -n "$expected" ] || fail "No checksum found for ${asset} in SHA256SUMS."
case "$expected" in
  *[!0-9a-fA-F]*) fail "Invalid checksum for ${asset}." ;;
esac
[ "${#expected}" -eq 64 ] || fail "Invalid checksum length for ${asset}."

if command -v sha256sum >/dev/null 2>&1; then
  actual="$(sha256sum "${tmp}/${asset}" | awk '{print $1}')"
elif command -v shasum >/dev/null 2>&1; then
  actual="$(shasum -a 256 "${tmp}/${asset}" | awk '{print $1}')"
else
  fail "sha256sum or shasum is required to verify the download."
fi
expected_lower="$(printf '%s' "$expected" | tr 'A-F' 'a-f')"
actual_lower="$(printf '%s' "$actual" | tr 'A-F' 'a-f')"
[ "$expected_lower" = "$actual_lower" ] || fail "Checksum verification failed for ${asset}."

mkdir -p "$install_dir"
tar -xzf "${tmp}/${asset}" -C "$tmp"
[ -f "${tmp}/porto" ] || fail "Archive did not contain a porto binary."
if command -v install >/dev/null 2>&1; then
  install -m 0755 "${tmp}/porto" "${install_dir}/porto"
else
  cp "${tmp}/porto" "${install_dir}/porto"
  chmod 0755 "${install_dir}/porto"
fi

"${install_dir}/porto" --version
printf 'Installed Porto to %s\n' "${install_dir}/porto"
case ":${PATH:-}:" in
  *":${install_dir}:"*) ;;
  *) printf 'Add %s to your PATH to run porto from any directory.\n' "$install_dir" ;;
esac
