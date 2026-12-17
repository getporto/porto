# Porto

**All packages. One port.**

Porto is a framework-aware package integration tool in development. Its goal is to install, configure, and connect dependencies to existing projects across languages and frameworks with a single command.

Native package managers resolve and install packages. Porto's JSON Integration Recipes describe the work that follows: configuration, framework registration, initialization, and Verification. Native manifests and lockfiles remain the source of truth.

## Install

Compiled release binaries are the recommended installation path. Until `getporto.dev` is hosted, use the GitHub raw script URLs:

```sh
# Linux x86_64 and macOS x86_64/arm64
curl -fsSL https://raw.githubusercontent.com/getporto/porto/main/install.sh | sh

# Windows x64 (PowerShell)
powershell -ExecutionPolicy Bypass -c "irm https://raw.githubusercontent.com/getporto/porto/main/install.ps1 | iex"
```

The scripts select the matching GitHub Release asset, verify its SHA256 checksum before extracting or executing it, and install to `$HOME/.local/bin` on Unix or `%LOCALAPPDATA%\Programs\Porto\bin` on Windows. Use `PORTO_VERSION=v0.1.0` to pin a release and `PORTO_INSTALL_DIR` to change the destination. Once the domain is available, the same scripts can be served from `getporto.dev/install.sh` and `getporto.dev/install.ps1`.

## What works today

The local CLI provides `detect`, `doctor`, `add`, `remove`, `install`, `update`, `outdated`, `audit`, `list`, `self-update`, `integrate`, and `recipe validate` for Tailwind CSS 4 on supported Astro projects and Filament 5 on supported Laravel PHP applications. Bundled recipes are JSON files under `recipes/official/`; `integrate --recipe <file>` loads a local JSON recipe, and `recipe validate` checks syntax and an optional fixture plan without executing commands. Detection inspects one directory for PHP/Composer, Rust/Cargo, Go modules, and JavaScript (npm, pnpm, Yarn, and Bun). Doctor also runs version probes on `PATH`. `add` selects a target and delegates to the native manager. Native tools resolve packages, run installation, and own manifest and lockfile changes.

From the repository root, using stable Rust (edition 2024; declared minimum 1.85):

```sh
cargo run --locked -p porto-cli -- detect --path /path/to/project
cargo run --locked -p porto-cli -- doctor
cargo run --locked -p porto-cli -- add stripe --php --dry-run --path /path/to/project
cargo run --locked -p porto-cli -- remove stripe --php --dry-run --path /path/to/project
cargo run --locked -p porto-cli -- install --dry-run --path /path/to/project
cargo run --locked -p porto-cli -- list --path /path/to/project
cargo run --locked -p porto-cli -- update --dry-run --path /path/to/project
cargo run --locked -p porto-cli -- outdated --dry-run --path /path/to/project
cargo run --locked -p porto-cli -- audit --dry-run --path /path/to/project
cargo run --locked -p porto-cli -- self-update --check
cargo run --locked -p porto-cli -- integrate tailwindcss --dry-run --path /path/to/astro-project
cargo run --locked -p porto-cli -- integrate filament/filament --dry-run --path /path/to/laravel-project
cargo run --locked -p porto-cli -- recipe validate recipes/official/tailwindcss-astro/recipe.json --fixture /path/to/astro-project
cargo run --locked -p porto-cli -- recipe index --recipes-dir recipes --output recipes/index.json
cargo run --locked -p porto-cli -- search tailwind
cargo run --locked -p porto-cli -- integrate tailwindcss --recipe /path/to/recipe.json --dry-run --path /path/to/astro-project
cargo install --locked --path crates/porto-cli
```

For a mixed PHP and JavaScript project, `porto add stripe` prompts for the ecosystem in a terminal. Use `--php` or `--js` to skip that prompt; use `--manager` if the JavaScript target has more than one detected manager. `--dry-run` prints the native command and working directory without starting the tool.

`porto add tailwind@3.3.2 --js` uses Porto's `tailwind` alias for `tailwindcss` and requests that version from the native manager. Use `tailwind@latest` for the registry's `latest` tag, or omit the version to use the manager's default. `add` installs the package; the Tailwind integration recipe configures Tailwind **4**.

`porto remove` removes a direct dependency through the selected native manager: Composer `remove`, npm `uninstall`, and pnpm/Yarn/Bun/Cargo `remove`. It accepts the same canonical names and aliases as `add`, rejects version selectors, and reports Go Modules removal as unsupported because removal depends on imports. `--dry-run` prints the command without executing it.

`porto audit` delegates a security-advisory report to the selected native manager: Composer `audit --no-interaction`, npm/pnpm/Bun `audit`, Yarn 1 `audit`, and Yarn 2+/Berry `npm audit`. Cargo and Go Modules are reported as unsupported because they have no built-in audit command; an unsupported result fails and is never treated as clean. Native report output and exit status are preserved, so findings fail the command. Use `--dry-run` to inspect the native command without network access.

`porto outdated` delegates a read-only update report to the selected native manager: Composer `outdated --direct`, npm/pnpm/Yarn 1/Bun `outdated`, and Go `go list -u -m all`. Cargo and Yarn 2+/Berry are reported as unsupported because they lack a built-in non-interactive outdated command. Native output and network access are preserved; npm, pnpm, and Yarn 1 exit status 1 with report output is treated as a successful report. Use `--dry-run` to inspect the native command without network access.

`porto update` delegates dependency updates to the selected native manager within its declared constraints: Composer/npm/pnpm/Bun/Cargo use `update`, Yarn uses `upgrade` or `up` depending on the project, and Go uses `go get -u ./...`. Use `--dry-run` to inspect the native command first; Porto never forces a major upgrade.

`porto self-update` checks the latest stable GitHub release and, after approval, runs `cargo install --git https://github.com/getporto/porto.git --rev <commit> --locked --force porto-cli`. Use `--check` to inspect availability, `--dry-run` to print the command, and `--yes` for noninteractive approval. This source build requires Cargo and network access and runs normal Cargo build scripts; release binaries are not downloaded by this command yet.

`porto list` reads declared direct dependencies from `composer.json`, `Cargo.toml`, `package.json`, and `go.mod`, grouped by ecosystem and dependency section without running a native manager or modifying files. Composer platform requirements and Go `// indirect` entries are omitted. Filter with `--php`, `--js`, `--rust`, or `--go`.

`porto install` restores dependencies through the selected native manager. Use `--locked` for the manager's frozen/locked mode where supported: Composer requires an existing `composer.lock`, npm uses `npm ci`, pnpm and Bun use their frozen-lockfile flags, Yarn selects `--immutable` or `--frozen-lockfile` from project evidence, and Cargo uses `cargo fetch --locked`. Go Modules has no generic locked mode and reports that explicitly. `--dry-run` prints the command without executing it.

An [integration plan](docs/specification.md#layer-b--intelligent-package-integration) shows native commands, edits, and planned Verification. Pass `--dry-run` for a read-only preview. The [Filament recipe](docs/specification.md#implemented-filament-integration) asks separately before installing the panel, running pending migrations, or creating a user. Scripts can use `--yes` with explicit action flags and pipe a password through stdin. Recipes are independent JSON files: official recipes live under `recipes/official/` in this repository, while community recipes live in the separate curated repository [getporto/recipes](https://github.com/getporto/recipes). Contributors can validate local recipes with `recipe validate` and test them with `integrate --recipe`. `recipes/index.json` is the committed static catalog with recipe paths and SHA-256 digests; `porto search` queries the bundled index offline, and `--index` accepts a local index file. `porto search tailwind --remote` and `porto integrate tailwindcss --remote --dry-run` load the signed official GitHub Release catalog using the embedded official key; passing `--remote <url>` selects another signed bundle, with custom URLs requiring `--public-key <hex>`. Porto verifies the Ed25519 signature and every embedded recipe digest and caches only verified content; add `--offline` to use the verified cache without network access. Recipe headers may include printable ASCII art and a limited terminal color. See the [Laravel reservations](docs/laravel-integrations.md) for future integrations.

## Design and development

- [Vision and non-goals](docs/vision.md)
- [Architecture](docs/architecture.md) and [CLI specification](docs/specification.md)
- [Integration Recipes](docs/recipes.md), [Recipe Registry](docs/registry.md), and [security model](docs/security-model.md)
- [Competitive analysis](docs/competitive-analysis.md) and [roadmap](docs/roadmap.md)
- [Contributing](CONTRIBUTING.md) and [website development](apps/website/README.md)

Porto is MIT-licensed. The CLI uses Rust and Clap in a Cargo workspace. The crate is `porto-cli` and the executable is `porto`. Public distribution is planned through GitHub Releases and crates.io. The Astro + Starlight website targets `getporto.dev` on Cloudflare Pages. A future desktop application would use Tauri.
