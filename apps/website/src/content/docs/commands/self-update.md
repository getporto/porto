---
title: porto self-update
description: Check for a newer stable Porto release and rebuild the CLI from the release commit.
---

`porto self-update` checks the latest stable GitHub release in `getporto/porto`, compares it with the running CLI version, and can rebuild Porto from the release commit with Cargo. It does not download a prebuilt binary yet.

## Syntax

```sh
porto self-update [--check | --dry-run | --yes]
```

| Option | Meaning |
| --- | --- |
| `--check` | Report whether an update is available without changing anything |
| `--dry-run` | Print the Cargo command without running it |
| `--yes` | Approve the update without an interactive prompt |

The options are mutually exclusive. When an update is needed and neither `--check`, `--dry-run`, nor `--yes` is given, Porto asks for confirmation in an interactive terminal. Non-interactive use requires `--yes`.

## Examples

### Checking for updates

When the installed version is current:

```sh
$ porto self-update --check
Porto is up to date (current 0.1.0, latest v0.1.0).
```

When a newer stable release exists, the output includes the resolved commit:

```sh
$ porto self-update --check
Update available: 0.1.0 -> v0.2.0
Commit: <40-character commit SHA>
```

### Previewing the update command

```sh
$ porto self-update --dry-run
Would run: cargo install --git https://github.com/getporto/porto.git --rev <commit> --locked --force porto-cli
```

### Running the update

```sh
$ porto self-update --yes
Running: cargo install --git https://github.com/getporto/porto.git --rev <commit> --locked --force porto-cli

...Cargo build and installation output...
Self-update completed. Restart your terminal and verify with porto --version.
```

The source build requires a Rust toolchain and network access, and it runs normal Cargo build scripts. Reinstalling with the install script is currently the fastest way to get a prebuilt binary update.

## Errors

- Network or GitHub API failure: `Cannot check for Porto updates: ...`
- Unparseable release tag: `Cannot compare Porto versions: ...`
- Non-interactive approval without `--yes`: `Self-update requires an interactive terminal or --yes. ...`
- Cargo failure: `cargo install failed: ...` with the Cargo exit code preserved.

## Related commands

- [Getting started](../../getting-started/) — install a compiled binary from GitHub Releases.
- [porto detect](../detect/) — verify the CLI after updating.
