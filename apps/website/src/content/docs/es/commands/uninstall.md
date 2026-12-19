---
title: porto uninstall
description: Elimina el binario del CLI de Porto de esta máquina y opcionalmente purga su caché local de recetas.
---

`porto uninstall` elimina el ejecutable de Porto que está en ejecución. No necesita un directorio de proyecto y no toca archivos ni dependencias del proyecto.

## Sintaxis

```sh
porto uninstall [--dry-run | --yes] [--purge]
```

| Opción | Significado |
| --- | --- |
| `--dry-run` | Imprime las rutas del binario y la caché sin eliminar nada |
| `--yes` | Aprueba la eliminación sin confirmación interactiva |
| `--purge` | Elimina también la caché local de recetas de Porto |

`--dry-run` y `--yes` son mutuamente excluyentes. Sin ninguna de las dos opciones, Porto pide confirmación `[y/N]` en una terminal interactiva. El uso no interactivo requiere `--yes`.

## Ejemplos

Previsualiza lo que se eliminaría:

```sh
$ porto uninstall --dry-run --purge
Porto uninstall plan
Binary: /home/ada/.local/bin/porto
Cache to remove: /home/ada/.cache/porto

No files were removed.
```

Elimina el binario conservando la caché:

```sh
$ porto uninstall
Porto uninstall plan
Binary: /home/ada/.local/bin/porto
Cache to keep: /home/ada/.cache/porto

Remove this Porto installation? [y/N] y
Removed binary: /home/ada/.local/bin/porto
Porto uninstalled. Restart your terminal if the old binary still appears in your shell hash.
```

Elimina el binario y la caché de recetas sin interacción:

```sh
$ porto uninstall --yes --purge
Porto uninstall plan
Binary: /home/ada/.local/bin/porto
Cache to remove: /home/ada/.cache/porto

Removed binary: /home/ada/.local/bin/porto
Removed cache: /home/ada/.cache/porto
Porto uninstalled. Restart your terminal if the old binary still appears in your shell hash.
```

La ubicación de la caché sigue `PORTO_CACHE_DIR`, `XDG_CACHE_HOME`, `HOME/.cache` o `LOCALAPPDATA` en Windows, usando el mismo directorio `<base>/porto` que la caché de recetas remotas.

## Notas

- Solo se elimina el ejecutable de Porto en ejecución; los directorios de instalación vacíos y las entradas del PATH del shell no se tocan.
- En Windows, un binario en ejecución no se puede eliminar mientras está activo. Porto lo renombra a un archivo temporal y lanza una limpieza oculta breve que lo elimina poco después de que el comando termina; no hace falta una terminal de administrador. En el plan se muestra `Binary removal scheduled:` en Windows. Quita manualmente la entrada PATH de usuario creada por el instalador si existe.
- En Unix, ejecuta `hash -r` o abre una terminal nueva si el shell guardó en caché la ruta antigua.
- `--purge` rechaza eliminar una ruta de caché que sea un enlace simbólico o que contenga el binario en ejecución.

## Comandos relacionados

- [Primeros pasos](../../getting-started/) — reinstala Porto más tarde con los scripts de instalación.
- [porto self-update](../self-update/) — actualiza antes de desinstalar si hace falta.
