---
title: porto recipe
description: Valida, indexa, empaqueta, firma y genera claves para Integration Recipes locales.
---

`porto recipe` agrupa las herramientas para trabajar con archivos Integration Recipe. Las recetas son documentos JSON independientes con versión de esquema, límites de compatibilidad, pasos tipados y metadatos de presentación opcionales.

## Sintaxis

```sh
porto recipe validate <FILE> [--fixture <DIR>]
porto recipe index [--recipes-dir <DIR>] [--output <FILE>]
porto recipe bundle [--recipes-dir <DIR>] [--output <FILE>]
porto recipe sign --input <FILE> --output <FILE> --key-file <FILE>
porto recipe keygen --output <FILE>
```

## validate

Sin `--fixture`, la validación comprueba la forma del JSON, claves duplicadas, restricciones del esquema, nombres canónicos, límites de compatibilidad, pasos tipados permitidos y restricciones de presentación:

```sh
$ porto recipe validate recipes/official/tailwindcss-astro/recipe.json
Valid recipe: tailwindcss/astro@0.2.0 (schema 1)
Schema and capabilities checked. Pass --fixture to validate the plan against a project.
```

Con `--fixture`, Porto también ejecuta el planificador de solo lectura contra un proyecto desechable. Usa solo fixtures temporales, nunca un proyecto real:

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

Las recetas inválidas fallan con `Recipe validation failed: ...` y código de salida distinto de cero.

## index

`recipe index` genera el catálogo estático con rutas de receta y digests SHA-256. Sin `--output` imprime el JSON a stdout; con `--output` escribe un archivo:

```sh
$ porto recipe index --recipes-dir recipes --output recipes/index.json
Wrote recipe index: recipes/index.json
```

El JSON generado tiene esta forma:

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

`recipe bundle` construye el payload del catálogo firmado con el contenido validado de las recetas:

```sh
$ porto recipe bundle --recipes-dir recipes --output dist/porto-recipes-registry.json
Wrote recipe bundle: dist/porto-recipes-registry.json
```

Cada entrada contiene los metadatos del índice más una cadena `content` con el JSON validado de la receta. Los errores de esquema o de receta fallan con `recipe bundle generation failed: ...`.

## keygen

`recipe keygen` crea un par de claves Ed25519 y escribe el archivo de clave privada con permisos solo para el propietario en Unix. El archivo de salida no debe existir ya:

```text
$ porto recipe keygen --output /secure/keys/recipes.seed
Private key written to /secure/keys/recipes.seed (keep it secret)
Public key (hex): <64-character hex public key>
```

Mantén la clave privada en secreto y nunca la subas al repositorio ni la pases a `sign` mediante argumentos de shell; comparte solo la clave pública.

## sign

`recipe sign` firma los bytes exactos del bundle y escribe una firma hexadecimal separada:

```sh
$ porto recipe sign \
  --input dist/porto-recipes-registry.json \
  --output dist/porto-recipes-registry.json.sig \
  --key-file /secure/keys/recipes.seed
Signed dist/porto-recipes-registry.json -> dist/porto-recipes-registry.json.sig
```

El archivo de clave debe contener una semilla de 32 bytes en hexadecimal, y los bundles de más de 4 MiB se rechazan.

## Comandos relacionados

- [porto integrate](../integrate/) — aplica una receta a un proyecto compatible.
- [porto search](../search/) — busca en catálogos incluidos, locales o remotos firmados.
- [Documentación del registro de recetas](https://github.com/getporto/porto/blob/main/docs/registry.md) — modelo completo de publicación y confianza.
