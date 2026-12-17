---
title: Proyectos de ejemplo
description: Proyectos ficticios usados en la referencia de comandos de Porto.
---

La referencia de comandos usa proyectos ficticios bajo `/work`. Ninguno de estos repositorios existe: mantienen los ejemplos concretos y muestran todos los lenguajes y gestores de paquetes soportados.

| Proyecto | Ruta | Stack | Gestor de paquetes | Evidencia |
| --- | --- | --- | --- | --- |
| `harbor-shop` | `/work/harbor-shop` | Aplicación PHP Laravel 13 | Composer | `composer.json`, `composer.lock` |
| `signal-desk` | `/work/signal-desk` | Sitio Astro 7 | pnpm | `package.json` con `packageManager: pnpm@10.2.0`, `pnpm-lock.yaml` |
| `fleet-console` | `/work/fleet-console` | API Express 5 | npm | `package.json`, `package-lock.json` |
| `beacon-docs` | `/work/beacon-docs` | Sitio de documentación Astro | Yarn 4 (Berry) | `package.json` con `packageManager: yarn@4.9.0`, `yarn.lock` |
| `beacon-blog` | `/work/beacon-blog` | Sitio Astro heredado | Yarn 1 (Classic) | `package.json`, `yarn.lock` |
| `harbor-lab` | `/work/harbor-lab` | Servicio Elysia | Bun | `package.json`, `bun.lock` |
| `tide-indexer` | `/work/tide-indexer` | CLI en Rust | Cargo | `Cargo.toml` |
| `pilot-sync` | `/work/pilot-sync` | Módulo Go de sincronización | Go Modules | `go.mod` |
| `atlas-monorepo` | `/work/atlas-monorepo` | API Laravel y frontend npm | Composer + npm | `composer.json`, `package.json`, `package-lock.json` |

## Cómo leer los ejemplos

- `$` marca un comando de shell. La salida del comando se muestra sin prefijo.
- `porto --path /work/harbor-shop ...` equivale a ejecutar `porto ...` dentro de `/work/harbor-shop`.
- Los ejemplos con `--dry-run` solo imprimen el comando nativo que Porto ejecutaría. Sin `--dry-run`, Porto lanza la herramienta nativa, reenvía su salida y propaga su código de salida.
- Los informes nativos y las versiones varían según la herramienta. Los informes mostrados como salida nativa son ejemplos ilustrativos; las cabeceras y líneas de comando propias de Porto siguen la implementación actual.

## Siguientes pasos

- [Detectar proyectos](../commands/detect/)
- [Trabajar con dependencias](../commands/add/)
- [Previsualizar una integración](../commands/integrate/)
- [Leer la guía de primeros pasos](../getting-started/)
