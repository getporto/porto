---
title: Flujo de integración
description: Previsualiza y aplica Tailwind CSS en Astro o Filament en Laravel PHP con Integration Recipes tipadas.
---

Instalar una dependencia es solo parte del trabajo. Las Integration Recipes de Porto describen la configuración del framework, el registro y la verificación que vienen después, usando pasos JSON tipados en lugar de scripts arbitrarios.

## Cómo funciona un plan

Previsualiza una integración antes de cambiar nada:

```sh
porto integrate tailwindcss --dry-run --path /path/to/astro-project
```

El plan de solo lectura muestra el gestor de paquetes seleccionado, las dependencias, las ediciones de archivos propuestas y la verificación prevista. No escribe archivos ni inicia herramientas nativas. Ejecuta el comando sin `--dry-run` en una terminal interactiva para revisar el plan y escribir `yes` y aplicarlo.

Los pasos sensibles piden aprobación explícita. En scripts, `--yes` solo aprueba el paso de dependencias; acciones opcionales como instalar un panel, ejecutar migraciones o crear un usuario necesitan sus propias opciones.

## Tailwind CSS en Astro

Porto soporta Tailwind CSS 4 en proyectos Astro 5.2–7.x compatibles:

```sh
porto integrate tailwindcss --dry-run --path /path/to/astro-project
```

La receta requiere una versión de Astro declarada entre 5.2 y 7.x, un gestor de JavaScript sin ambigüedad y un `astro.config.mjs` inicial compatible. Los archivos personalizados o en conflicto pueden bloquear la previsualización. Al aplicar la receta, el gestor nativo instala Tailwind CSS y `@tailwindcss/vite`; Porto edita la configuración de Astro y la importación de estilos, crea la hoja de estilos global y comprueba el resultado.

## Filament 5 en Laravel PHP

Previsualiza la integración de Filament en una aplicación Laravel existente y configurada:

```sh
porto integrate filament/filament --dry-run --path /path/to/laravel-project
```

Aplicar la integración instala `filament/filament` con Composer, registra el panel y verifica la aplicación. Los pasos opcionales requieren opciones separadas:

- `--install-panel` instala el panel de Filament.
- `--migrate` ejecuta las migraciones pendientes contra la base de datos configurada.
- `--create-user` crea un usuario del panel con `--user-name`, `--user-email` y una contraseña leída desde `--password-stdin`.

Usa estos comandos solo con proyectos desechables o proyectos que estés dispuesto a modificar.

## Recetas y catálogos firmados

Las recetas son archivos JSON independientes. Las recetas oficiales viven en el [repositorio principal](https://github.com/getporto/porto/tree/main/recipes/official) y las de la comunidad en el repositorio curado [getporto/recipes](https://github.com/getporto/recipes).

Busca en el catálogo incluido sin conexión con `porto search <query>`, o carga el catálogo oficial firmado desde GitHub Releases:

```sh
porto search tailwind --remote
porto integrate tailwindcss --remote --dry-run
porto search tailwind --remote --offline
```

Porto verifica la firma Ed25519 y el digest de cada receta incluida antes de usar o cachear contenido remoto. `--remote` sin URL usa el catálogo oficial y la clave pública incluida; las URLs personalizadas requieren `--public-key <hex>`. Usa `--index <file>` para un índice estático local y `--offline` para reutilizar solo la caché verificada previamente.

Los colaboradores pueden probar una receta local en un fixture desechable:

```sh
porto recipe validate path/to/recipe.json --fixture /path/to/disposable-project
porto integrate tailwindcss --recipe path/to/recipe.json --dry-run --path /path/to/astro-project
```

[Volver a primeros pasos](../getting-started/)
