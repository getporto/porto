---
title: porto self-update
description: Comprueba si hay un release estable más reciente de Porto e instala su binario precompilado verificado para tu plataforma.
---

`porto self-update` comprueba el último release estable de GitHub en `getporto/porto`, lo compara con la versión del CLI en ejecución y descarga el binario precompilado para la plataforma soportada actual cuando hay una actualización. Verifica el checksum SHA-256 del binario contra el `SHA256SUMS` del release antes de reemplazar el ejecutable actual.

## Sintaxis

```sh
porto self-update [--check | --dry-run | --yes]
```

| Opción | Significado |
| --- | --- |
| `--check` | Informa si hay una actualización y qué asset se usaría sin cambiar nada |
| `--dry-run` | Imprime la URL de descarga, la URL del checksum y la ruta del ejecutable sin descargar ni reemplazar nada |
| `--yes` | Aprueba la actualización sin confirmación interactiva |

Las opciones son mutuamente excluyentes. Cuando hace falta actualizar y no se pasa `--check`, `--dry-run` ni `--yes`, Porto pide confirmación en una terminal interactiva. El uso no interactivo requiere `--yes`.

Las plataformas soportadas son Linux x86_64/arm64, macOS x86_64/arm64 y Windows x64. Las actualizaciones se publican como ejecutables crudos (`porto-<target>` o `.exe`) junto a los archivos de instalación y `SHA256SUMS`.

## Ejemplos

### Comprobar actualizaciones

Cuando la versión instalada está al día:

```sh
$ porto self-update --check
Porto is up to date (current 0.2.2, latest v0.2.2).
```

Cuando existe un release estable más reciente:

```sh
$ porto self-update --check
Update available: 0.2.2 -> v0.2.3
Asset: porto-x86_64-unknown-linux-gnu
```

### Previsualizar la actualización

```sh
$ porto self-update --dry-run
Would download: https://github.com/getporto/porto/releases/download/v0.2.3/porto-x86_64-unknown-linux-gnu
Would verify SHA-256 from: https://github.com/getporto/porto/releases/download/v0.2.3/SHA256SUMS
Would replace: /home/ada/.local/bin/porto
```

### Ejecutar la actualización

```sh
$ porto self-update --yes
Downloading Porto v0.2.3 (porto-x86_64-unknown-linux-gnu)...
Self-update completed. Restart your terminal and verify with porto --version.
```

Porto prepara el ejecutable descargado como archivo temporal hermano con los permisos existentes y reemplaza el binario actual de forma atómica en Unix. En Windows usa un fallback de renombrado si el ejecutable en ejecución está bloqueado y elimina el binario antiguo con una limpieza oculta breve después de salir. `--check` y `--dry-run` no descargan el binario. No se requiere Cargo ni la toolchain de Rust.

Las versiones anteriores a `0.2.1` usaban una autoactualización desde código que compilaba con Cargo. Su antiguo `self-update` todavía llega a `0.2.1`; después se usa la autoactualización con binarios.

## Errores

- Fallo de red o de la API de GitHub: `Cannot check for Porto updates: ...`
- Etiqueta de release no interpretable o inestable: `Cannot compare Porto versions: ...` o `Invalid Porto release tag: ...`
- Plataforma no soportada: `Unsupported platform for self-update: ...`
- Checksum ausente o incorrecto: `SHA-256 checksum verification failed for ...`
- Aprobación no interactiva sin `--yes`: `Self-update requires an interactive terminal or --yes. ...`

En caso de fallo, el binario existente no se modifica.

## Comandos relacionados

- [Primeros pasos](../../getting-started/) — instala un binario compilado desde GitHub Releases.
- [porto detect](../detect/) — verifica el CLI después de actualizar.
