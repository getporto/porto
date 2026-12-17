---
title: Integration workflow
description: Preview and apply Tailwind CSS in Astro or Filament in Laravel PHP with typed Integration Recipes.
---

Installing a dependency is only part of the job. Porto's Integration Recipes describe the framework configuration, registration, and verification that follow, using typed JSON steps instead of arbitrary scripts.

## How a plan works

Preview an integration before changing anything:

```sh
porto integrate tailwindcss --dry-run --path /path/to/astro-project
```

The read-only plan shows the selected package manager, dependencies, proposed file edits, and planned verification. It does not write files or start native tools. Run the command without `--dry-run` in an interactive terminal to review the plan and type `yes` to apply it.

Sensitive steps require explicit approval. For scripts, `--yes` approves the dependency step only; optional actions such as installing a panel, running migrations, or creating a user need their own flags.

## Tailwind CSS on Astro

Porto supports Tailwind CSS 4 in compatible Astro 5.2–7.x projects:

```sh
porto integrate tailwindcss --dry-run --path /path/to/astro-project
```

The recipe requires a declared Astro version from 5.2 through 7.x, one unambiguous JavaScript package manager, and a supported starter `astro.config.mjs`. Customized or conflicting files can block the preview. When applied, the native manager installs Tailwind CSS and `@tailwindcss/vite`; Porto edits the Astro config and stylesheet import, creates the global stylesheet, and checks the result.

## Filament 5 on Laravel PHP

Preview the Filament integration in an existing, configured Laravel application:

```sh
porto integrate filament/filament --dry-run --path /path/to/laravel-project
```

Applying the integration installs `filament/filament` through Composer, registers the panel, and verifies the application. Optional steps require separate flags:

- `--install-panel` installs the Filament panel.
- `--migrate` runs pending migrations against the configured database.
- `--create-user` creates a panel user with `--user-name`, `--user-email`, and a password read from `--password-stdin`.

Use these commands only against disposable projects or projects you are prepared to modify.

## Recipes and signed catalogs

Recipes are independent JSON files. Official recipes live in the [main repository](https://github.com/getporto/porto/tree/main/recipes/official), and community recipes live in the separate curated [getporto/recipes](https://github.com/getporto/recipes) repository.

Search the bundled catalog offline with `porto search <query>`, or load the signed official catalog from GitHub Releases:

```sh
porto search tailwind --remote
porto integrate tailwindcss --remote --dry-run
porto search tailwind --remote --offline
```

Porto verifies the Ed25519 signature and every embedded recipe digest before using or caching remote content. `--remote` without a URL uses the official catalog and embedded public key; custom URLs require `--public-key <hex>`. Use `--index <file>` for a local static index and `--offline` to reuse only the previously verified cache.

Contributors can test a local recipe on a disposable fixture:

```sh
porto recipe validate path/to/recipe.json --fixture /path/to/disposable-project
porto integrate tailwindcss --recipe path/to/recipe.json --dry-run --path /path/to/astro-project
```

[Back to getting started](../getting-started/)
