---
title: Getting started
---
Compiled release binaries are available through the repository install scripts while `getporto.dev` is not yet hosted:

```sh
# Linux x86_64 and macOS x86_64/arm64
curl -fsSL https://raw.githubusercontent.com/getporto/porto/main/install.sh | sh

# Windows x64
powershell -ExecutionPolicy Bypass -c "irm https://raw.githubusercontent.com/getporto/porto/main/install.ps1 | iex"
```

The scripts download the matching GitHub Release asset and verify its SHA256 checksum before installation.

From the repository root, using stable Rust, run:

```sh
cargo run --locked -p porto-cli -- detect --path /path/to/project
cargo run --locked -p porto-cli -- doctor
```

`detect` checks one directory for PHP, Rust, Go, and JavaScript project files. `doctor` also runs version probes for native tools on your `PATH`. Use a trusted environment; probes have no timeout.

Preview a native package addition without running the manager:

```sh
cargo run --locked -p porto-cli -- add stripe --php --dry-run --path /path/to/project
```

In a PHP and JavaScript project, `porto add stripe` prompts for an ecosystem in a terminal. `--php` and `--js` select it explicitly. The selected native manager resolves and installs the package when you run without `--dry-run`.

Inspect declared direct dependencies without running native tools with `porto list`; add `--php`, `--js`, `--rust`, or `--go` to filter the report. Check native update reports with `porto outdated`; Cargo and Yarn Berry are reported as unsupported where no non-interactive command exists. Run native vulnerability advisories with `porto audit`; unsupported Cargo and Go audits fail explicitly instead of being reported as clean. Update within native constraints with `porto update`; preview first with `--dry-run`. Check for a newer Porto release with `porto self-update --check`, preview the source build with `--dry-run`, and approve an interactive update or use `--yes`.

Restore dependencies with `porto install`; add `--locked` for the selected manager's frozen mode where supported. Remove a direct dependency with `porto remove PACKAGE` using the same selector rules as `add`; Go Modules removal is reported as unsupported explicitly. Use `--dry-run` to print the native command without running it.

Use `porto add tailwind@3.3.2 --js` to request that version of `tailwindcss`, or `porto add tailwind@latest --js` to request npm's `latest` tag. An omitted version uses the native manager's default.

Validate a recipe locally before sharing it, optionally against a disposable fixture:

```sh
cargo run --locked -p porto-cli -- recipe validate /path/to/recipe.json --fixture /path/to/fixture
cargo run --locked -p porto-cli -- search tailwind
```

The [built-in Tailwind recipe for Astro](/integrations/) supports a read-only preview and interactive application; local JSON recipes can be selected with `integrate --recipe`. `--remote` without a URL uses the signed official GitHub Release catalog and embedded public key; `--remote <url>` selects a custom signed catalog, where custom URLs require `--public-key <hex>`. Verified results are cached locally and `--offline` reuses them.
