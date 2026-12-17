---
title: Example projects
description: Fictional projects used across the Porto command reference.
---

The command reference uses fictional projects under `/work`. None of these repositories exist: they keep the examples concrete while showing every supported language and package manager.

| Project | Path | Stack | Package manager | Evidence |
| --- | --- | --- | --- | --- |
| `harbor-shop` | `/work/harbor-shop` | Laravel 13 PHP application | Composer | `composer.json`, `composer.lock` |
| `signal-desk` | `/work/signal-desk` | Astro 7 site | pnpm | `package.json` with `packageManager: pnpm@10.2.0`, `pnpm-lock.yaml` |
| `fleet-console` | `/work/fleet-console` | Express 5 API | npm | `package.json`, `package-lock.json` |
| `beacon-docs` | `/work/beacon-docs` | Astro documentation site | Yarn 4 (Berry) | `package.json` with `packageManager: yarn@4.9.0`, `yarn.lock` |
| `beacon-blog` | `/work/beacon-blog` | Legacy Astro site | Yarn 1 (Classic) | `package.json`, `yarn.lock` |
| `harbor-lab` | `/work/harbor-lab` | Elysia service | Bun | `package.json`, `bun.lock` |
| `tide-indexer` | `/work/tide-indexer` | Rust CLI | Cargo | `Cargo.toml` |
| `pilot-sync` | `/work/pilot-sync` | Go sync module | Go Modules | `go.mod` |
| `atlas-monorepo` | `/work/atlas-monorepo` | Laravel API plus npm frontend | Composer + npm | `composer.json`, `package.json`, `package-lock.json` |

## How to read the examples

- `$` marks a shell command. Command output is shown without a prefix.
- `porto --path /work/harbor-shop ...` is equivalent to running `porto ...` from inside `/work/harbor-shop`.
- Examples with `--dry-run` only print the native command Porto would run. Without `--dry-run`, Porto launches the native tool, streams its output, and forwards its exit status.
- Native reports and version numbers vary by tool version. Reports shown as native output are illustrative examples, while Porto's own headers and command lines follow the current implementation.

## Next steps

- [Detect projects](../commands/detect/)
- [Work with dependencies](../commands/add/)
- [Preview an integration](../commands/integrate/)
- [Read the getting started guide](../getting-started/)
