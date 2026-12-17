---
title: Integration workflow
description: Preview and apply Tailwind CSS in Astro or Filament in Laravel PHP.
---

An installed dependency may still need configuration, framework registration, or companion packages. Porto's first built-in recipe supports Tailwind CSS 4 in compatible Astro 5.2–7.x projects.

From the Porto repository, point the CLI to a standalone Astro starter project:

```sh
cargo run --locked -p porto-cli -- integrate tailwindcss --dry-run --path /path/to/astro-project
```

The preview shows the selected native package manager, dependencies, proposed Vite and stylesheet edits, and planned Verification. It requires a declared Astro version from 5.2 through 7.x, one unambiguous JavaScript package manager, and a supported starter `astro.config.mjs`. Customized or conflicting files can block the preview. It does not change the project or start native tools.

Run the same command without `--dry-run` in an interactive terminal to review the plan and type `yes` to apply it. The native manager installs the packages and Porto writes the approved edits. Porto checks the dependency declarations and source wiring after application.

## Filament for Laravel PHP

Preview the Filament 5 plan from the Porto repository:

```sh
cargo run --locked -p porto-cli -- integrate filament/filament --dry-run --path /path/to/laravel-project
```

In an existing, configured Laravel application, run without `--dry-run` to approve the dependency plan and each optional step: installing the panel, running pending migrations, and creating a panel user. For scripts, `--yes` approves the dependency step only; add `--install-panel`, `--migrate`, or `--create-user` explicitly. Scripted user creation also takes `--user-name`, `--user-email`, and `--password-stdin`.

Recipes are independent JSON files. Official recipes live under `recipes/official/` in the main repository; community recipes live in the separate curated repository [getporto/recipes](https://github.com/getporto/recipes). Contributors can check a local recipe with `porto recipe validate <file>` and test it on a disposable project with `porto integrate <package> --recipe <file>`. An optional title, color, and ASCII art block can customize the plan header. `porto search <query>` searches the bundled static recipe index offline; `--index <file>` accepts a local index. `--remote` without a URL loads the signed official GitHub Release catalog with its embedded public key; `--remote <url>` selects a custom bundle and custom URLs require `--public-key <hex>`. Both verify the Ed25519 signature and recipe digests before use; `--offline` uses the verified local cache. No Porto account or mandatory project manifest is required.

[Back to getting started](/getting-started/)
