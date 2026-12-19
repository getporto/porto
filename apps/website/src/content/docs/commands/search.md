---
title: porto search
description: Search bundled, local, or signed remote recipes; filter by ecosystem or framework; consult Ferry for Laravel Go/Rust ports and alternatives.
---

`porto search` looks up a recipe by ID, package name, alias, or framework fragment. It works offline against the bundled index by default and can load a signed remote catalog from GitHub Releases or a custom registry URL.

## Syntax

```sh
porto search <QUERY> [OPTIONS]
```

| Option | Meaning |
| --- | --- |
| `--php`, `--js`, `--rust`, `--go` | Filter recipes by ecosystem (mutually exclusive) |
| `--framework <FRAMEWORK>` | Filter recipes by canonical framework or alias, such as `astro`, `next`, `express`, `axum`, `gin`, or `laravel` |
| `--ferry` | Search Ferry directly for Laravel Go/Rust packages, skipping recipe catalogs |
| `--index <FILE>` | Read a local static recipe index instead of the bundled catalog |
| `--remote` | Use the official signed GitHub Release catalog and embedded official public key |
| `--remote <URL>` | Load a custom signed registry bundle; requires `--public-key` |
| `--public-key <HEX>` | Trusted 64-character hex Ed25519 public key |
| `--offline` | Read only the previously verified remote cache for the same URL |

Conflicting ecosystem and framework filters fail before loading recipes. Remote bundles and their detached `.sig` sibling are size-bounded, verified with Ed25519 before parsing, validated for schema and SHA-256 recipe digests, and cached only after successful verification. A failed online request never falls back silently to the cache.

## Filter examples

```sh
$ porto search filament --php
filament/laravel-php@0.1.0 — package filament/filament
  aliases: filament
  framework: laravel_php
  recipe: official/filament-laravel-php/recipe.json
  sha256: f36cbaeb1bb94c3c3d1928c6a8cfb68620fecdbcb7c051d2497eb30a9b9cbea5
  source: bundled index

$ porto search serde --rust --framework axum
serde/axum@0.1.0 — package serde
  framework: axum
  recipe: official/serde-axum/recipe.json
  ...
  source: bundled index

$ porto search uuid --go --framework gin
uuid/gin@0.1.0 — package github.com/google/uuid
  framework: gin
  recipe: official/uuid-gin/recipe.json
  ...
  source: bundled index
```

## Ferry fallback and `--ferry`

If no recipe matches and no `--framework` filter is set, Porto consults the optional third-party [Ferry](https://ferrypkg.xyz) directory for Laravel Go/Rust ports and alternatives. `--ferry` skips Porto recipes and queries Ferry directly:

```sh
$ porto search filament --go
No recipes found for "filament" in the bundled index with filters: go.
Searching Ferry for Laravel Go packages (third-party directory; not Porto recipes)...
Ferry results for "filament" (Laravel Go):
  Source: Ferry third-party directory (https://ferrypkg.xyz) — not Porto recipes and never installed automatically.
  qalainau/asaka — Similar/alternative (not a port) [go]
    description: Server-driven admin panel framework for Laravel Go + PostgreSQL + Inertia React. Built in Asaka, Japan.
    package: github.com/qalainau/asaka
    install: go get github.com/qalainau/asaka
    latest: v0.63.0 (released 2026-12-17T14:23:12Z)
    maintenance: Active (last activity 2026-12-17T14:28:38Z)
    stars 28 · license MIT
    repository: https://github.com/qalainau/asaka
    ferry: https://ferrypkg.xyz/packages/go/qalainau/asaka
  ...
```

```sh
$ porto search filament --go --ferry
Ferry lookup for "filament" (Laravel Go) — Porto recipes skipped.
...
```

Composer-style queries such as `porto search spatie/laravel-permission --go --ferry` check Ferry ports first (`official_port` before `community_port`), then show alternatives when no port exists. Explicit `--ferry` with `--php` or `--js` fails because Ferry covers only Laravel Go and Laravel Rust; use `--go`, `--rust`, or omit both for both languages. Ferry output is untrusted third-party metadata, sanitized for terminal display, never a Porto recipe, and never installed automatically. `PORTO_FERRY_URL` can override the default base URL for a mirror or tests.

## Signed remote catalog

The official release catalog is fetched with `--remote` and no URL:

```sh
$ porto search tailwindcss/astro --remote
tailwindcss/astro@0.2.0 — package tailwindcss
  framework: astro
  recipe: official/tailwindcss-astro/recipe.json
  sha256: c9e8686038a34d4c4def15b93f2a1f8a660ef22238dd61ad28502e4fc5998032
  source: verified remote (https://github.com/getporto/porto/releases/latest/download/porto-recipes-registry.json)
```

After a successful verification, `--offline` reuses the local cache and still verifies the signature:

```sh
$ porto search filament --remote --offline
filament/laravel-php@0.1.0 — package filament/filament
  aliases: filament
  framework: laravel_php
  recipe: official/filament-laravel-php/recipe.json
  sha256: f36cbaeb1bb94c3c3d1928c6a8cfb68620fecdbcb7c051d2497eb30a9b9cbea5
  source: verified cache (https://github.com/getporto/porto/releases/latest/download/porto-recipes-registry.json)
```

Custom remote URLs must supply a trusted key:

```sh
$ porto search dashild --remote https://example.test/porto-recipes-registry.json
Cannot load remote recipe registry: A custom --remote URL requires an explicit --public-key.
```

## Related commands

- [porto integrate](../integrate/) — plan and apply a recipe.
- [porto recipe](../recipe/) — validate, index, bundle, and sign recipes.
- [Recipe registry docs](https://github.com/getporto/porto/blob/main/docs/registry.md) — signing and publication model.
