---
title: porto self-update
description: Check for a newer stable Porto release and install its verified prebuilt binary for your platform.
---

`porto self-update` checks the latest stable GitHub release in `getporto/porto`, compares it with the running CLI version, and downloads the prebuilt binary for the current supported platform when an update is available. It verifies the binary's SHA-256 checksum against the release `SHA256SUMS` before replacing the current executable.

## Syntax

```sh
porto self-update [--check | --dry-run | --yes]
```

| Option | Meaning |
| --- | --- |
| `--check` | Report whether an update is available and which asset would be used without changing anything |
| `--dry-run` | Print the download URL, checksum URL, and executable path without downloading or replacing anything |
| `--yes` | Approve the update without an interactive prompt |

The options are mutually exclusive. When an update is needed and neither `--check`, `--dry-run`, nor `--yes` is given, Porto asks for confirmation in an interactive terminal. Non-interactive use requires `--yes`.

Supported platforms are Linux x86_64/arm64, macOS x86_64/arm64, and Windows x64. Updates are released as raw executables (`porto-<target>` or `.exe`) alongside the install archives and `SHA256SUMS`.

## Examples

### Checking for updates

When the installed version is current:

```sh
$ porto self-update --check
Porto is up to date (current 0.2.2, latest v0.2.2).
```

When a newer stable release exists:

```sh
$ porto self-update --check
Update available: 0.2.2 -> v0.2.3
Asset: porto-x86_64-unknown-linux-gnu
```

### Previewing the update

```sh
$ porto self-update --dry-run
Would download: https://github.com/getporto/porto/releases/download/v0.2.3/porto-x86_64-unknown-linux-gnu
Would verify SHA-256 from: https://github.com/getporto/porto/releases/download/v0.2.3/SHA256SUMS
Would replace: /home/ada/.local/bin/porto
```

### Running the update

```sh
$ porto self-update --yes
Downloading Porto v0.2.3 (porto-x86_64-unknown-linux-gnu)...
Self-update completed. Restart your terminal and verify with porto --version.
```

Porto stages the downloaded executable as a sibling temporary file with the existing permissions and replaces the current binary atomically on Unix. On Windows it uses a rename-aside fallback if the running executable is locked and removes the old binary with a short hidden cleanup after exit. `--check` and `--dry-run` do not download the binary. No Cargo or Rust toolchain is required.

Versions before `0.2.1` used a source-build self-update that compiled the update with Cargo. Running their old `self-update` still reaches `0.2.1`; after that, binary self-update is used.

## Errors

- Network or GitHub API failure: `Cannot check for Porto updates: ...`
- Unparseable or unstable release tag: `Cannot compare Porto versions: ...` or `Invalid Porto release tag: ...`
- Unsupported platform: `Unsupported platform for self-update: ...`
- Missing or mismatched checksum: `SHA-256 checksum verification failed for ...`
- Non-interactive approval without `--yes`: `Self-update requires an interactive terminal or --yes. ...`

On failure the existing binary is left unchanged.

## Related commands

- [Getting started](../../getting-started/) — install a compiled binary from GitHub Releases.
- [porto detect](../detect/) — verify the CLI after updating.
