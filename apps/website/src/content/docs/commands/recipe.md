---
title: porto recipe
description: Validate, index, bundle, sign, and generate keys for local Integration Recipes.
---

`porto recipe` groups the tooling for working with Integration Recipe files. Recipes are independent JSON documents with a schema version, compatibility bounds, typed steps, and optional presentation metadata.

## Syntax

```sh
porto recipe validate <FILE> [--fixture <DIR>]
porto recipe index [--recipes-dir <DIR>] [--output <FILE>]
porto recipe bundle [--recipes-dir <DIR>] [--output <FILE>]
porto recipe sign --input <FILE> --output <FILE> --key-file <FILE>
porto recipe keygen --output <FILE>
```

## validate

Without `--fixture`, validation checks JSON shape, duplicate keys, schema constraints, canonical names, compatibility bounds, allowed typed steps, and presentation constraints:

```sh
$ porto recipe validate recipes/official/tailwindcss-astro/recipe.json
Valid recipe: tailwindcss/astro@0.2.0 (schema 1)
Schema and capabilities checked. Pass --fixture to validate the plan against a project.
```

With `--fixture`, Porto also runs the read-only planner against a disposable project. Use only temporary fixtures, never a real project:

```sh
$ porto recipe validate recipes/official/tailwindcss-astro/recipe.json --fixture /work/signal-desk
Valid recipe: tailwindcss/astro@0.2.0 (schema 1)
Integration plan
Project: /work/signal-desk
Recipe: tailwindcss/astro@0.2.0 (local file: "recipes/official/tailwindcss-astro/recipe.json")
Framework: Astro (package.json: ^7.5.2)
Package manager: pnpm
...
Fixture planning passed. No files were modified and no commands were executed.
```

Invalid recipes fail with `Recipe validation failed: ...` and a nonzero exit code.

## index

`recipe index` generates the static catalog with recipe paths and SHA-256 digests. Without `--output` it prints the JSON to stdout; with `--output` it writes a file:

```sh
$ porto recipe index --recipes-dir recipes --output recipes/index.json
Wrote recipe index: recipes/index.json
```

The generated JSON has this shape:

```json
{
  "schema": 1,
  "recipes": [
    {
      "id": "tailwindcss/astro",
      "version": "0.2.0",
      "package": "tailwindcss",
      "aliases": [],
      "framework": "astro",
      "path": "official/tailwindcss-astro/recipe.json",
      "sha256": "c9e8686038a34d4c4def15b93f2a1f8a660ef22238dd61ad28502e4fc5998032"
    }
  ]
}
```

## bundle

`recipe bundle` builds the signed-catalog payload containing the validated recipe contents:

```sh
$ porto recipe bundle --recipes-dir recipes --output dist/porto-recipes-registry.json
Wrote recipe bundle: dist/porto-recipes-registry.json
```

Each entry contains the index metadata plus a `content` string with the validated recipe JSON. Schema or recipe errors fail with `recipe bundle generation failed: ...`.

## keygen

`recipe keygen` creates a new Ed25519 key pair and writes the private key file with owner-only permissions on Unix. The output file must not already exist:

```text
$ porto recipe keygen --output /secure/keys/recipes.seed
Private key written to /secure/keys/recipes.seed (keep it secret)
Public key (hex): <64-character hex public key>
```

Keep the private key secret and never commit it or pass it to `sign` through shell arguments; share only the public key.

## sign

`recipe sign` signs the exact bundle bytes and writes a detached hex signature:

```sh
$ porto recipe sign \
  --input dist/porto-recipes-registry.json \
  --output dist/porto-recipes-registry.json.sig \
  --key-file /secure/keys/recipes.seed
Signed dist/porto-recipes-registry.json -> dist/porto-recipes-registry.json.sig
```

The key file must contain a 32-byte seed as hex, and bundles larger than 4 MiB are rejected.

## Related commands

- [porto integrate](../integrate/) — apply a recipe to a compatible project.
- [porto search](../search/) — search bundled, local, or signed remote catalogs.
- [Recipe registry docs](https://github.com/getporto/porto/blob/main/docs/registry.md) — full publication and trust model.
  