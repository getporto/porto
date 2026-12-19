# CLI specification

## Implemented bootstrap

`porto --help`, `porto --version`, `porto detect`, `porto doctor`, `porto uninstall`, and global `--path` (default `.`) are available. An invalid project directory exits 1. For a valid directory, `detect` and `doctor` exit 0 even when no manifests are found or probes fail. Output is human-readable text.

Detection reads one directory: `composer.json` indicates Composer, `Cargo.toml` Cargo, `go.mod` Go Modules, and `package.json` JavaScript. JavaScript evidence includes `packageManager` (supported name followed by `@` and a nonempty value; the bootstrap does not validate the version range) and native lockfile names: `package-lock.json`, `npm-shrinkwrap.json`, `pnpm-lock.yaml`, `yarn.lock`, `bun.lock`, and `bun.lockb`. Conflicting candidates are listed in npm, pnpm, Yarn, Bun order with warnings. Missing or invalid JavaScript manager evidence can produce warnings. Detection does not execute project code.

Framework detection is read-only and reports declared evidence and warnings separately from manager warnings. JavaScript manifests detect Next.js (with App Router route-file evidence, or a Pages Router/incompatible warning), Astro, Express, NestJS (`@nestjs/core`), and Fastify. Cargo manifests detect Axum, Actix Web, Rocket, Warp, and Poem from `[dependencies]`, `[dev-dependencies]`, or `[build-dependencies]`. `go.mod` detects Gin, Echo v4, Fiber v3, Chi v5, and Gorilla Mux with their required module paths and versions. Selected-directory workspace/monorepo discovery remains unsupported.

Doctor also probes `composer`, `cargo`, `go`, `node`, `npm`, `pnpm`, `yarn`, and `bun` using `--version` (`go version` for Go). Probes use the caller's environment, suppress child output, and have no timeout. A version probe does not establish integration compatibility.

## Layer A — Universal package management

Operations delegate to the native manager or its authoritative registry; `list` is read-only manifest inspection, and `outdated`/`audit` are native read-only reports. `add`, `remove`, `install`, `update`, `outdated`, `audit`, and `list` are implemented alongside `detect` and `doctor`; the remaining operation below is planned.

| Invocation | Contract |
|---|---|
| `porto add tailwindcss` | Implemented: add a direct dependency to one selected native target |
| `porto remove tailwindcss` | Implemented: remove a direct dependency where native semantics support it |
| `porto install` | Implemented: restore dependencies; `--locked` where supported |
| `porto update` | Implemented: update within native constraints with `--dry-run` |
| `porto outdated` | Implemented: native read-only update report where supported |
| `porto list` | Implemented: report declared direct dependencies grouped by ecosystem |
| `porto search tailwindcss` | Query authoritative metadata and return canonical IDs (recipe catalog search is implemented; package-registry search is not) |
| `porto audit` | Implemented: report supported native advisories; unsupported fails, never clean |

### Selecting an ecosystem

Use `porto add PACKAGE` to delegate a single package addition. When a single ecosystem is detected, select it. When several are detected, an interactive terminal shows a numbered menu with no preselected answer. In noninteractive mode, an ambiguous selection fails before invoking a native tool and lists available choices. Porto never queries registries to choose an ecosystem.

Use `--php`, `--js`, `--rust`, or `--go` to skip the ecosystem prompt. These mutually exclusive flags select an ecosystem, not a manager. If npm and pnpm both match, `--js` still requires a choice: select one in the terminal or pass `--manager`. For a valid `package.json` with no manager pin or lockfile, an explicit `--manager npm`, `pnpm`, `yarn`, or `bun` supplies the missing choice. Selectors must match the detected project. `--path` selects the directory; Porto does not discover ancestor manifests or workspace members.

For example, in a directory containing `composer.json` and a pnpm project, `porto add stripe --js` runs `pnpm add stripe`. `porto add stripe --php` runs `composer require stripe/stripe-php` using the built-in alias verified against [Packagist](https://packagist.org/packages/stripe/stripe-php). Other Composer packages require `vendor/package`. Identical names in crates.io and npm are separate packages; the selected ecosystem determines the native manager.

Native mappings are `composer require`, `npm install`, `pnpm add`, `yarn add`, `bun add`, `cargo add`, and `go get`. Porto passes arguments and an explicit working directory directly to the tool. It inherits native configuration, terminal I/O, and lifecycle behavior, and reports a native nonzero exit code when representable. It neither writes manifests or lockfiles itself nor computes dependency versions. `--dry-run` prints the command and directory without starting the manager.

Use `PACKAGE@VERSION` or `PACKAGE@TAG` for an explicit selector. Porto preserves the selector for npm-family tools, Cargo, and Go; for Composer it translates `vendor/package@dev-main` to `vendor/package:dev-main`. Selectors are interpreted by the native tool: npm dist-tags such as `latest` and `next` are not guaranteed to have meaning in other ecosystems. Without a selector, the native manager chooses the version using its ordinary defaults and project constraints. `porto add tailwind@3.3.2 --js` uses the built-in `tailwind` alias for `tailwindcss` and requests `tailwindcss@3.3.2`; scoped packages such as `@scope/package@next` also work. URLs, paths, arbitrary version ranges, and native flag passthrough are not supported.

Capability gaps remain explicit: for example, `go mod tidy` is not a generic remove command. Native manifests and lockfiles remain authoritative.

### Installing dependencies

`porto install` selects one target using the same ecosystem, manager, ambiguity, and selector rules as `porto add`. It delegates installation to the native manager with an explicit working directory and inherits native configuration, terminal I/O, and lifecycle behavior. It does not write manifests or lockfiles itself and does not run `cargo install`.

| Manager | `porto install` | `porto install --locked` |
|---|---|---|
| Composer | `composer install` | requires `composer.lock`, then `composer install` |
| npm | `npm install` | `npm ci` |
| pnpm | `pnpm install` | `pnpm install --frozen-lockfile` |
| Yarn | `yarn install` | `yarn install --immutable` for Yarn 2+/Berry evidence, otherwise `yarn install --frozen-lockfile` |
| Bun | `bun install` | `bun install --frozen-lockfile` |
| Cargo | `cargo fetch` | `cargo fetch --locked` |
| Go Modules | `go mod download` | unsupported explicitly; no generic locked flag is pretended |

`--dry-run` prints the native command and directory without starting it; it still performs read-only locked-mode checks such as requiring `composer.lock`. Native nonzero exit codes are propagated when representable. Dependency updates, listing, and audits have their own sections below; package-registry search remains planned.

### Removing dependencies

`porto remove PACKAGE` uses the same ecosystem, manager, ambiguity, selector, and alias resolution rules as `porto add`. It delegates removal to the native manager with an explicit working directory and does not edit manifests or lockfiles itself:

| Manager | Native command |
|---|---|
| Composer | `composer remove PACKAGE` |
| npm | `npm uninstall PACKAGE` |
| pnpm | `pnpm remove PACKAGE` |
| Yarn | `yarn remove PACKAGE` |
| Bun | `bun remove PACKAGE` |
| Cargo | `cargo remove PACKAGE` |
| Go Modules | unsupported explicitly: no generic remove command; removal and tidy depend on imports |

`porto remove` rejects version or tag selectors because removal targets the dependency name; use `porto add PACKAGE@VERSION` to change a requested version. `--dry-run` prints the planned command without executing it. Native nonzero exit codes propagate, and capability gaps are reported explicitly instead of running `go mod tidy` as a pretended generic removal.

### Updating dependencies

`porto update` selects one target with the same rules as `add`, `remove`, and `install`, then delegates the update to the native manager without forcing a major upgrade:

| Manager | Native command |
|---|---|
| Composer | `composer update` |
| npm | `npm update` |
| pnpm | `pnpm update` |
| Yarn | `yarn upgrade` for Yarn 1 evidence, `yarn up` for Yarn 2+/Berry |
| Bun | `bun update` |
| Cargo | `cargo update` |
| Go Modules | `go get -u ./...` |

`--dry-run` prints the command without running it. Actual updates inherit native configuration, terminal I/O, and lifecycle behavior and may modify native manifests or lockfiles through the native tool. Porto does not resolve versions, does not add `--latest` or `--force`, and does not edit dependency metadata itself. Native nonzero exit codes propagate.

### Reporting available updates

`porto outdated` selects one target with the same rules as `add` and delegates a native read-only report:

| Manager | Native command |
|---|---|
| Composer | `composer outdated --direct --no-interaction` |
| npm | `npm outdated` |
| pnpm | `pnpm outdated` |
| Yarn | `yarn outdated` for Yarn 1 evidence |
| Bun | `bun outdated` |
| Cargo | unsupported explicitly; use the external `cargo-outdated` tool |
| Go Modules | `go list -u -m all` |
| Yarn 2+/Berry | unsupported explicitly; use the interactive upgrade workflow or an external tool |

`--dry-run` prints the command without executing it or accessing the network. Actual reports inherit native configuration, credentials, registry access, and cache behavior. Porto does not edit manifests or lockfiles. Native stdout/stderr is preserved. npm, pnpm, and Yarn 1 use exit status 1 when they find updates; Porto treats that as a successful report only when the native command produced stdout, while failures without report output remain failures. Go's report includes indirect modules and may populate the module cache; Composer restricts its report to direct dependencies.

### Auditing dependencies

`porto audit` selects one target using the same rules as `add` and delegates a native advisory report:

| Manager | Native command |
|---|---|
| Composer | `composer audit --no-interaction` |
| npm | `npm audit` |
| pnpm | `pnpm audit` |
| Yarn 1 | `yarn audit` |
| Yarn 2+/Berry | `yarn npm audit` |
| Bun | `bun audit` |
| Cargo | unsupported explicitly; `cargo audit` is not built in |
| Go Modules | unsupported explicitly; `govulncheck` is not built in |

`--dry-run` prints the command without executing it or accessing the network. Actual reports inherit native configuration, credentials, registry access, and lifecycle/output behavior; they may contact registries and caches. Porto does not edit manifests or lockfiles. Native stdout/stderr and exit status are preserved, including nonzero findings, so audit failures remain visible to CI. Unsupported managers return a nonzero error and emit an explicit message that no audit was performed; they are never reported as clean. Unsupported native audit checks are not replaced with approximate scans.

### Updating Porto itself

`porto self-update` checks the latest stable release of `getporto/porto` through the GitHub Releases API and compares its tag (`vX.Y.Z`) with the compiled version. It supports Linux x86_64/arm64, macOS x86_64/arm64, and Windows x64; unsupported platforms fail explicitly. `--check` reports whether an update exists and the release asset name; `--dry-run` prints the raw binary URL, checksum URL, and current executable path without downloading or modifying anything. Actual execution requires an interactive confirmation or `--yes`.

The update downloads the raw release asset `porto-<target>` (or `.exe` on Windows) and the release `SHA256SUMS`, verifies the asset's SHA-256 against the matching line, and then replaces the current executable. Checksums are bounded to 256 KiB and binaries to 64 MiB; drafts/prereleases and non-stable tags fail closed. Replacement stages a sibling temporary file with existing permissions and uses an atomic rename on Unix or a rename-aside fallback on Windows where a running executable may be locked, followed by a bounded hidden cleanup of the renamed old binary after exit. It does not edit the recipe cache and does not require Cargo. For tests and debug builds, `PORTO_RELEASE_API_URL` and `PORTO_RELEASE_BASE_URL` may point at a mock release server; release builds ignore these overrides. If no stable release exists, the API fails, the platform is unsupported, or checksum verification fails, nothing is replaced.

### Uninstalling Porto

`porto uninstall` removes the currently running Porto executable and does not need a project directory. `--dry-run` prints the binary and cache paths without deleting anything; removal requires an interactive `[y/N]` confirmation or `--yes`. By default the recipe cache at `<cache base>/porto` (using `PORTO_CACHE_DIR`, `XDG_CACHE_HOME`, `HOME/.cache`, or `LOCALAPPDATA` as in remote recipe caching) is kept; `--purge` also removes it. The binary is removed with a regular file unlink/delete and the purge refuses a symlinked cache path or a cache path containing the running binary. Empty install directories and shell PATH entries are left untouched. On Windows, where a running executable cannot be unlinked directly, the running binary is renamed to a generated sibling temporary name and a hidden `cmd.exe` cleanup task deletes that exact generated file after the process exits, retrying briefly; if renaming or scheduling fails, the original filename is restored and the command fails. No elevated terminal is required, and the installer-managed PATH entry must still be removed manually.

### Listing dependencies

`porto list` reads manifests in the selected directory only and reports declared direct dependencies grouped by ecosystem and section. It never launches a native manager, contacts a registry, or modifies files. Use `--php`, `--js`, `--rust`, or `--go` to filter the report; conflicting flags fail.

- **PHP (`composer.json`):** `require` and `require-dev`. Composer platform requirements such as `php`, `ext-*`, `lib-*`, and `composer-*` are omitted.
- **Rust (`Cargo.toml`):** `dependencies`, `dev-dependencies`, `build-dependencies`, and target-specific equivalents. String versions, `{ version = "..." }`, `path`, and `git` forms are shown; optional fields are not interpreted.
- **JavaScript (`package.json`):** `dependencies`, `devDependencies`, `peerDependencies`, and `optionalDependencies`.
- **Go (`go.mod`):** direct `require` entries from single-line and block forms; entries marked `// indirect` are omitted. `replace`/`exclude` and transitive module graph resolution are not performed.

Malformed manifests fail with an explicit parse error. An empty directory exits successfully with `No supported manifests found.`; a manifest with no direct dependencies reports that fact. This command reports declared constraints, not resolved/installed versions from lockfiles.

## Layer B — Intelligent package integration

### Implemented recipes and local validation

Recipes are independent JSON files: bundled recipes live under `recipes/official/<name>/recipe.json`; community-local recipes can be supplied with `--recipe <file>`. The engine validates schema v1, rejects unknown fields and duplicate dependencies, accepts only canonical registry names and typed supported steps, checks compatibility bounds, and optionally renders printable-ASCII art with a safe terminal color. The [recipe schema](recipes.md) documents every field and the exact limits.

`porto recipe validate <recipe.json> [--fixture <project>]` validates a local file offline. Without a fixture it checks structure, schema, capabilities, canonical dependencies, compatibility ranges, and presentation. With a fixture it also runs the read-only planner against that project without modifying files or launching processes. Use `porto --path <fixture> integrate <package> --recipe <recipe.json>` for an explicitly approved test in a disposable project. `porto recipe index --recipes-dir recipes --output recipes/index.json` generates the committed static catalog with recipe paths and SHA-256 digests; `porto search QUERY [--index <file>]` searches the bundled or a local index by ID, package, alias, or framework. Search supports mutually exclusive `--php`, `--js`, `--rust`, and `--go` ecosystem filters and `--framework <FRAMEWORK>` (canonical framework names plus aliases such as `next`, `laravel`, and `actix`). Conflicting ecosystem/framework filters fail before loading the catalog. `porto recipe bundle` builds the catalog payload including validated recipe contents; `porto recipe keygen` and `porto recipe sign` manage Ed25519 keys and detached signatures for approved publication.

`porto search QUERY --remote` and `porto integrate <package> --remote --dry-run` omit the URL to use the official GitHub Release catalog `https://github.com/getporto/porto/releases/latest/download/porto-recipes-registry.json` with the embedded official Ed25519 public key. Passing `--remote <url>` downloads that signed bundle and its `.sig` sibling over HTTP(S); custom URLs require `--public-key <hex>`, while official `https://github.com/getporto/porto/releases/` URLs use the official key by default. The CLI verifies the Ed25519 signature over the exact bundle bytes and each embedded recipe's SHA-256 and metadata, then caches verified content under the user cache directory (or `$PORTO_CACHE_DIR`). `--offline` uses only the previously verified cache for the same URL and still verifies the signature with the resolved key; missing or tampered cache entries fail explicitly. A failed online request never falls back to cache. Without `--remote`, `search` remains offline against the bundled or local `--index` metadata unless no recipe matches and the optional Ferry discovery provider is consulted as described below.

### Ferry discovery provider

When recipe search has no match, Porto can query the third-party [Ferry directory](https://ferrypkg.xyz) for Laravel Go and Laravel Rust packages and ports. Ferry results are discovery metadata, not Porto recipes: they are never installed automatically, are shown with source/provenance links, and remain subject to review. `--ferry` skips recipe catalogs and queries Ferry directly; combining it with `--index`, `--remote`, `--public-key`, or `--offline` is rejected.

- Recipes are always searched first unless `--ferry` is present. If `--go` is selected Ferry targets Go; `--rust` targets Rust; omitting both queries both target languages. Explicit `--js` or `--php` does not consult Ferry. Automatic fallback requires no `--framework` filter; `--ferry` rejects `--framework` because Ferry searches Laravel Go/Rust packages by keyword/language rather than Porto recipe frameworks.
- A Composer-style query (`vendor/package`) checks Ferry `/api/ports?php_package=...` for official and community ports (`official_port` before `community_port`). When no port exists, it searches `/api/packages?q=<package-name>&kind=package` for alternatives built new for Laravel Go/Rust and clearly labels them as not ports of the PHP package.
- A keyword query uses Ferry `/api/packages?q=...&language=<go|rust>&kind=package`, ranked by port status, maintenance status, and stars. Output includes package identity, install command, version/release, maintenance, license, repository, and Ferry page, with control characters sanitized and long fields truncated.
- HTTP requests use bounded connect/read/write timeouts, a 512 KiB response limit, JSON parsing, and URL-encoded parameters. `PORTO_FERRY_URL` can override the default `https://ferrypkg.xyz` base URL for a self-hosted mirror or tests and must use `http://` or `https://`. An explicit `--ferry` request reports network or parse failures as nonzero errors; an automatic fallback reports the failure as a warning while preserving the recipe search result.

### Implemented Astro integration

`porto integrate tailwindcss --path /path/to/project` selects the bundled JSON `tailwindcss/astro` recipe. `--recipe <file>` selects a local JSON recipe targeting the same supported package instead. `--dry-run` previews without applying.

- Use a selected standalone root with `package.json` declaring Astro `5.2.0` through the end of 7.x as an exact version or caret triplet. The latest Astro 7 release is the primary integration test; representative Astro 5 and 6 versions are regression cases. Porto checks the declared constraint, not the installed Astro version. A single supported JavaScript manager must be indicated by `packageManager` or lockfile evidence. A conflicting or unknown manager stops planning.
- The recipe previews adding missing `tailwindcss` and `@tailwindcss/vite` dependencies at `^4` through the native manager. A compatible existing declaration is preserved. The legacy `@astrojs/tailwind` package and unsupported dependency declarations block planning.
- The recipe handles the empty `defineConfig({})` starter in `astro.config.mjs`, including the official minimal template with its starter comments, and recognizes the exact resulting Vite wiring. It creates `src/styles/global.css` unless the expected stylesheet already exists. It plans a stylesheet import in `src/layouts/Layout.astro`, or `src/pages/index.astro` if that layout is absent. The selected file must have no frontmatter, empty frontmatter, or the exact stylesheet-only frontmatter this recipe proposes. The preview does not infer that other pages use the selected layout.
- Preview shows the root, built-in recipe version, framework evidence, native manager, ordered operations, known file edits, and planned Verification. Unsupported forms, conflicting files, and linked paths stop planning. Dry-run makes no writes, subprocesses, or registry requests. Native side effects and lockfile contents are not predicted.
- Apply requires an interactive terminal and the answer `yes` to the displayed plan, or `--yes` for noninteractive required operations. A no-op needs no approval. Porto replans before invoking the manager and checks the file edits again after a successful native command. If the manager fails, it skips recipe file edits; native changes may remain. Porto verifies the supported dependency declarations and source wiring after applying, without building or running the application. An interrupted or partial apply is not transactional; review the reported changes and preview again before retrying.

### Implemented Next.js App Router integrations

`porto integrate dashild` (or `dashild/nextjs-app-router`) and `porto integrate dashild-auth` (`dashild-better-auth/nextjs-app-router`) target an existing standalone Next.js 15–16 App Router project using pnpm, Prisma 7 with a `prisma-client` generator, and a recognized Prisma client module. The planner requires an App Router directory with route files and fails closed for Pages Router projects, ambiguous managers, incompatible Next versions, non-pnpm projects for Dashild, or unsupported Prisma declarations.

The read-only plan lists dependency installs through pnpm, the exact `generator dashild` block to append to `prisma/schema.prisma`, `pnpm exec prisma generate`, `pnpm exec dashild init --auth none|better-auth --path /admin --yes`, every created/updated path, and the optional `pnpm exec prisma migrate deploy`. It verifies metadata format version 1 and runs `dashild doctor --json` when resource files exist. Existing panel, auth, route, generator, or Prisma auth-model collisions stop planning instead of being overwritten. For Better Auth, the schema is regenerated after Dashild appends its auth models. `--yes` approves required operations non-interactively; `--migrate` independently selects pending migrations and never runs implicitly. User bootstrap remains application-specific and is not run by Porto.

`porto integrate tailwindcss` selects `tailwindcss/nextjs-app-router` on a compatible Next.js App Router project. It installs `tailwindcss` and `@tailwindcss/postcss` through the detected manager, creates or verifies `postcss.config.mjs`, and prepends the Tailwind import to the existing App Router global stylesheet while preserving its existing CSS. Conflicting PostCSS configuration or missing global stylesheet fails planning.

### Implemented Filament integration

`porto integrate filament/filament` (or `porto integrate filament`) uses the bundled JSON `filament/laravel-php` recipe and [Filament's native panel installation workflow](https://filamentphp.com/docs/5.x/introduction/installation). `--recipe <file>` can load a local JSON recipe for the same supported family. It requires an installed Laravel PHP application with `vendor/autoload.php`, `bootstrap/providers.php`, and Laravel 11.28+, 12.x, or 13.x in `composer.lock`. Composer checks the runtime, extensions, and remaining platform constraints. Configure the application key and target database before setup; Porto does not generate keys or change database wiring.

Dry-run performs no subprocesses, credential reads from stdin, or file changes. In a terminal Porto asks before starting the integration and prompts separately for each eligible optional step:

1. If needed, delegate `composer require filament/filament:^5.0 --no-interaction --no-scripts --no-plugins`. Disabling Composer scripts and plugins keeps this step separate from approved Artisan operations.
2. With panel approval, run `php artisan package:discover --no-interaction` and then `php artisan filament:install --panels --no-interaction`. Filament registers its provider, publishes assets, and can update `composer.json` and `.gitignore`. Porto skips an already registered admin panel, refuses unexpected provider layouts, and checks for the admin login route after installation.
3. With migration approval, run `php artisan migrate --no-interaction` against Laravel's configured database. This runs **all pending Laravel migrations**, not only changes related to Filament. Porto never adds Laravel's `--force` flag.
4. With user approval, run `make:filament-user` for the `admin` panel after verifying its login route. The interactive command takes credentials directly from Artisan. Production access still follows the application's Filament user authorization rules.

Without a terminal, `--yes` approves the dependency step and suppresses prompts. It does not approve any optional action. Select them independently with `--install-panel`, `--migrate`, and `--create-user`. For scripted user creation, pass `--user-name`, `--user-email`, and `--password-stdin`. Provide one password line of at least eight characters from your secret source. Porto passes it to the native Artisan command through a pipe, with no password in OS arguments or logs:

```sh
porto integrate filament/filament --path /path/to/laravel-project --yes \
  --install-panel --migrate --create-user \
  --user-name "Panel Admin" --user-email admin@example.test \
  --password-stdin < /path/to/protected-password-file
```

Porto checks preview inputs again before execution, and changes to captured database configuration files stop subsequent database steps. The first failed command stops the sequence; completed package, file, and database changes are retained. User creation requires a reachable database with the application's user schema and will not replace an existing account in scripted mode.

### CI recipe verification

The `Recipes` GitHub Actions workflow builds and tests the workspace, validates every tracked recipe JSON and `recipes/index.json`, validates all 320 official fixtures, and runs a four-job matrix (`js`, `rust`, `go`, `laravel`) that applies every fixture in a disposable copy with deterministic mock native executables (`tests/fake-bin/`) and then re-plans it to confirm no required operations remain. The mocks update native manifests without network access; they exercise plan/apply/revalidation behavior for all recipes within free-tier limits. Wiring recipes with real external CLIs remain covered by unit/CLI tests and the manual `Real Integration` workflow, which performs real Astro/Tailwind, Laravel/Filament, and Next.js/Dashild installs on disposable projects.

### Implemented dependency-only recipes

The bundled catalog contains 320 official recipes. Express, NestJS, Fastify, additional Astro packages, Laravel ecosystem packages, and all Rust and Go framework recipes use only `install_dependencies`: they verify the declared framework version, delegate missing packages to the native manager (`pnpm`/`npm`/`yarn`/`bun`, `composer`, `cargo`, or `go`), verify dependency declarations, and do not modify application source or configuration. The plan states that framework wiring remains in the application.

- JavaScript/TypeScript (100 recipes): Astro (20), Next.js App Router (20, including Tailwind, Dashild, and Dashild Better Auth), Express (20), NestJS (20), Fastify (20).
- Rust (100 recipes): Axum, Actix Web, Rocket, Warp, and Poem (20 common crate integrations each).
- Go (100 recipes): Gin, Echo, Fiber, Chi, and Gorilla Mux (20 common module integrations each).
- Laravel PHP (20 recipes): Filament, Pint, Debugbar, IDE Helper, Pail, Livewire, Horizon, Telescope, Sanctum, Fortify, Socialite, Scout, Cashier, Reverb, Octane, and Spatie packages.

Native behavior is disclosed in previews: Composer disables scripts and plugins; Cargo add may update `Cargo.toml`/`Cargo.lock` without building; Go get may update `go.mod`/`go.sum`; npm-family installs may run lifecycle scripts. Migrations, configuration publishing, middleware registration, and application code wiring are not performed by dependency-only recipes.

### Planned integrations

| Proposed invocation | Context-dependent Integration Plan |
|---|---|
| Framework-specific wiring beyond dependency recipes | Add reviewed typed transformations and fixtures for Express/NestJS/Fastify middleware, Rust/Go framework setup, and additional Laravel publishing/migrations. |
| `porto integrate sentry` | Resolve different canonical SDKs for Laravel, Next.js, or Rust from explicit mappings. A shared spelling never implies that packages are interchangeable. |
| `porto integrate prisma` | Propose dependencies, initialization, and templates with placeholders. Do not invent credentials or apply database migrations automatically. |
| `porto integrate playwright` | Resolve a framework-specific setup. Preview config and test scaffolding; disclose additional downloads or executable setup before approval. |

Local recipe files and remote signed bundles are validated as untrusted data; remote bundles require an explicit trusted public key, and execution still requires integration approval. See [Laravel integration reservations](laravel-integrations.md) for package identities and scope. Public exit codes and machine-readable output will be specified before stabilization.
