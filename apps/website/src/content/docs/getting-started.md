---
title: Getting started
description: Install Porto, inspect your project, and manage dependencies through native package managers.
---

Porto is a local CLI that keeps your native package managers in charge while adding a predictable workflow for dependency operations and framework integrations.

This guide covers the essentials. The [command reference](../commands/detect/) documents every command with examples across PHP, JavaScript, Rust, and Go, using the fictional projects listed in [Example projects](../examples/).

## Install Porto

Compiled release binaries are available for Linux x86_64/arm64, macOS x86_64/arm64, and Windows x64. The install scripts download the matching GitHub Release asset and verify its SHA-256 checksum before installing.

### Linux x86_64/arm64 and macOS x86_64/arm64

```sh
curl -fsSL https://getporto.dev/install | sh
```

### Windows x64 (PowerShell)

```powershell
powershell -ExecutionPolicy Bypass -c "irm https://getporto.dev/install | iex"
```

Verify the installation:

```sh
porto --version
```

`https://getporto.dev/install` redirects to the shell installer on Unix and to the PowerShell installer when the request comes from PowerShell; `https://getporto.dev/install.sh` and `https://getporto.dev/install.ps1` are also available directly. Before downloading, both installers check for an existing `porto` binary at the install destination or on your `PATH` and read its version. If it matches the target release or is newer, the installer exits without changing anything; if it is older, it updates the binary; if none is found, it installs fresh. Set `PORTO_VERSION=v0.2.2` to pin a release or `PORTO_INSTALL_DIR` to choose another destination. The Unix installer installs to `$HOME/.local/bin` by default and the Windows installer uses `%LOCALAPPDATA%\Programs\Porto\bin`. Linux builds require glibc 2.34 or newer.

## Detect your project

Porto works from the current directory, or from another project with `--path`:

```sh
porto --path /path/to/project detect
porto --path /path/to/project doctor
```

`detect` checks one directory for PHP/Composer, Rust/Cargo, Go Modules, and JavaScript manifests (npm, pnpm, Yarn, and Bun). `doctor` also probes the native tools available on your `PATH`. Tool probes have no timeout, so run them in a trusted environment.

## Work with native package managers

Porto delegates dependency changes to the native manager selected for the project. Use `--dry-run` to inspect the exact command without running it:

```sh
porto --path /path/to/project add stripe --php --dry-run
porto --path /path/to/project add tailwind@3.3.2 --js --dry-run
```

In a mixed PHP and JavaScript project, `porto add` prompts for an ecosystem in a terminal. Pass `--php` or `--js` to select it explicitly, and `--manager` when more than one JavaScript manager is detected. An omitted version uses the native manager's default; `@latest` requests its `latest` tag.

| Task | Command |
| --- | --- |
| List declared direct dependencies | `porto list` |
| Remove a direct dependency | `porto remove PACKAGE --php` |
| Restore dependencies | `porto install` |
| Restore with a frozen lockfile | `porto install --locked` |
| Preview dependency updates | `porto update --dry-run` |
| Report available updates | `porto outdated` |
| Report security advisories | `porto audit` |

`porto list` reads declared direct dependencies from `composer.json`, `Cargo.toml`, `package.json`, and `go.mod` without running a native manager. Filter with `--php`, `--js`, `--rust`, or `--go`.

Native tools own package resolution, installation, and manifest or lockfile changes. Porto preserves native output and exit status. Capabilities that a manager does not provide are reported explicitly instead of treated as successful — for example, Go Modules removal, Cargo and Go audit, and non-interactive outdated reports for Cargo and Yarn Berry. `porto install --locked` requires an existing `composer.lock` for Composer and uses the manager's frozen mode where supported.

## Recipes and remote catalogs

Recipe discovery works offline from the bundled catalog:

```sh
porto search tailwind
```

Load the signed official catalog from GitHub Releases with `--remote` without a URL:

```sh
porto search tailwind --remote
porto search filament --remote --offline
```

The remote bundle and its detached signature are verified with the embedded Ed25519 public key before use. Verified content is cached locally; `--offline` reuses that cache without network access. Custom remote URLs require an explicit `--public-key <hex>`. Continue with the [integration workflow](../integrations/) or validate a local recipe:

```sh
porto recipe validate /path/to/recipe.json --fixture /path/to/disposable-project
```

## Updating Porto

Check whether a newer stable GitHub release is available:

```sh
porto self-update --check
porto self-update
```

`porto self-update` downloads the prebuilt executable for your platform from the latest stable GitHub release, verifies its SHA-256 checksum against the release `SHA256SUMS`, and replaces the running binary. Use `--dry-run` to preview the asset URL and checksum source, or `--yes` for non-interactive updates. Versions before `0.2.1` still compile the update with Cargo once; after reaching `0.2.1`, updates use verified release binaries.

To remove Porto from this machine, run `porto uninstall`; see [porto uninstall](../commands/uninstall/) for `--dry-run`, `--yes`, and `--purge`.
