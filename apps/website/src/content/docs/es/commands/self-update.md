---
title: porto self-update
description: Comprueba si hay un release estable más reciente de Porto y recompila el CLI desde el commit del release.
---

`porto self-update` comprueba el último release estable de GitHub en `getporto/porto`, lo compara con la versión del CLI en ejecución y puede recompilar Porto desde el commit del release con Cargo. Todavía no descarga un binario precompilado.

## Sintaxis

```sh
porto self-update [--check | --dry-run | --yes]
```

| Opción | Significado |
| --- | --- |
| `--check` | Informa si hay una actualización sin cambiar nada |
| `--dry-run` | Imprime el comando de Cargo sin ejecutarlo |
| `--yes` | Aprueba la actualización sin confirmación interactiva |

Las opciones son mutuamente excluyentes. Cuando hace falta actualizar y no se pasa `--check`, `--dry-run` ni `--yes`, Porto pide confirmación en una terminal interactiva. El uso no interactivo requiere `--yes`.

## Ejemplos

### Comprobar actualizaciones

Cuando la versión instalada está al día:

```sh
$ porto self-update --check
Porto is up to date (current 0.1.0, latest v0.1.0).
```

Cuando existe un release estable más reciente, la salida incluye el commit resuelto:

```sh
$ porto self-update --check
Update available: 0.1.0 -> v0.2.0
Commit: <40-character commit SHA>
```

### Previsualizar el comando de actualización

```sh
$ porto self-update --dry-run
Would run: cargo install --git https://github.com/getporto/porto.git --rev <commit> --locked --force porto-cli
```

### Ejecutar la actualización

```sh
$ porto self-update --yes
Running: cargo install --git https://github.com/getporto/porto.git --rev <commit> --locked --force porto-cli

...Cargo build and installation output...
Self-update completed. Restart your terminal and verify with porto --version.
```

La compilación desde código requiere la toolchain de Rust y acceso a red, y ejecuta los scripts de build normales de Cargo. Reinstalar con el script de instalación es actualmente la forma más rápida de obtener la actualización con un binario precompilado.

## Errores

- Fallo de red o de la API de GitHub: `Cannot check for Porto updates: ...`
- Etiqueta de release no interpretable: `Cannot compare Porto versions: ...`
- Aprobación no interactiva sin `--yes`: `Self-update requires an interactive terminal or --yes. ...`
- Fallo de Cargo: `cargo install failed: ...` conservando el código de salida de Cargo.

## Comandos relacionados

- [Primeros pasos](../../getting-started/) — instala un binario compilado desde GitHub Releases.
- [porto detect](../detect/) — verifica el CLI después de actualizar.
