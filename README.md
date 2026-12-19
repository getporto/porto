# Porto

**All packages. One port.**

Porto is a local, framework-aware package integration CLI. It uses the package managers your project already has — Composer, npm, pnpm, Yarn, Bun, Cargo, and Go Modules — and handles the framework setup that usually comes after installing a package: configuration files, provider registration, initialization, and verification.

Native package managers remain in charge of resolving versions, installing packages, and updating native manifests and lockfiles. Porto does not replace them or edit lockfiles by hand. It detects what a project uses, delegates package operations to the right native manager, and applies a small, reviewable JSON Integration Recipe when a package needs framework-specific wiring.

## Why Porto exists

Most projects mix ecosystems. A Laravel app also has a JavaScript build, a Rust service may sit beside a Go tool, and every ecosystem has its own commands, conventions, and lockfile rules. Installing a package is usually the easy part; wiring it into the framework is where instructions get scattered, version-sensitive, or easy to get wrong.

Porto aims to make that last mile predictable:

- **One entry point across ecosystems.** Use the same CLI to detect, add, remove, list, update, audit, and integrate dependencies.
- **Native tools stay authoritative.** Package managers still own resolution, installation, manifests, and lockfiles.
- **Integrations are data, not scripts.** Integration Recipes are typed JSON files with bounded operations. They are not arbitrary shell scripts, and Porto plans and previews their changes before applying them.
- **Local-first by design.** Porto needs no account, backend, database, or telemetry. Remote recipe catalogs are optional and signed.
- **Small and inspectable.** The CLI is written in Rust, with a thin command layer over reusable libraries.

Porto is early-stage software. The `0.2.2` source tree provides native package-manager delegation, recipe validation and search, signed remote recipe catalogs, a 320-recipe official catalog, framework wiring for Astro integrations/Tailwind, Next.js App Router Tailwind and Dashild, and Filament 5 on Laravel PHP. Express, NestJS, Fastify, additional Astro/Laravel packages, Rust, and Go framework recipes are explicitly dependency-only and delegate installation to the native package manager without modifying application code. See the [roadmap](docs/roadmap.md).

## Install

Compiled release binaries are the recommended way to install Porto. The install scripts pick the correct binary for your platform, verify its SHA-256 checksum, and install it without requiring administrator privileges. Before downloading, they check for an existing `porto` binary at the install destination or on your `PATH` and read its version: a matching or newer installation is left untouched, an older one is updated, and a missing one is installed fresh.

### Linux and macOS

```sh
curl -fsSL https://raw.githubusercontent.com/getporto/porto/main/install.sh | sh
```

Supported platforms: Linux x86_64/arm64 (glibc 2.34+) and macOS x86_64/arm64. The default install location is `$HOME/.local/bin`.

### Windows

```powershell
powershell -ExecutionPolicy Bypass -c "irm https://raw.githubusercontent.com/getporto/porto/main/install.ps1 | iex"
```

Supported platform: Windows x64. The default install location is `%LOCALAPPDATA%\Programs\Porto\bin`, and the script adds it to your user `PATH`.

### Install options

Pin a specific release:

```sh
curl -fsSL https://raw.githubusercontent.com/getporto/porto/main/install.sh | PORTO_VERSION=v0.2.2 sh
```

If the installed version is already equal to or newer than the pinned release, the script exits without downloading or changing the binary. Without `PORTO_VERSION`, it resolves the latest stable release first.

Choose another install directory:

```sh
curl -fsSL https://raw.githubusercontent.com/getporto/porto/main/install.sh | PORTO_INSTALL_DIR="$HOME/bin" sh
```

On Windows, set `$env:PORTO_VERSION` or `$env:PORTO_INSTALL_DIR` before running `install.ps1`. You can also download the archives directly from [GitHub Releases](https://github.com/getporto/porto/releases/latest).

The documentation site is live at https://getporto-dev.vercel.app while the `getporto.dev` custom domain is pending. The install scripts remain at the GitHub raw URLs above until they are hosted on the custom domain.

Verify the installation:

```sh
porto --version
```

## Usage

Run Porto from a project directory, or point it at another project with `--path`:

```sh
porto --path /path/to/project detect
```

A typical first pass looks like this:

```sh
cd my-project
porto detect
porto doctor
porto list
```

- `detect` scans the directory for PHP/Composer, Rust/Cargo, Go Modules, and JavaScript manifests (npm, pnpm, Yarn, and Bun).
- `doctor` also probes the native tools on your `PATH` and reports what is missing.
- `list` shows declared direct dependencies grouped by ecosystem and section, without running a package manager or changing files.

### Common commands

| Task | Command |
| --- | --- |
| Detect the project stack | `porto detect` |
| Check tools and configuration | `porto doctor` |
| List direct dependencies | `porto list` |
| Add a package | `porto add stripe --php` |
| Add a JavaScript package | `porto add tailwind@3.3.2 --js` |
| Remove a package | `porto remove stripe --php` |
| Restore dependencies | `porto install` |
| Preview dependency updates | `porto update --dry-run` |
| Check outdated packages | `porto outdated` |
| Audit dependencies | `porto audit` |
| Search integration recipes | `porto search tailwind --remote` |
| Filter recipes by ecosystem/framework | `porto search serde --rust --framework axum` |
| Search Ferry Go/Rust ports and alternatives | `porto search filament --go` or `porto search filament --go --ferry` |
| Preview a framework integration | `porto integrate tailwindcss --dry-run` |
| Apply a framework integration | `porto integrate tailwindcss` |
| Check for a new Porto release | `porto self-update --check` |
| Preview uninstalling Porto | `porto uninstall --dry-run` |
| Uninstall Porto | `porto uninstall` |

Global behavior worth knowing:

- **Preview before running.** Most commands that invoke a native tool support `--dry-run` to print the exact command and working directory without executing it.
- **Pick an ecosystem explicitly in mixed projects.** `porto add stripe` prompts in a terminal when both PHP and JavaScript are available. Pass `--php` or `--js` to skip the prompt, and `--manager` when more than one JavaScript manager is detected.
- **Versions are passed through.** `porto add tailwind@3.3.2 --js` asks the native manager for that version. The Tailwind integration recipe configures Tailwind CSS 4, so use it with a compatible project.
- **Removal follows native behavior.** Go Modules removal is reported as unsupported because it depends on imports; the other supported managers have native removal commands.
- **Audit and outdated reports are native reports.** Porto preserves the native tool's output and exit behavior. Cargo and Go do not have built-in audit commands, and Cargo plus Yarn Berry do not have a built-in non-interactive outdated command; Porto reports those gaps explicitly instead of pretending the result is clean.
- **Integrations are planned first.** `porto integrate` shows the planned native commands, file edits, and verification steps. Sensitive steps such as installing a panel, running migrations, or creating a user require separate approval. For scripts, `--yes` approves required operations non-interactively and never substitutes for explicit optional flags such as `--migrate` or `--install-panel`.

### Integrations and recipes

The bundled catalog contains **320 official recipes**:

| Framework family | Recipes | Highlights |
| --- | --- | --- |
| Astro | 20 | Tailwind CSS 4, official framework integrations and adapters, plus dependency-only packages |
| Next.js App Router | 20 | Tailwind CSS 4, Dashild, Dashild with Better Auth, and dependency-only packages |
| Express | 20 | Dependency-only middleware and utility recipes |
| NestJS | 20 | Dependency-only module, validation, and utility recipes |
| Fastify | 20 | Dependency-only plugin recipes |
| Laravel PHP | 20 | Filament 5 wiring plus dependency-only ecosystem packages |
| Axum, Actix Web, Rocket, Warp, Poem | 20 each | Dependency-only crate recipes per framework |
| Gin, Echo, Fiber, Chi, Gorilla Mux | 20 each | Dependency-only module recipes per framework |

Wiring recipes preview exact file edits or framework CLI steps and fail closed on collisions. Dependency-only recipes check the declared framework version and delegate package installation to Composer, Cargo, Go, or the detected JavaScript manager; they do not write framework configuration or application code.

```sh
porto integrate tailwindcss --dry-run
porto integrate dashild --dry-run
porto integrate filament/filament --dry-run
porto integrate cors --dry-run
porto integrate serde --dry-run
porto integrate github.com/google/uuid --dry-run
```

Recipes are independent JSON files. Official recipes live in `recipes/official/` in this repository, and community recipes live in the separate [getporto/recipes](https://github.com/getporto/recipes) repository.

`porto search tailwind` searches the bundled catalog offline and supports `--php`, `--js`, `--rust`, `--go`, and `--framework <FRAMEWORK>` filters. When no recipe matches a compatible lookup, Porto also consults the optional Ferry directory for Laravel Go/Rust ports and alternatives; `--ferry` skips recipes and queries Ferry directly. Ferry results are third-party metadata and are never installed automatically. To load the official signed catalog from GitHub Releases, use `--remote` without a URL:

```sh
porto search tailwind --remote
porto integrate tailwindcss --remote --dry-run
porto search tailwind --remote --offline
```

Porto verifies the Ed25519 signature and every embedded recipe digest before using or caching remote content. Custom remote sources require an explicit `--public-key <hex>`. The bundled catalog remains available when `--remote` is omitted.

You can test a local recipe without changing a project:

```sh
porto recipe validate path/to/recipe.json --fixture /path/to/disposable-project
```

Do not point recipe validation fixtures at a real project you care about.

### Updating Porto

`porto self-update --check` checks the latest stable GitHub release. `porto self-update` downloads the raw prebuilt executable for the current platform from the official release, verifies its SHA-256 checksum against the release `SHA256SUMS`, and atomically replaces the running binary; it does not require Cargo or a Rust toolchain. Use `--dry-run` to see the asset URL and replacement target without downloading, and `--yes` for non-interactive approval. Versions before `0.2.1` used a source-build self-update that compiled the next release with Cargo; running `self-update` from them reaches `0.2.1`, after which binary self-update is used.

### Uninstalling Porto

Preview what will be removed, then uninstall the running binary:

```sh
porto uninstall --dry-run
porto uninstall
```

Use `--yes` for scripts. Porto keeps its recipe cache by default; add `--purge` to remove it as well:

```sh
porto uninstall --yes --purge
```

The command removes only the running Porto executable (and, with `--purge`, the local `<cache>/porto` directory). In shells that cache command locations, restart the shell or run `hash -r`. On Windows, the running executable is renamed and deleted by a short hidden cleanup shortly after the command exits, so no administrator terminal is needed; remove the installer-created user PATH entry manually if you want it gone.

## Documentation

The public documentation site is live at [getporto-dev.vercel.app](https://getporto-dev.vercel.app) while the `getporto.dev` custom domain is pending. The repository documentation lives in this repository:

- [Vision and non-goals](docs/vision.md)
- [Architecture](docs/architecture.md)
- [CLI specification](docs/specification.md)
- [Integration Recipes](docs/recipes.md) and [authoring guide](docs/contributing-recipes.md)
- [Recipe registry and signing](docs/registry.md)
- [Security model](docs/security-model.md)
- [Roadmap](docs/roadmap.md)
- [Competitive analysis](docs/competitive-analysis.md)
- [Laravel integration notes](docs/laravel-integrations.md)
- [Website source and local development](apps/website/README.md)
- [Community recipes repository](https://github.com/getporto/recipes)

## Build from source

Porto uses stable Rust (edition 2024, minimum Rust 1.85). From a clone of this repository:

```sh
git clone https://github.com/getporto/porto.git
cd porto
cargo build --locked --release -p porto-cli
./target/release/porto --version
```

To install that build on your machine:

```sh
cargo install --locked --path crates/porto-cli
```

The crate is named `porto-cli` and the installed executable is `porto`. Crates.io publication is not available yet; use GitHub Releases or the source build.

Run the test suite with:

```sh
cargo test --workspace --locked
```

For the full local checks, including formatting and Clippy, see [CONTRIBUTING.md](CONTRIBUTING.md). The opt-in real-tool checks are documented in [tests/README.md](tests/README.md).

## Contributing

Contributions are welcome. Read [CONTRIBUTING.md](CONTRIBUTING.md) and the [vision](docs/vision.md), [architecture](docs/architecture.md), and [roadmap](docs/roadmap.md) before making substantial changes.

Good places to help:

- **CLI and adapters:** improve native package-manager coverage and capability reporting.
- **Framework detection:** add well-grounded markers and version evidence.
- **Integration Recipes:** contribute framework transformations using typed operations and follow the [recipe contribution guide](docs/contributing-recipes.md).
- **Tests and docs:** add fixtures, platform coverage, and clear documentation.

Project code, comments, documentation, website copy, and default CLI messages are in English. Use temporary fixtures and mock executables; never run mutating integration tests against real developer projects. Report security issues privately as described in [SECURITY.md](SECURITY.md).

## License

Porto is released under the [MIT License](LICENSE).
