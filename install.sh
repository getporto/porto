#!/bin/sh
set -eu

repo="getporto/porto"
version="${PORTO_VERSION:-latest}"
install_dir="${PORTO_INSTALL_DIR:-${HOME}/.local/bin}"

use_color=0
if [ -t 1 ] && [ "${TERM:-}" != "dumb" ] && [ -z "${NO_COLOR:-}" ]; then
  use_color=1
fi

reset=""
bold=""
dim=""
cyan=""
green=""
yellow=""
red=""
if [ "$use_color" -eq 1 ]; then
  esc="$(printf '\033')"
  reset="${esc}[0m"
  bold="${esc}[1m"
  dim="${esc}[2m"
  cyan="${esc}[36m"
  green="${esc}[32m"
  yellow="${esc}[33m"
  red="${esc}[31m"
fi

print_banner() {
  printf '\n'
  printf '%s\n' "${cyan}${bold}>>=========================<<${reset}"
  printf '%s\n' "${cyan}${bold}||                  __     ||${reset}"
  printf '%s\n' "${cyan}${bold}||   ___  ___  ____/ /____ ||${reset}"
  printf '%s\n' "${cyan}${bold}||  / _ \\/ _ \\/ __/ __/ _ \\||${reset}"
  printf '%s\n' "${cyan}${bold}|| / .__/\\___/_/  \\__/\\___/||${reset}"
  printf '%s\n' "${cyan}${bold}||/_/                      ||${reset}"
  printf '%s\n' "${cyan}${bold}>>=========================<<${reset}"
  printf '%s\n\n' "${dim}        All packages. One port.${reset}"
}

step() {
  printf '  [%s%s%s] %s\n' "$2" "$1" "$reset" "$3"
}

warn() {
  printf '  [%s!!%s] %s\n' "$yellow" "$reset" "$1"
}

fail() {
  printf '\n  [%sFAIL%s] %s\n' "$red" "$reset" "$1" >&2
  exit 1
}

print_banner
printf '%s\n' "${bold}Installing Porto${reset}"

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
  release_label="latest stable (GitHub Releases)"
  base_url="https://github.com/${repo}/releases/latest/download"
else
  release_label="$version"
  base_url="https://github.com/${repo}/releases/download/${version}"
fi

printf '  %s%-9s%s %s\n' "$bold" "Release" "$reset" "$release_label"
printf '  %s%-9s%s %s\n' "$bold" "Platform" "$reset" "$os $arch"
printf '  %s%-9s%s %s\n' "$bold" "Target" "$reset" "$target"
printf '  %s%-9s%s %s\n\n' "$bold" "Location" "$reset" "${install_dir}/porto"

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

step ".." "$cyan" "Downloading ${asset}"
fetch "${base_url}/${asset}" "${tmp}/${asset}"
step ".." "$cyan" "Downloading SHA256SUMS"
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
step "OK" "$green" "Checksum verified"

mkdir -p "$install_dir"
tar -xzf "${tmp}/${asset}" -C "$tmp"
[ -f "${tmp}/porto" ] || fail "Archive did not contain a porto binary."
step "OK" "$green" "Archive extracted"

if command -v install >/dev/null 2>&1; then
  install -m 0755 "${tmp}/porto" "${install_dir}/porto"
else
  cp "${tmp}/porto" "${install_dir}/porto"
  chmod 0755 "${install_dir}/porto"
fi
step "OK" "$green" "Installed ${install_dir}/porto"

if ! installed_version="$("${install_dir}/porto" --version 2>&1)"; then
  fail "Installed binary failed to run: ${installed_version}"
fi
[ -n "$installed_version" ] || fail "Installed binary did not report a version."

printf '\n%s\n' "${green}${bold}  Porto is ready.${reset}"
printf '  %s\n\n' "$installed_version"
printf '%s\n' "${bold}  Try it:${reset}"
printf '    porto --help\n'
printf '    porto detect\n'
printf '    porto doctor\n'
printf '    porto integrate tailwindcss --dry-run\n'
printf '\n'
printf '  %sDocumentation%s  https://github.com/getporto/porto#readme\n' "$dim" "$reset"

case ":${PATH:-}:" in
  *":${install_dir}:"*) ;;
  *)
    printf '\n'
    warn "${install_dir} is not on your PATH."
    printf '       Add it to your shell profile, then restart your terminal:\n'
    printf '         export PATH="%s:$PATH"\n' "$install_dir"
    ;;
esac
