---
title: porto search
description: Busca recetas incluidas, locales o remotas firmadas; filtra por ecosistema o framework; consulta Ferry para ports y alternativas de Laravel Go/Rust.
---

`porto search` busca una receta por ID, nombre de paquete, alias o fragmento de framework. Funciona sin conexión contra el índice incluido por defecto y puede cargar un catálogo remoto firmado desde GitHub Releases o desde una URL de registro personalizada.

## Sintaxis

```sh
porto search <QUERY> [OPTIONS]
```

| Opción | Significado |
| --- | --- |
| `--php`, `--js`, `--rust`, `--go` | Filtra recetas por ecosistema (mutuamente excluyentes) |
| `--framework <FRAMEWORK>` | Filtra recetas por framework canónico o alias, como `astro`, `next`, `express`, `axum`, `gin` o `laravel` |
| `--ferry` | Busca directamente en Ferry paquetes Laravel Go/Rust, saltando los catálogos de recetas |
| `--index <FILE>` | Lee un índice estático local en lugar del catálogo incluido |
| `--remote` | Usa el catálogo oficial firmado de GitHub Releases y la clave pública oficial incluida |
| `--remote <URL>` | Carga un bundle de registro firmado personalizado; requiere `--public-key` |
| `--public-key <HEX>` | Clave pública Ed25519 de confianza en 64 caracteres hexadecimales |
| `--offline` | Lee solo la caché remota verificada previamente para la misma URL |

Los filtros de ecosistema y framework en conflicto fallan antes de cargar recetas. Los bundles remotos y su `.sig` separado tienen tamaño acotado, se verifican con Ed25519 antes de parsear, se validan el esquema y los digests SHA-256 de las recetas, y solo se cachean tras una verificación correcta. Una petición online fallida nunca cae silenciosamente a la caché.

## Ejemplos de filtros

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

## Fallback a Ferry y `--ferry`

Si ninguna receta coincide y no hay filtro `--framework`, Porto consulta el directorio opcional de terceros [Ferry](https://ferrypkg.xyz) para ports y alternativas de Laravel Go/Rust. `--ferry` salta las recetas de Porto y consulta Ferry directamente:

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

Las consultas tipo Composer, como `porto search spatie/laravel-permission --go --ferry`, revisan primero los ports de Ferry (`official_port` antes de `community_port`) y muestran alternativas cuando no hay port. `--ferry` explícito con `--php` o `--js` falla porque Ferry solo cubre Laravel Go y Laravel Rust; usa `--go`, `--rust` o ninguno para ambos idiomas. La salida de Ferry es metadatos de terceros no confiables, saneados para terminal, nunca una receta de Porto y nunca se instala automáticamente. `PORTO_FERRY_URL` puede sobrescribir la URL base para un espejo o pruebas.

## Catálogo remoto firmado

El catálogo oficial del release se obtiene con `--remote` sin URL:

```sh
$ porto search tailwindcss/astro --remote
tailwindcss/astro@0.2.0 — package tailwindcss
  framework: astro
  recipe: official/tailwindcss-astro/recipe.json
  sha256: c9e8686038a34d4c4def15b93f2a1f8a660ef22238dd61ad28502e4fc5998032
  source: verified remote (https://github.com/getporto/porto/releases/latest/download/porto-recipes-registry.json)
```

Tras una verificación correcta, `--offline` reutiliza la caché local y sigue verificando la firma:

```sh
$ porto search filament --remote --offline
filament/laravel-php@0.1.0 — package filament/filament
  aliases: filament
  framework: laravel_php
  recipe: official/filament-laravel-php/recipe.json
  sha256: f36cbaeb1bb94c3c3d1928c6a8cfb68620fecdbcb7c051d2497eb30a9b9cbea5
  source: verified cache (https://github.com/getporto/porto/releases/latest/download/porto-recipes-registry.json)
```

Las URLs remotas personalizadas deben indicar una clave de confianza:

```sh
$ porto search dashild --remote https://example.test/porto-recipes-registry.json
Cannot load remote recipe registry: A custom --remote URL requires an explicit --public-key.
```

## Comandos relacionados

- [porto integrate](../integrate/) — planifica y aplica una receta.
- [porto recipe](../recipe/) — valida, indexa, empaqueta y firma recetas.
- [Documentación del registro de recetas](https://github.com/getporto/porto/blob/main/docs/registry.md) — modelo de firma y publicación.
