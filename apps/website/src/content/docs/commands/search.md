---
title: porto search
description: Search the bundled, local, or signed remote recipe catalog.
---

`porto search` looks up a recipe by ID, package name, alias, or framework fragment. It works offline against the bundled index by default and can load a signed remote catalog from GitHub Releases or a custom registry URL.

## Syntax

```sh
porto search <QUERY> [--index <FILE>] [--remote [<URL>]] [--public-key <HEX>] [--offline]
```

| Option | Meaning |
| --- | --- |
| `--index <FILE>` | Read a local static recipe index instead of the bundled catalog |
| `--remote` | Use the official signed GitHub Release catalog and embedded official public key |
| `--remote <URL>` | Load a custom signed registry bundle; requires `--public-key` |
| `--public-key <HEX>` | Trusted 64-character hex Ed25519 public key |
| `--offline` | Read only the previously verified cache for the same URL |

Remote bundles and their detached `.sig` sibling are size-bounded, verified with Ed25519 before parsing, validated for schema and SHA-256 recipe digests, and cached only after successful verification. A failed online request never falls back silently to the cache.

## Bundled catalog examples

```sh
$ porto search tailwindcss/astro
tailwindcss/astro@0.2.0 — package tailwindcss
  framework: astro
  recipe: official/tailwindcss-astro/recipe.json
  sha256: c9e8686038a34d4c4def15b93f2a1f8a660ef22238dd61ad28502e4fc5998032
  source: bundled index
```

```sh
$ porto search filament
filament/laravel-php@0.1.0 — package filament/filament
  aliases: filament
  framework: laravel_php
  recipe: official/filament-laravel-php/recipe.json
  sha256: f36cbaeb1bb94c3c3d1928c6a8cfb68620fecdbcb7c051d2497eb30a9b9cbea5
  source: bundled index
```

```sh
$ porto search nonexistent
No recipes found for "nonexistent" in the bundled index.
```

A local index uses the same format with a different source label:

```sh
$ porto search tailwindcss/astro --index recipes/index.json
tailwindcss/astro@0.2.0 — package tailwindcss
  framework: astro
  recipe: official/tailwindcss-astro/recipe.json
  sha256: c9e8686038a34d4c4def15b93f2a1f8a660ef22238dd61ad28502e4fc5998032
  source: local index
```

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

Using `--offline` before the URL has been cached fails explicitly:

```sh
$ porto search dashild --remote https://example.test/porto-recipes-registry.json --public-key <64-hex-key> --offline
Cannot load remote recipe registry: No cached verified registry for https://example.test/porto-recipes-registry.json. Run without --offline once to populate the cache.
```

## Related commands

- [porto integrate](../integrate/) — plan and apply a recipe.
- [porto recipe](../recipe/) — validate, index, bundle, and sign recipes.
- [Recipe registry docs](https://github.com/getporto/porto/blob/main/docs/registry.md) — signing and publication model.
