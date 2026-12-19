---
title: Primeros pasos
description: Instala Porto, inspecciona tu proyecto y gestiona dependencias con los gestores de paquetes nativos.
---

Porto es un CLI local que mantiene al mando a tus gestores de paquetes nativos y añade un flujo predecible para operaciones con dependencias e integraciones de frameworks.

Esta guía cubre lo esencial. La [referencia de comandos](../commands/detect/) documenta cada comando con ejemplos en PHP, JavaScript, Rust y Go, usando los proyectos ficticios de [Proyectos de ejemplo](../examples/).

## Instalar Porto

Hay binarios compilados para Linux x86_64/arm64, macOS x86_64/arm64 y Windows x64. Los scripts de instalación descargan el asset correspondiente de GitHub Releases y verifican su checksum SHA-256 antes de instalar.

### Linux x86_64/arm64 y macOS x86_64/arm64

```sh
curl -fsSL https://getporto.dev/install | sh
```

### Windows x64 (PowerShell)

```powershell
powershell -ExecutionPolicy Bypass -c "irm https://getporto.dev/install | iex"
```

Verifica la instalación:

```sh
porto --version
```

`https://getporto.dev/install` redirige al instalador de shell en Unix y al instalador de PowerShell cuando la petición viene de PowerShell; `https://getporto.dev/install.sh` y `https://getporto.dev/install.ps1` también están disponibles directamente. Antes de descargar, ambos instaladores comprueban si existe un binario `porto` en el destino de instalación o en tu `PATH` y leen su versión. Si coincide con la versión objetivo o es más reciente, el instalador termina sin cambiar nada; si es anterior, actualiza el binario; si no existe, instala desde cero. Usa `PORTO_VERSION=v0.2.2` para fijar una versión o `PORTO_INSTALL_DIR` para elegir otro destino. El instalador de Unix instala por defecto en `$HOME/.local/bin` y el de Windows en `%LOCALAPPDATA%\Programs\Porto\bin`. Los binarios de Linux requieren glibc 2.34 o posterior.

## Detectar tu proyecto

Porto trabaja desde el directorio actual o desde otro proyecto con `--path`:

```sh
porto --path /path/to/project detect
porto --path /path/to/project doctor
```

`detect` revisa un directorio en busca de manifiestos de PHP/Composer, Rust/Cargo, Go Modules y JavaScript (npm, pnpm, Yarn y Bun). `doctor` también sondea las herramientas nativas disponibles en tu `PATH`. Los sondeos no tienen timeout, así que ejecútalos en un entorno de confianza.

## Trabajar con los gestores nativos

Porto delega los cambios de dependencias en el gestor nativo seleccionado para el proyecto. Usa `--dry-run` para inspeccionar el comando exacto sin ejecutarlo:

```sh
porto --path /path/to/project add stripe --php --dry-run
porto --path /path/to/project add tailwind@3.3.2 --js --dry-run
```

En un proyecto mixto de PHP y JavaScript, `porto add` pregunta por el ecosistema en una terminal. Pasa `--php` o `--js` para elegirlo explícitamente, y `--manager` si detecta más de un gestor de JavaScript. Una versión omitida usa el valor por defecto del gestor nativo; `@latest` solicita su etiqueta `latest`.

| Tarea | Comando |
| --- | --- |
| Listar dependencias directas declaradas | `porto list` |
| Eliminar una dependencia directa | `porto remove PACKAGE --php` |
| Restaurar dependencias | `porto install` |
| Restaurar con un lockfile congelado | `porto install --locked` |
| Previsualizar actualizaciones | `porto update --dry-run` |
| Informar de actualizaciones disponibles | `porto outdated` |
| Informar de avisos de seguridad | `porto audit` |

`porto list` lee las dependencias directas declaradas en `composer.json`, `Cargo.toml`, `package.json` y `go.mod` sin ejecutar un gestor nativo. Filtra con `--php`, `--js`, `--rust` o `--go`.

Las herramientas nativas controlan la resolución, la instalación y los cambios en manifiestos y lockfiles. Porto conserva su salida y su código de salida. Las capacidades que un gestor no ofrece se informan explícitamente en lugar de darse por buenas: por ejemplo, la eliminación en Go Modules, `audit` en Cargo y Go, o los informes no interactivos de `outdated` en Cargo y Yarn Berry. `porto install --locked` requiere un `composer.lock` existente en Composer y usa el modo congelado del gestor cuando está disponible.

## Recetas y catálogos remotos

La búsqueda de recetas funciona sin conexión con el catálogo incluido:

```sh
porto search tailwind
```

Carga el catálogo oficial firmado desde GitHub Releases con `--remote` sin URL:

```sh
porto search tailwind --remote
porto search filament --remote --offline
```

El bundle remoto y su firma separada se verifican con la clave pública Ed25519 incluida antes de usarlos. El contenido verificado se guarda en caché local; `--offline` reutiliza esa caché sin acceso a la red. Las URLs remotas personalizadas requieren `--public-key <hex>`. Continúa con el [flujo de integración](../integrations/) o valida una receta local:

```sh
porto recipe validate /path/to/recipe.json --fixture /path/to/disposable-project
```

## Actualizar Porto

Comprueba si hay una versión estable más reciente en GitHub Releases:

```sh
porto self-update --check
porto self-update
```

`porto self-update` descarga el ejecutable precompilado para tu plataforma desde el último release estable de GitHub, verifica su checksum SHA-256 contra el `SHA256SUMS` del release y reemplaza el binario en ejecución. Usa `--dry-run` para previsualizar la URL del asset y la fuente del checksum, o `--yes` para actualizar sin interacción. Las versiones anteriores a `0.2.1` todavía compilan la actualización con Cargo una vez; al llegar a `0.2.1`, las actualizaciones usan binarios verificados del release.

Para quitar Porto de esta máquina, ejecuta `porto uninstall`; consulta [porto uninstall](../commands/uninstall/) para `--dry-run`, `--yes` y `--purge`.
