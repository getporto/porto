#!/bin/sh
set -eu

repo="getporto/porto"
version="${PORTO_VERSION:-latest}"
install_dir="${PORTO_INSTALL_DIR:-${HOME}/.local/bin}"
start_seconds="$(date +%s)"

interactive=0
if [ -t 1 ]; then
  interactive=1
fi

use_color=0
if [ "$interactive" -eq 1 ] && [ "${TERM:-}" != "dumb" ] && [ -z "${NO_COLOR:-}" ]; then
  use_color=1
fi

reset=""
bold=""
dim=""
cyan=""
cyan_bold=""
green=""
yellow=""
red=""
blue=""
if [ "$use_color" -eq 1 ]; then
  esc="$(printf '\033')"
  reset="${esc}[0m"
  bold="${esc}[1m"
  dim="${esc}[90m"
  cyan="${esc}[36m"
  cyan_bold="${esc}[1;36m"
  green="${esc}[32m"
  yellow="${esc}[33m"
  red="${esc}[31m"
  blue="${esc}[34m"
fi

print_banner() {
  printf '\n'
  printf '%s\n' "${cyan_bold}>>=========================<<${reset}"
  printf '%s\n' "${cyan_bold}||                  __     ||${reset}"
  printf '%s\n' "${cyan_bold}||   ___  ___  ____/ /____ ||${reset}"
  printf '%s\n' "${cyan_bold}||  / _ \\/ _ \\/ __/ __/ _ \\||${reset}"
  printf '%s\n' "${cyan_bold}|| / .__/\\___/_/  \\__/\\___/||${reset}"
  printf '%s\n' "${cyan_bold}||/_/                      ||${reset}"
  printf '%s\n' "${cyan_bold}>>=========================<<${reset}"
  printf '%s\n\n' "${dim}        All packages. One port.${reset}"
}

section() {
  printf '%s\n' "${cyan_bold}  [$1] $2${reset}"
}

field() {
  printf '    %s%-19s%s%s\n' "$dim" "$1" "$reset" "$2"
}

summary_field() {
  printf '    %s%-14s%s%s\n' "$dim" "$1" "$reset" "$2"
}

ok() {
  printf '    %s✓%s %s\n' "$green" "$reset" "$1"
}

warn() {
  printf '    %s!%s %s\n' "$yellow" "$reset" "$1"
}

fail() {
  printf '\n%s  ✗ Error:%s %s\n' "$red" "$reset" "$1" >&2
  exit 1
}

error_text() {
  if [ -s "$1" ]; then
    tr '\n' ' ' < "$1"
  else
    printf 'unknown error'
  fi
}

render_progress() {
  downloaded="$1"
  total="$2"
  ending="$3"
  bar_width=30
  if [ "$total" -le 0 ]; then
    percent=0
  else
    percent=$((downloaded * 100 / total))
  fi
  if [ "$percent" -gt 100 ]; then
    percent=100
  fi
  filled=$((percent * bar_width / 100))
  if [ "$filled" -gt "$bar_width" ]; then
    filled="$bar_width"
  fi
  bar=""
  index=0
  while [ "$index" -lt "$bar_width" ]; do
    if [ "$index" -lt "$filled" ]; then
      bar="${bar}█"
    else
      bar="${bar}░"
    fi
    index=$((index + 1))
  done
  if [ "$ending" = "carriage" ]; then
    printf '\r    %s[%s] %3d%%%s' "$cyan" "$bar" "$percent" "$reset"
  elif [ "$ending" = "finish" ]; then
    printf '\r    %s[%s] %3d%%%s\n' "$cyan" "$bar" "$percent" "$reset"
  else
    printf '    %s[%s] %3d%%%s\n' "$cyan" "$bar" "$percent" "$reset"
  fi
}

download_job() {
  url="$1"
  dest="$2"
  err_file="$3"
  done_file="$4"
  status=0
  if [ "$fetcher" = "curl" ]; then
    curl -fsSL --retry 3 -o "$dest" "$url" 2>"$err_file" || status=$?
  else
    wget -q -O "$dest" "$url" 2>"$err_file" || status=$?
  fi
  printf '%s\n' "$status" > "$done_file"
  return "$status"
}

print_banner

case "$version" in
  latest) ;;
  v[0-9]*.[0-9]*.[0-9]*)
    number="${version#v}"
    case "$number" in
      ''|*[!0-9.]*|*..*|*.|.*) fail "PORTO_VERSION must be latest or vX.Y.Z (got: $version)" ;;
    esac
    old_ifs="$IFS"
    IFS=.
    set -- $number
    IFS="$old_ifs"
    if [ "$#" -ne 3 ]; then
      fail "PORTO_VERSION must be latest or vX.Y.Z (got: $version)"
    fi
    for part in "$@"; do
      if [ -z "$part" ]; then
        fail "PORTO_VERSION must be latest or vX.Y.Z (got: $version)"
      fi
    done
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

display_install_dir="$install_dir"
case "$install_dir" in
  "$HOME") display_install_dir="~" ;;
  "$HOME"/*) display_install_dir="~/${install_dir#"$HOME"/}" ;;
esac

section "01/04" "Detecting environment"
field "Architecture" "$arch"
field "Target" "$target"
field "Install directory" "$display_install_dir"
field "Release channel" "Stable"
field "Version" "$version"
ok "Environment detected successfully"
printf '\n'

fetcher=""
if command -v curl >/dev/null 2>&1; then
  fetcher="curl"
elif command -v wget >/dev/null 2>&1; then
  fetcher="wget"
else
  fail "curl or wget is required."
fi

tmp="$(mktemp -d "${TMPDIR:-/tmp}/porto-install.XXXXXX")"
cleanup() { rm -rf "$tmp"; }
trap cleanup EXIT INT TERM

archive_url="${base_url}/${asset}"
checksum_url="${base_url}/SHA256SUMS"

section "02/04" "Downloading Porto"
printf '    %sFetching release from GitHub...%s\n' "$dim" "$reset"

total=""
if [ "$fetcher" = "curl" ]; then
  total="$(curl -fsSLI --retry 3 "$archive_url" 2>/dev/null | tr -d '\r' | awk 'tolower($1) == "content-length:" { n = $2 } END { if (n ~ /^[0-9]+$/) print n }')" || total=""
else
  total="$(wget --server-response --spider "$archive_url" 2>&1 | tr -d '\r' | awk 'tolower($1) == "content-length:" { n = $2 } END { if (n ~ /^[0-9]+$/) print n }')" || total=""
fi
case "$total" in
  ''|*[!0-9]*) total="" ;;
esac

status_file="${tmp}/download.status"
error_file="${tmp}/download.err"
download_job "$archive_url" "${tmp}/${asset}" "$error_file" "$status_file" &
download_pid=$!

if [ "$interactive" -eq 1 ] && [ -n "$total" ] && [ "$total" -gt 0 ]; then
  while [ ! -f "$status_file" ]; do
    downloaded=0
    if [ -f "${tmp}/${asset}" ]; then
      downloaded="$(wc -c < "${tmp}/${asset}" 2>/dev/null | tr -d ' ')"
      case "$downloaded" in
        ''|*[!0-9]*) downloaded=0 ;;
      esac
    fi
    render_progress "$downloaded" "$total" carriage
    sleep 0.1
  done
  if ! wait "$download_pid"; then
    fail "Download failed: $(error_text "$error_file")"
  fi
  render_progress "$total" "$total" finish
else
  if ! wait "$download_pid"; then
    fail "Download failed: $(error_text "$error_file")"
  fi
  if [ -n "$total" ] && [ "$total" -gt 0 ]; then
    render_progress "$total" "$total" static
  fi
fi

if [ "$fetcher" = "curl" ]; then
  if ! curl -fsSL --retry 3 -o "${tmp}/SHA256SUMS" "$checksum_url" 2>"$error_file"; then
    fail "Failed to download SHA256SUMS: $(error_text "$error_file")"
  fi
else
  if ! wget -q -O "${tmp}/SHA256SUMS" "$checksum_url" 2>"$error_file"; then
    fail "Failed to download SHA256SUMS: $(error_text "$error_file")"
  fi
fi
ok "Download completed"
printf '\n'

section "03/04" "Verifying integrity"
expected="$(awk -v name="$asset" '$2 == name { print $1; exit }' "${tmp}/SHA256SUMS")"
if [ -z "$expected" ]; then
  fail "No checksum found for ${asset} in SHA256SUMS."
fi
case "$expected" in
  *[!0-9a-fA-F]*) fail "Invalid checksum for ${asset}." ;;
esac
if [ "${#expected}" -ne 64 ]; then
  fail "Invalid checksum length for ${asset}."
fi

if command -v sha256sum >/dev/null 2>&1; then
  actual="$(sha256sum "${tmp}/${asset}" | awk '{print $1}')"
elif command -v shasum >/dev/null 2>&1; then
  actual="$(shasum -a 256 "${tmp}/${asset}" | awk '{print $1}')"
else
  fail "sha256sum or shasum is required to verify the download."
fi
expected_lower="$(printf '%s' "$expected" | tr 'A-F' 'a-f')"
actual_lower="$(printf '%s' "$actual" | tr 'A-F' 'a-f')"
if [ "$expected_lower" != "$actual_lower" ]; then
  fail "Checksum verification failed for ${asset}."
fi
ok "SHA-256 checksum verified"

if ! tar -xzf "${tmp}/${asset}" -C "$tmp"; then
  fail "Failed to extract ${asset}."
fi
if [ ! -f "${tmp}/porto" ]; then
  fail "Archive did not contain a porto binary."
fi
ok "Release archive extracted"
printf '\n'

section "04/04" "Installing Porto"
if ! mkdir -p "$install_dir"; then
  fail "Could not create install directory: ${install_dir}"
fi
destination="${install_dir}/porto"
if command -v install >/dev/null 2>&1; then
  if ! install -m 0755 "${tmp}/porto" "$destination"; then
    fail "Failed to install Porto to ${destination}."
  fi
else
  if ! cp "${tmp}/porto" "$destination"; then
    fail "Failed to copy Porto to ${destination}."
  fi
  if ! chmod 0755 "$destination"; then
    fail "Failed to make ${destination} executable."
  fi
fi
if [ ! -f "$destination" ]; then
  fail "Porto binary was not installed at ${destination}."
fi
if [ ! -x "$destination" ]; then
  fail "Porto binary is not executable: ${destination}."
fi
ok "Binary installed"
ok "Executable permissions configured"

if ! installed_version="$("$destination" --version 2>&1)"; then
  fail "Installed binary failed to run: ${installed_version}"
fi
if [ -z "$installed_version" ]; then
  fail "Installed binary did not report a version."
fi
reported_version="${installed_version#porto }"
case "$reported_version" in
  v*) display_version="$reported_version" ;;
  *) display_version="v${reported_version}" ;;
esac

path_in_path=0
case ":${PATH:-}:" in
  *":${install_dir}:"*) path_in_path=1 ;;
esac
if [ "$path_in_path" -eq 1 ]; then
  ok "Installation directory found in PATH"
else
  warn "Installation directory is not in PATH"
fi
ok "Porto ${display_version} is ready"
printf '\n'

end_seconds="$(date +%s)"
elapsed_seconds=$((end_seconds - start_seconds))
if [ "$elapsed_seconds" -lt 0 ]; then
  elapsed_seconds=0
fi

printf '%s\n' "${green}  ╭────────────────────────────────────────────────╮${reset}"
printf '%s\n' "${green}  │${bold}  ✓ PORTO INSTALLED SUCCESSFULLY                ${green}│${reset}"
printf '%s\n' "${green}  ╰────────────────────────────────────────────────╯${reset}"
summary_field "Version" "$display_version"
summary_field "Location" "${display_install_dir}/porto"
summary_field "Privileges" "No root required"
summary_field "Time elapsed" "${elapsed_seconds}s"

if [ "$path_in_path" -eq 0 ]; then
  printf '\n'
  warn "${display_install_dir} is not on your PATH."
  printf '      Add it to your shell profile, then restart your terminal:\n'
  printf '        %sexport PATH="%s:$PATH"%s\n' "$bold" "$install_dir" "$reset"
fi

printf '\n%s\n' "${bold}  Get started${reset}"
printf '    %sporto --help%s                      %sExplore commands%s\n' "$cyan" "$reset" "$dim" "$reset"
printf '    %sporto detect%s                      %sDiscover your stack%s\n' "$cyan" "$reset" "$dim" "$reset"
printf '    %sporto doctor%s                      %sCheck your environment%s\n' "$cyan" "$reset" "$dim" "$reset"
printf '    %sporto search tailwind%s             %sSearch integration recipes%s\n' "$cyan" "$reset" "$dim" "$reset"
printf '    %sporto integrate tailwindcss --dry-run%s\n' "$cyan" "$reset"
printf '    %sPreview a package integration%s\n' "$dim" "$reset"
printf '\n'
printf '%s\n' "${dim}  ──────────────────────────────────────────────────${reset}"
printf '%s\n' "${bold}  Join the Porto community${reset}"
printf '    %s%-10s%s%shttps://getporto.dev%s\n' "$dim" "Website" "$reset" "$blue" "$reset"
printf '    %s%-10s%s%shttps://github.com/getporto/porto%s\n' "$dim" "GitHub" "$reset" "$blue" "$reset"
printf '    %s%-10s%s%shttps://github.com/getporto/porto/issues%s\n' "$dim" "Issues" "$reset" "$blue" "$reset"
printf '\n'
printf '  %s★ Enjoying Porto? Give us a star on GitHub!%s\n' "$yellow" "$reset"
printf '  %sOpen source · MIT License · Built with Rust%s\n' "$dim" "$reset"
printf '\n'
printf '  %sWelcome aboard, developer.%s\n' "$cyan_bold" "$reset"
printf '  %sYour next integration starts here.%s\n' "$dim" "$reset"
printf '\n'
