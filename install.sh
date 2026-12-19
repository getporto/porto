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


valid_version_number() {
  case "$1" in
    ''|*[!0-9.]*|*..*|*.|.*) return 1 ;;
  esac
  old_ifs="$IFS"
  IFS=.
  # shellcheck disable=SC2086
  set -- $1
  IFS="$old_ifs"
  [ "$#" -eq 3 ] && [ -n "${1:-}" ] && [ -n "${2:-}" ] && [ -n "${3:-}" ]
}

compare_versions() {
  a="$1"
  b="$2"
  old_ifs="$IFS"
  IFS=.
  # shellcheck disable=SC2086
  set -- $a
  a1="${1:-0}"; a2="${2:-0}"; a3="${3:-0}"
  # shellcheck disable=SC2086
  set -- $b
  b1="${1:-0}"; b2="${2:-0}"; b3="${3:-0}"
  IFS="$old_ifs"
  if [ "$a1" -gt "$b1" ]; then printf '1\n'; return; fi
  if [ "$a1" -lt "$b1" ]; then printf '%s\n' '-1'; return; fi
  if [ "$a2" -gt "$b2" ]; then printf '1\n'; return; fi
  if [ "$a2" -lt "$b2" ]; then printf '%s\n' '-1'; return; fi
  if [ "$a3" -gt "$b3" ]; then printf '1\n'; return; fi
  if [ "$a3" -lt "$b3" ]; then printf '%s\n' '-1'; return; fi
  printf '0\n'
}

print_banner

case "$version" in
  latest) ;;
  v[0-9]*.[0-9]*.[0-9]*)
    number="${version#v}"
    if ! valid_version_number "$number"; then
      fail "PORTO_VERSION must be latest or vX.Y.Z (got: $version)"
    fi
    ;;
  *) fail "PORTO_VERSION must be latest or vX.Y.Z (got: $version)" ;;
esac

os="$(uname -s)"
arch="$(uname -m)"
case "$os:$arch" in
  Linux:x86_64|Linux:amd64) target="x86_64-unknown-linux-gnu" ;;
  Linux:aarch64|Linux:arm64) target="aarch64-unknown-linux-gnu" ;;
  Darwin:x86_64) target="x86_64-apple-darwin" ;;
  Darwin:arm64|Darwin:aarch64) target="aarch64-apple-darwin" ;;
  *) fail "Unsupported platform: $os/$arch. Supported: Linux x86_64/arm64, macOS x86_64/arm64. Use install.ps1 on Windows x64." ;;
esac

display_install_dir="$install_dir"
case "$install_dir" in
  "$HOME") display_install_dir="~" ;;
  "$HOME"/*) display_install_dir="~/${install_dir#"$HOME"/}" ;;
esac
destination="${install_dir}/porto"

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
error_file="${tmp}/download.err"

if [ "$version" = "latest" ]; then
  latest_json="${tmp}/latest-release.json"
  if [ "$fetcher" = "curl" ]; then
    if ! curl -fsSL --retry 3 -H "Accept: application/vnd.github+json" -o "$latest_json" "https://api.github.com/repos/${repo}/releases/latest" 2>"$error_file"; then
      fail "Could not determine the latest Porto release: $(error_text "$error_file")"
    fi
  else
    if ! wget -q --header="Accept: application/vnd.github+json" -O "$latest_json" "https://api.github.com/repos/${repo}/releases/latest" 2>"$error_file"; then
      fail "Could not determine the latest Porto release: $(error_text "$error_file")"
    fi
  fi
  target_tag="$(sed -n 's/.*"tag_name"[[:space:]]*:[[:space:]]*"\([^"]*\)".*/\1/p' "$latest_json" | head -n 1)"
  case "$target_tag" in
    v[0-9]*.[0-9]*.[0-9]*) ;;
    *) fail "Could not determine a valid latest Porto release tag." ;;
  esac
  if ! valid_version_number "${target_tag#v}"; then
    fail "Could not determine a valid latest Porto release tag: $target_tag"
  fi
else
  target_tag="$version"
fi
target_version="${target_tag#v}"
asset="porto-${target}.tar.gz"
base_url="https://github.com/${repo}/releases/download/${target_tag}"
archive_url="${base_url}/${asset}"
checksum_url="${base_url}/SHA256SUMS"

existing_binary=""
if [ -x "$destination" ]; then
  existing_binary="$destination"
elif command -v porto >/dev/null 2>&1; then
  candidate="$(command -v porto)"
  if [ -n "$candidate" ] && [ -x "$candidate" ]; then
    existing_binary="$candidate"
  fi
fi

existing_version=""
if [ -n "$existing_binary" ]; then
  if installed_line="$("$existing_binary" --version 2>/dev/null)"; then
    case "$installed_line" in
      porto\ *)
        found_version="${installed_line#porto }"
        found_version="${found_version#v}"
        if valid_version_number "$found_version"; then
          existing_version="$found_version"
        fi
        ;;
    esac
  fi
fi

section "01/04" "Detecting environment"
field "Architecture" "$arch"
field "Target" "$target"
field "Install directory" "$display_install_dir"
if [ -n "$existing_version" ]; then
  field "Installed" "v${existing_version} (${existing_binary})"
elif [ -n "$existing_binary" ]; then
  field "Installed" "unknown version (${existing_binary})"
else
  field "Installed" "not installed"
fi
field "Target version" "v${target_version}"
field "Release channel" "Stable"
ok "Environment detected successfully"

action="install"
action_title="Installing Porto"
previous_version=""
if [ -n "$existing_version" ]; then
  version_cmp="$(compare_versions "$existing_version" "$target_version")"
  if [ "$version_cmp" -ge 0 ]; then
    if [ "$version_cmp" -eq 0 ]; then
      ok "Porto v${existing_version} is already installed at ${existing_binary}. Nothing to do."
    else
      ok "Installed Porto v${existing_version} is newer than v${target_version}. Nothing to do."
    fi
    printf '\n'
    exit 0
  fi
  action="update"
  action_title="Updating Porto"
  previous_version="$existing_version"
  ok "Update available: v${existing_version} -> v${target_version}"
elif [ -n "$existing_binary" ]; then
  ok "Existing Porto binary at ${existing_binary} has an unknown version; installing v${target_version}"
else
  ok "No existing Porto installation detected"
fi
printf '\n'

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

section "04/04" "$action_title"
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
reported_version="${reported_version#v}"
if [ "$reported_version" != "$target_version" ]; then
  fail "Installed Porto reported v${reported_version}, expected v${target_version}."
fi
display_version="v${reported_version}"
if [ -n "$existing_binary" ] && [ "$existing_binary" != "$destination" ]; then
  warn "Existing binary at ${existing_binary} was not replaced; ensure ${display_install_dir} is earlier in PATH."
fi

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

if [ "$action" = "update" ]; then
  success_text="  ✓ PORTO UPDATED SUCCESSFULLY                  "
else
  success_text="  ✓ PORTO INSTALLED SUCCESSFULLY                "
fi
printf '%s\n' "${green}  ╭────────────────────────────────────────────────╮${reset}"
printf '%s\n' "${green}  │${bold}${success_text}${green}│${reset}"
printf '%s\n' "${green}  ╰────────────────────────────────────────────────╯${reset}"
if [ -n "$previous_version" ]; then
  summary_field "Previous" "v${previous_version}"
fi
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
