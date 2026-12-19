# Integration Recipes

Bundled JSON recipes plan and apply framework-aware package integrations after approval. Official recipes live in this repository under `recipes/official/` and come in two explicit forms:

- **Framework wiring recipes** verify compatibility and preconditions, then apply bounded typed transformations or call a framework's own setup tooling. Examples are Tailwind CSS 4 for Astro, Astro integrations/adapters, Tailwind CSS 4 for Next.js App Router, Dashild for Next.js App Router, and Filament 5 for Laravel PHP.
- **Dependency-only recipes** select a compatible framework version and delegate adding one package to the project's native package manager. They do not edit application source or configuration and clearly disclose that framework wiring remains in the application. Express, NestJS, Fastify, additional Astro packages, Laravel ecosystem packages, Rust web frameworks, and Go web frameworks use this model today.

The bundled catalog contains 320 official recipes: 100 JavaScript/TypeScript recipes across Astro, Next.js App Router, Express, NestJS, and Fastify; 100 Rust recipes across Axum, Actix Web, Rocket, Warp, and Poem; 100 Go recipes across Gin, Echo, Fiber, Chi, and Gorilla Mux; and 20 Laravel PHP recipes. Community recipes live in the separate curated repository [getporto/recipes](https://github.com/getporto/recipes) with its own CI and signed publication. The CLI also loads a local recipe selected with `integrate --recipe <file>`. Signed remote bundles and manually approved release publication are implemented; arbitrary plugin code is not.

An Integration Recipe declares a canonical package integration for a framework, compatible versions, typed dependencies, and an ordered subset of supported engine steps. JSON is the authoring format, with optional Markdown documentation alongside it. Recipes cannot provide executable code, shell scripts, arbitrary flags, or file paths outside the engine's transformations.

## Schema version 1

The bundled examples are [recipes/official/tailwindcss-astro/recipe.json](../recipes/official/tailwindcss-astro/recipe.json), [recipes/official/dashild-nextjs-app-router/recipe.json](../recipes/official/dashild-nextjs-app-router/recipe.json), and [recipes/official/serde-axum/recipe.json](../recipes/official/serde-axum/recipe.json) (see the full catalog in `recipes/index.json`). The fields are:

| Field | Contract |
|---|---|
| `schema` | Must be `1`. Unknown fields and duplicate dependencies are rejected. Recipes are limited to 32 KiB. |
| `id` | Lowercase slug with two or three `/`-separated segments, such as `tailwindcss/astro` or `serde/axum`. The directory names are not used to resolve identity. |
| `version` | Stable three-component recipe revision, such as `0.2.0`. Use a new revision for a changed published recipe. |
| `package` | Canonical registry package ID for the recipe's primary package: npm name, Composer `vendor/package`, Cargo crate, or Go module path. |
| `aliases` | Optional array of up to eight distinct lowercase slugs. |
| `framework` | Engine adapter and compatibility context. Supported values: `astro`, `nextjs_app_router`, `express`, `nestjs`, `fastify`, `laravel_php`, `axum`, `actix_web`, `rocket`, `warp`, `poem`, `gin`, `echo`, `fiber`, `chi`, `gorilla_mux`. |
| `compatibility` | Exact three-component `min` and exclusive `before` framework versions. Porto checks the declared framework requirement in the native manifest, not the installed version. |
| `dependencies` | Registry-name-to-constraint map, at most 32 entries. Constraints are stable exact versions, caret constraints, or exact prerelease versions such as `0.1.0-alpha.15`. The primary `package` may live here or in `dev_dependencies`. |
| `dev_dependencies` | Optional map for development dependencies, with the same canonical-name and constraint rules. Names may not duplicate `dependencies`. |
| `steps` | Ordered list of supported steps. Starts with `install_dependencies`; duplicates and out-of-order steps fail validation. |
| `presentation` | Optional title, color, and ASCII art for the CLI plan header. |

## Steps and execution boundaries

| Step | Supported framework | Behavior |
|---|---|---|
| `install_dependencies` | All | Delegate missing regular and development dependencies to the project's native manager. Existing declarations must be compatible. Dependencies not declared by a recipe are not removed. Exact versions request native exact-saving where supported; for Composer the lockfile records exact resolution. |
| `astro_tailwind_vite` | Astro | Configure the supported `astro.config.mjs` and verify the Vite plugin wiring. |
| `astro_tailwind_stylesheet` | Astro | Create or verify `src/styles/global.css`. |
| `astro_tailwind_entry` | Astro | Connect the stylesheet import in the supported Astro layout or page entry. |
| `astro_react`, `astro_vue`, `astro_svelte`, `astro_solid_js`, `astro_preact`, `astro_alpinejs`, `astro_mdx`, `astro_markdoc`, `astro_lit`, `astro_partytown`, `astro_cloudflare`, `astro_netlify`, `astro_vercel`, `astro_node`, `astro_sitemap` | Astro | Add the selected official Astro integration or adapter to the supported `astro.config.mjs` form and verify the import and call. Sitemap requires an existing `site` value. |
| `next_tailwind_postcss` | Next.js App Router | Create or verify `postcss.config.mjs` with Tailwind CSS 4. |
| `next_tailwind_stylesheet` | Next.js App Router | Add the Tailwind CSS 4 import to the existing App Router global stylesheet without discarding existing CSS. |
| `dashild_prisma_generator` | Next.js App Router | Append the documented `generator dashild` block to `prisma/schema.prisma`, or verify an identical block. Conflicting generators fail closed. |
| `dashild_prisma_generate` | Next.js App Router | Run the project's installed Prisma CLI to generate the client and `dashild-metadata.json`. |
| `dashild_init_none`, `dashild_init_better_auth` | Next.js App Router | Run the project's installed Dashild CLI with `--path /admin --yes`; the Better Auth variant passes `--auth better-auth`. Existing panel, auth, route, and Prisma collisions fail planning. |
| `dashild_doctor` | Next.js App Router | Verify generated metadata and run `dashild doctor --json` when resource files exist. |
| `dashild_migrate` | Next.js App Router | Offer `prisma migrate deploy` as a separate optional operation that requires explicit approval; it never runs implicitly. |
| `filament_install_panel` | Laravel PHP | Discover the package, run the Filament panel installer with no interaction, and verify the admin login route, unless a supported panel is already registered. |
| `laravel_migrate` | Laravel PHP | Run all pending migrations against the configured database when explicitly approved. |
| `filament_create_user` | Laravel PHP | Create an admin-panel user after verifying the login route. Scripted creation uses stdin for the password. |

Framework wiring steps may only be used with their required dependencies, valid compatibility bounds, and supported configuration forms. Express, NestJS, Fastify, Rust, Go, and dependency-only Astro/Laravel recipes accept `install_dependencies` only. Step validation does not add new capabilities to the engine. Adding an operation or transformation requires reviewed Rust code and tests. Configuration edits remain bounded to supported forms; unsupported configuration or collisions fail planning rather than applying fragile text replacement or overwriting user files.

Native install commands are manager-specific: npm-family managers add/install packages, Composer uses `require` with scripts and plugins disabled, Cargo uses `cargo add` (which may update `Cargo.toml` and `Cargo.lock` without building), and Go uses `go get` (which may update `go.mod` and `go.sum`). Dry-run never invokes these tools.

## Presentation

The optional `presentation` object lets contributors add a small visual header to the plan without affecting execution:

```json
{
  "title": "Tailwind on Astro",
  "color": "cyan",
  "art": [
    "   ~   ",
    "  ~~~  ",
    " ~~~~~ "
  ]
}
```

JSON **does not support comments**, so these diagnostic examples are shown separately. A real file contains only fields. `title` is at most 64 bytes; `art` contains up to 8 lines of at most 72 bytes each. All text must be printable ASCII (`0x20`–`0x7e`) and is emitted literally: control characters, escape sequences, terminal hyperlinks, ANSI codes, and Unicode are rejected. `color` accepts `red`, `green`, `yellow`, `blue`, `magenta`, or `cyan`. Color applies only to the header when stdout is a terminal, `NO_COLOR` is absent, and `TERM` is not `dumb`. It never changes permissions, commands, or Verification.

## Validation and local use

Validation is offline and does not read recipe URLs or invoke native managers. `porto search` supports ecosystem/framework filters and an optional Ferry discovery fallback; Ferry results are third-party metadata, never Porto recipes, and are never auto-installed. CI additionally runs `tests/apply-recipe-fixtures.sh` by language family with mock native managers to verify every recipe applies and re-plans cleanly.

```sh
porto recipe validate recipes/official/tailwindcss-astro/recipe.json
porto recipe validate recipes/official/serde-axum/recipe.json --fixture /tmp/disposable-axum-project
```

Without `--fixture`, validation checks JSON structure, duplicate keys, schema constraints, canonical names, compatibility bounds, allowed steps, and presentation constraints. With `--fixture`, it also runs the read-only planner against a disposable project, validating the plan, file preconditions, ordering, and Verification list without modifying files or starting commands. Official fixtures live under `tests/fixtures/recipes/` and `tests/validate-recipe-fixtures.sh` (run by the `Recipes` workflow) validates all official recipe fixtures and checks key planned commands and edits.

Use the same local file in integration planning or approved application:

```sh
porto --path /tmp/disposable-project integrate tailwindcss --recipe /path/to/recipe.json --dry-run
```

Apply mode still requires the normal interactive approval or the supported explicit Laravel/Dashild flags. Local recipes and recipes loaded from signed remote bundles remain untrusted data and receive the same schema and operation checks as bundled recipes. Remote bundles require an explicit URL and trusted Ed25519 public key and are verified before use or caching; approved release publication signs the static bundle manually. See [contributing recipes](contributing-recipes.md), the [Recipe Registry](registry.md), and the [security model](security-model.md).
