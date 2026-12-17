---
title: Integration workflow
description: Preview and apply framework-aware integrations and dependency recipes across JavaScript, PHP, Rust, and Go.
---

Installing a dependency is only part of the job. Porto's 320 bundled Integration Recipes use typed JSON steps instead of arbitrary scripts. Some recipes wire frameworks using bounded transformations or upstream tooling; others are dependency-only recipes that check framework compatibility and delegate package installation to the native manager.

## How a plan works

Preview an integration before changing anything:

```sh
porto integrate tailwindcss --dry-run --path /path/to/astro-project
```

The read-only plan shows the selected package manager, framework evidence, notes, dependencies, proposed file edits or framework commands, and planned verification. It does not write files or start native tools. Run the command without `--dry-run` in an interactive terminal to review the plan and type `yes` to apply it.

Sensitive steps require explicit approval. For Laravel Filament and Next.js Dashild recipes, `--yes` approves required operations for scripts but does not authorize optional steps. Use `--migrate` only when you intend to run pending database migrations.

## Framework wiring recipes

- **Tailwind CSS 4 on Astro (`tailwindcss/astro`)** — checks Astro 5.2–7.x and a supported starter config, installs Tailwind CSS 4 through the native manager, edits the Astro config and stylesheet import, and verifies the result.
- **Astro official integrations and adapters** — adds React, Vue, Svelte, Solid, Preact, Alpine, MDX, Markdoc, Lit, Partytown, Sitemap, Cloudflare, Netlify, Vercel, or Node to a supported `astro.config.mjs`, preserving existing integrations and failing closed on conflicting adapters or unsupported config.
- **Tailwind CSS 4 on Next.js App Router (`tailwindcss/nextjs-app-router`)** — creates or verifies `postcss.config.mjs` and prepends the Tailwind import to the existing App Router global stylesheet without discarding existing CSS.
- **Dashild on Next.js App Router (`dashild`, `dashild-auth`)** — requires Next.js 15–16 App Router, pnpm, Prisma 7 with a `prisma-client` generator, and a Prisma client module. The plan appends the documented Prisma generator, runs `prisma generate`, runs Dashild's own `init` CLI, verifies metadata and diagnostics, and lists every touched path. Existing panel, auth, route, or Prisma collisions fail closed. `--migrate` independently authorizes `prisma migrate deploy`; user bootstrap is never run.
- **Filament 5 on Laravel PHP (`filament/filament`)** — installs Filament through Composer and independently gates `--install-panel`, `--migrate`, and `--create-user` (with `--user-name`, `--user-email`, and `--password-stdin`).

## Dependency-only catalog

Express, NestJS, Fastify, additional Astro and Laravel packages, and all Rust and Go framework recipes only use `install_dependencies`. They verify the declared framework version, delegate missing packages to Composer, Cargo, Go, or the detected JavaScript manager, and leave application code and configuration untouched. Previews say explicitly that framework wiring remains in your application.

| Family | Frameworks | Recipes |
| --- | --- | --- |
| JavaScript/TypeScript | Astro, Next.js App Router, Express, NestJS, Fastify | 20 per framework (100 total) |
| Rust | Axum, Actix Web, Rocket, Warp, Poem | 20 per framework (100 total) |
| Go | Gin, Echo, Fiber, Chi, Gorilla Mux | 20 per framework (100 total) |
| PHP | Laravel | 20 total |

Examples:

```sh
porto integrate cors --dry-run --path /path/to/express-project
porto integrate serde --dry-run --path /path/to/axum-project
porto integrate github.com/google/uuid --dry-run --path /path/to/gin-project
porto integrate laravel/horizon --dry-run --path /path/to/laravel-project
```

Use these commands only against disposable projects or projects you are prepared to modify.

## Recipes and signed catalogs

Recipes are independent JSON files. Official recipes live in the [main repository](https://github.com/getporto/porto/tree/main/recipes/official), and community recipes live in the separate curated [getporto/recipes](https://github.com/getporto/recipes) repository.

Search the bundled catalog offline with `porto search <query>`, or load the signed official catalog from GitHub Releases:

```sh
porto search dashild
porto search axum
porto integrate dashild --remote --dry-run
porto search dashild --remote --offline
```

Porto verifies the Ed25519 signature and every embedded recipe digest before using or caching remote content. `--remote` without a URL uses the official catalog and embedded public key; custom URLs require `--public-key <hex>`. Use `--index <file>` for a local static index and `--offline` to reuse only the previously verified cache.

Contributors can test a local recipe on a disposable fixture:

```sh
porto recipe validate path/to/recipe.json --fixture /path/to/disposable-project
porto integrate cors --recipe path/to/recipe.json --dry-run --path /path/to/express-project
```

[Back to getting started](../getting-started/)
