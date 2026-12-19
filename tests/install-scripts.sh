#!/bin/sh
set -eu

repo_root="$(CDPATH= cd -- "$(dirname -- "$0")/.." && pwd)"
for script in install.sh install.ps1; do
  if [ "$(head -c 3 "$repo_root/$script" | od -An -tx1 | tr -d ' \n')" = "efbbbf" ]; then
    printf 'FAIL: %s must not start with a UTF-8 BOM; PowerShell 5.1 irm | iex fails on it\n' "$script" >&2
    exit 1
  fi
done
case "$(uname -s):$(uname -m)" in
  Linux:x86_64|Linux:amd64) target="x86_64-unknown-linux-gnu" ;;
  Linux:aarch64|Linux:arm64) target="aarch64-unknown-linux-gnu" ;;
  Darwin:x86_64) target="x86_64-apple-darwin" ;;
  Darwin:arm64|Darwin:aarch64) target="aarch64-apple-darwin" ;;
  *)
    printf 'Skipping installer tests on unsupported platform %s/%s\n' "$(uname -s)" "$(uname -m)"
    exit 0
    ;;
esac

tmp="$(mktemp -d "${TMPDIR:-/tmp}/porto-install-tests.XXXXXX")"
cleanup() { rm -rf "$tmp"; }
trap cleanup EXIT INT TERM

mock="$tmp/mock"
release="$mock/release"
staging="$mock/staging"
mkdir -p "$mock/bin" "$release" "$staging"

cat > "$staging/porto" <<'SH'
#!/bin/sh
echo "porto 0.2.1"
SH
chmod +x "$staging/porto"
asset="porto-${target}.tar.gz"
tar -czf "$release/$asset" -C "$staging" porto
(cd "$release" && sha256sum "$asset" > SHA256SUMS)

cat > "$mock/bin/curl" <<'SH'
#!/bin/sh
set -eu

output=""
url=""
mode="get"
while [ "$#" -gt 0 ]; do
  case "$1" in
    -o)
      output="$2"
      shift 2
      ;;
    -H|--retry)
      shift 2
      ;;
    -fsSLI)
      mode="head"
      shift
      ;;
    -fsSL)
      mode="get"
      shift
      ;;
    -*) shift ;;
    *)
      url="$1"
      shift
      ;;
  esac
done

if [ -n "${MOCK_LOG:-}" ]; then
  printf '%s %s\n' "$mode" "$url" >> "$MOCK_LOG"
fi

case "$url" in
  https://api.github.com/repos/getporto/porto/releases/latest)
    if [ "${MOCK_API_FAIL:-0}" = "1" ]; then
      printf 'simulated API failure\n' >&2
      exit 22
    fi
    json='{"tag_name":"v0.2.1"}'
    if [ -n "$output" ]; then
      printf '%s\n' "$json" > "$output"
    else
      printf '%s\n' "$json"
    fi
    ;;
  https://github.com/getporto/porto/releases/download/*)
    file="${url##*/}"
    source="$MOCK_RELEASE/$file"
    if [ ! -f "$source" ]; then
      printf 'simulated 404 for %s\n' "$url" >&2
      exit 22
    fi
    if [ "$mode" = "head" ]; then
      size="$(wc -c < "$source" | tr -d ' ')"
      printf 'HTTP/2 200\r\ncontent-length: %s\r\n\r\n' "$size"
    elif [ -n "$output" ]; then
      cp "$source" "$output"
    else
      cat "$source"
    fi
    ;;
  *)
    printf 'unexpected curl URL: %s\n' "$url" >&2
    exit 22
    ;;
esac
SH
chmod +x "$mock/bin/curl"

out="$tmp/output.log"
log="$tmp/curl.log"

run_install() {
  : > "$log"
  env PATH="$mock/bin:/usr/bin:/bin" \
    MOCK_RELEASE="$release" \
    MOCK_LOG="$log" \
    "$@" > "$out" 2>&1
}

assert_contains() {
  if ! grep -F -- "$1" "$out" >/dev/null; then
    printf 'FAIL: expected output to contain: %s\n' "$1"
    cat "$out"
    exit 1
  fi
}

assert_log_contains() {
  if ! grep -F -- "$1" "$log" >/dev/null; then
    printf 'FAIL: expected curl log to contain: %s\n' "$1"
    cat "$log"
    exit 1
  fi
}

assert_log_empty() {
  if [ -s "$log" ]; then
    printf 'FAIL: expected no network requests, got:\n'
    cat "$log"
    exit 1
  fi
}

assert_no_asset_download() {
  if grep -F "https://github.com/getporto/porto/releases/download/" "$log" >/dev/null; then
    printf 'FAIL: expected no release asset download, got:\n'
    cat "$log"
    exit 1
  fi
}

write_porto() {
  path="$1"
  version="$2"
  mkdir -p "$(dirname -- "$path")"
  printf '#!/bin/sh\necho "porto %s"\n' "$version" > "$path"
  chmod +x "$path"
}

case_dir="$tmp/fresh"
run_install PORTO_INSTALL_DIR="$case_dir" sh "$repo_root/install.sh"
assert_contains "Installed          not installed"
assert_contains "Target version     v0.2.1"
assert_contains "No existing Porto installation detected"
assert_contains "PORTO INSTALLED SUCCESSFULLY"
if [ "$("$case_dir/porto" --version)" != "porto 0.2.1" ]; then
  printf 'FAIL: fresh install did not produce porto 0.2.1\n'
  exit 1
fi
assert_log_contains "https://api.github.com/repos/getporto/porto/releases/latest"
assert_log_contains "get https://github.com/getporto/porto/releases/download/v0.2.1/$asset"

case_dir="$tmp/up-to-date"
write_porto "$case_dir/porto" "0.2.1"
before="$(sha256sum "$case_dir/porto" | awk '{print $1}')"
run_install PORTO_INSTALL_DIR="$case_dir" sh "$repo_root/install.sh"
assert_contains "Porto v0.2.1 is already installed"
assert_contains "Nothing to do."
assert_log_contains "https://api.github.com/repos/getporto/porto/releases/latest"
assert_no_asset_download
after="$(sha256sum "$case_dir/porto" | awk '{print $1}')"
if [ "$before" != "$after" ]; then
  printf 'FAIL: up-to-date install modified the existing binary\n'
  exit 1
fi

case_dir="$tmp/update"
write_porto "$case_dir/porto" "0.2.0"
run_install PORTO_INSTALL_DIR="$case_dir" sh "$repo_root/install.sh"
assert_contains "Update available: v0.2.0 -> v0.2.1"
assert_contains "PORTO UPDATED SUCCESSFULLY"
assert_contains "Previous"
assert_contains "v0.2.0"
if [ "$("$case_dir/porto" --version)" != "porto 0.2.1" ]; then
  printf 'FAIL: update did not replace porto 0.2.0 with 0.2.1\n'
  exit 1
fi
assert_log_contains "get https://github.com/getporto/porto/releases/download/v0.2.1/$asset"

case_dir="$tmp/newer-than-pinned"
write_porto "$case_dir/porto" "0.3.0"
before="$(sha256sum "$case_dir/porto" | awk '{print $1}')"
run_install PORTO_INSTALL_DIR="$case_dir" PORTO_VERSION=v0.2.1 sh "$repo_root/install.sh"
assert_contains "Installed Porto v0.3.0 is newer than v0.2.1. Nothing to do."
assert_log_empty
after="$(sha256sum "$case_dir/porto" | awk '{print $1}')"
if [ "$before" != "$after" ]; then
  printf 'FAIL: newer installed version was modified\n'
  exit 1
fi

case_dir="$tmp/unknown-version"
mkdir -p "$case_dir"
printf '#!/bin/sh\necho "unexpected output"\n' > "$case_dir/porto"
chmod +x "$case_dir/porto"
run_install PORTO_INSTALL_DIR="$case_dir" PORTO_VERSION=v0.2.1 sh "$repo_root/install.sh"
assert_contains "unknown version"
assert_contains "has an unknown version; installing v0.2.1"
assert_contains "PORTO INSTALLED SUCCESSFULLY"
if [ "$("$case_dir/porto" --version)" != "porto 0.2.1" ]; then
  printf 'FAIL: unknown-version install did not install porto 0.2.1\n'
  exit 1
fi
if grep -F "api.github.com" "$log" >/dev/null; then
  printf 'FAIL: pinned PORTO_VERSION should not query the latest release API\n'
  cat "$log"
  exit 1
fi

pathbin="$mock/pathbin"
write_porto "$pathbin/porto" "0.2.0"
case_dir="$tmp/path-update"
: > "$log"
env PATH="$mock/bin:$pathbin:/usr/bin:/bin" \
  MOCK_RELEASE="$release" \
  MOCK_LOG="$log" \
  PORTO_INSTALL_DIR="$case_dir" \
  sh "$repo_root/install.sh" > "$out" 2>&1
assert_contains "Update available: v0.2.0 -> v0.2.1"
assert_contains "PORTO UPDATED SUCCESSFULLY"
assert_contains "was not replaced"
if [ "$("$case_dir/porto" --version)" != "porto 0.2.1" ]; then
  printf 'FAIL: PATH-detected update did not install porto 0.2.1\n'
  exit 1
fi
if [ "$("$pathbin/porto" --version)" != "porto 0.2.0" ]; then
  printf 'FAIL: PATH-detected binary was unexpectedly modified\n'
  exit 1
fi

case_dir="$tmp/pinned"
run_install PORTO_INSTALL_DIR="$case_dir" PORTO_VERSION=v0.2.1 sh "$repo_root/install.sh"
assert_contains "PORTO INSTALLED SUCCESSFULLY"
if grep -F "api.github.com" "$log" >/dev/null; then
  printf 'FAIL: pinned PORTO_VERSION should not query the latest release API\n'
  cat "$log"
  exit 1
fi
assert_log_contains "get https://github.com/getporto/porto/releases/download/v0.2.1/$asset"

case_dir="$tmp/invalid-version"
if run_install PORTO_INSTALL_DIR="$case_dir" PORTO_VERSION=0.2.1 sh "$repo_root/install.sh"; then
  printf 'FAIL: expected invalid PORTO_VERSION to fail\n'
  cat "$out"
  exit 1
fi
assert_contains "PORTO_VERSION must be latest or vX.Y.Z"

case_dir="$tmp/api-failure"
if run_install PORTO_INSTALL_DIR="$case_dir" MOCK_API_FAIL=1 sh "$repo_root/install.sh"; then
  printf 'FAIL: expected latest release API failure to fail\n'
  cat "$out"
  exit 1
fi
assert_contains "Could not determine the latest Porto release"
if [ -e "$case_dir/porto" ]; then
  printf 'FAIL: API failure should not install a binary\n'
  exit 1
fi

printf 'installer tests passed\n'
