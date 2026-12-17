---
title: porto search
description: Busca en el catálogo incluido, local o remoto firmado de recetas.
---

`porto search` busca una receta por ID, nombre de paquete, alias o fragmento de framework. Funciona sin conexión contra el índice incluido por defecto y puede cargar un catálogo remoto firmado desde GitHub Releases o desde una URL de registro personalizada.

## Sintaxis

```sh
porto search <QUERY> [--index <FILE>] [--remote [<URL>]] [--public-key <HEX>] [--offline]
```

| Opción | Significado |
| --- | --- |
| `--index <FILE>` | Lee un índice estático local en lugar del catálogo incluido |
| `--remote` | Usa el catálogo oficial firmado de GitHub Releases y la clave pública oficial incluida |
| `--remote <URL>` | Carga un bundle de registro firmado personalizado; requiere `--public-key` |
| `--public-key <HEX>` | Clave pública Ed25519 de confianza en 64 caracteres hexadecimales |
| `--offline` | Lee solo la caché verificada previamente para la misma URL |

Los bundles remotos y su `.sig` separado tienen tamaño acotado, se verifican con Ed25519 antes de parsear, se validan el esquema y los digests SHA-256 de las recetas, y solo se cachean tras una verificación correcta. Una petición online fallida nunca cae silenciosamente a la caché.

## Ejemplos con el catálogo incluido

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

Un índice local usa el mismo formato con otra etiqueta de origen:

```sh
$ porto search tailwindcss/astro --index recipes/index.json
tailwindcss/astro@0.2.0 — package tailwindcss
  framework: astro
  recipe: official/tailwindcss-astro/recipe.json
  sha256: c9e8686038a34d4c4def15b93f2a1f8a660ef22238dd61ad28502e4fc5998032
  source: local index
```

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

Usar `--offline` antes de haber cacheado la URL falla explícitamente:

```sh
$ porto search dashild --remote https://example.test/porto-recipes-registry.json --public-key <64-hex-key> --offline
Cannot load remote recipe registry: No cached verified registry for https://example.test/porto-recipes-registry.json. Run without --offline once to populate the cache.
```

## Comandos relacionados

- [porto integrate](../integrate/) — planifica y aplica una receta.
- [porto recipe](../recipe/) — valida, indexa, empaqueta y firma recetas.
- [Documentación del registro de recetas](https://github.com/getporto/porto/blob/main/docs/registry.md) — modelo de firma y publicación.
