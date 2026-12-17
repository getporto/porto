---
title: Flujo de integración
description: Previsualiza y aplica integraciones conscientes del framework y recetas de dependencias en JavaScript, PHP, Rust y Go.
---

Instalar una dependencia es solo parte del trabajo. Las 320 Integration Recipes incluidas en Porto usan pasos JSON tipados en lugar de scripts arbitrarios. Algunas recetas cablean frameworks con transformaciones acotadas o herramientas oficiales; otras son recetas solo de dependencias que comprueban la compatibilidad del framework y delegan la instalación en el gestor nativo.

## Cómo funciona un plan

Previsualiza una integración antes de cambiar nada:

```sh
porto integrate tailwindcss --dry-run --path /path/to/astro-project
```

El plan de solo lectura muestra el gestor de paquetes seleccionado, la evidencia del framework, notas, dependencias, ediciones de archivos o comandos del framework propuestos y la verificación prevista. No escribe archivos ni inicia herramientas nativas. Ejecuta el comando sin `--dry-run` en una terminal interactiva para revisar el plan y escribir `yes` y aplicarlo.

Los pasos sensibles piden aprobación explícita. En las recetas de Laravel Filament y Next.js Dashild, `--yes` aprueba las operaciones requeridas para scripts, pero no autoriza pasos opcionales. Usa `--migrate` solo cuando quieras ejecutar migraciones pendientes.

## Recetas con cableado de framework

- **Tailwind CSS 4 en Astro (`tailwindcss/astro`)** — comprueba Astro 5.2–7.x y una configuración inicial soportada, instala Tailwind CSS 4 con el gestor nativo, edita la configuración de Astro y la importación de estilos, y verifica el resultado.
- **Integraciones y adaptadores oficiales de Astro** — añade React, Vue, Svelte, Solid, Preact, Alpine, MDX, Markdoc, Lit, Partytown, Sitemap, Cloudflare, Netlify, Vercel o Node a un `astro.config.mjs` soportado, preservando integraciones existentes y fallando cerrado ante adaptadores en conflicto o configuración no soportada.
- **Tailwind CSS 4 en Next.js App Router (`tailwindcss/nextjs-app-router`)** — crea o verifica `postcss.config.mjs` y antepone la importación de Tailwind a la hoja global existente del App Router sin descartar CSS previo.
- **Dashild en Next.js App Router (`dashild`, `dashild-auth`)** — requiere Next.js 15–16 App Router, pnpm, Prisma 7 con generador `prisma-client` y un módulo de cliente Prisma. El plan añade el generador documentado de Prisma, ejecuta `prisma generate`, ejecuta el propio CLI `init` de Dashild, verifica metadatos y diagnósticos, y lista cada ruta tocada. Las colisiones con panel, auth, rutas o Prisma existentes fallan cerrado. `--migrate` autoriza por separado `prisma migrate deploy`; el bootstrap de usuarios nunca se ejecuta.
- **Filament 5 en Laravel PHP (`filament/filament`)** — instala Filament con Composer y controla por separado `--install-panel`, `--migrate` y `--create-user` (con `--user-name`, `--user-email` y `--password-stdin`).

## Catálogo solo de dependencias

Express, NestJS, Fastify, paquetes adicionales de Astro y Laravel, y todas las recetas de frameworks Rust y Go usan solo `install_dependencies`. Verifican la versión declarada del framework, delegan los paquetes faltantes en Composer, Cargo, Go o el gestor JavaScript detectado, y no tocan el código ni la configuración de la aplicación. Las previsualizaciones indican explícitamente que el cableado del framework queda en tu aplicación.

| Familia | Frameworks | Recetas |
| --- | --- | --- |
| JavaScript/TypeScript | Astro, Next.js App Router, Express, NestJS, Fastify | 20 por framework (100 en total) |
| Rust | Axum, Actix Web, Rocket, Warp, Poem | 20 por framework (100 en total) |
| Go | Gin, Echo, Fiber, Chi, Gorilla Mux | 20 por framework (100 en total) |
| PHP | Laravel | 20 en total |

Ejemplos:

```sh
porto integrate cors --dry-run --path /path/to/express-project
porto integrate serde --dry-run --path /path/to/axum-project
porto integrate github.com/google/uuid --dry-run --path /path/to/gin-project
porto integrate laravel/horizon --dry-run --path /path/to/laravel-project
```

Usa estos comandos solo con proyectos desechables o proyectos que estés dispuesto a modificar.

## Recetas y catálogos firmados

Las recetas son archivos JSON independientes. Las recetas oficiales viven en el [repositorio principal](https://github.com/getporto/porto/tree/main/recipes/official) y las de la comunidad en el repositorio curado [getporto/recipes](https://github.com/getporto/recipes).

Busca en el catálogo incluido sin conexión con `porto search <query>`, o carga el catálogo oficial firmado desde GitHub Releases:

```sh
porto search dashild
porto search axum
porto integrate dashild --remote --dry-run
porto search dashild --remote --offline
```

Porto verifica la firma Ed25519 y el digest de cada receta incluida antes de usar o cachear contenido remoto. `--remote` sin URL usa el catálogo oficial y la clave pública incluida; las URLs personalizadas requieren `--public-key <hex>`. Usa `--index <file>` para un índice estático local y `--offline` para reutilizar solo la caché verificada previamente.

Los colaboradores pueden probar una receta local en un fixture desechable:

```sh
porto recipe validate path/to/recipe.json --fixture /path/to/disposable-project
porto integrate cors --recipe path/to/recipe.json --dry-run --path /path/to/express-project
```

[Volver a primeros pasos](../getting-started/)
