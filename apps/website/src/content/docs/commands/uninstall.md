---
title: porto uninstall
description: Remove the Porto CLI binary from this machine and optionally purge its local recipe cache.
---

`porto uninstall` removes the running Porto executable. It does not need a project directory and does not touch project files or dependencies.

## Syntax

```sh
porto uninstall [--dry-run | --yes] [--purge]
```

| Option | Meaning |
| --- | --- |
| `--dry-run` | Print the binary and cache paths without deleting anything |
| `--yes` | Approve removal without an interactive prompt |
| `--purge` | Also remove Porto's local recipe cache |

`--dry-run` and `--yes` are mutually exclusive. Without either flag, Porto asks for `[y/N]` confirmation in an interactive terminal. Non-interactive use requires `--yes`.

## Examples

Preview what would be removed:

```sh
$ porto uninstall --dry-run --purge
Porto uninstall plan
Binary: /home/ada/.local/bin/porto
Cache to remove: /home/ada/.cache/porto

No files were removed.
```

Remove the binary while keeping the cache:

```sh
$ porto uninstall
Porto uninstall plan
Binary: /home/ada/.local/bin/porto
Cache to keep: /home/ada/.cache/porto

Remove this Porto installation? [y/N] y
Removed binary: /home/ada/.local/bin/porto
Porto uninstalled. Restart your terminal if the old binary still appears in your shell hash.
```

Remove the binary and recipe cache non-interactively:

```sh
$ porto uninstall --yes --purge
Porto uninstall plan
Binary: /home/ada/.local/bin/porto
Cache to remove: /home/ada/.cache/porto

Removed binary: /home/ada/.local/bin/porto
Removed cache: /home/ada/.cache/porto
Porto uninstalled. Restart your terminal if the old binary still appears in your shell hash.
```

The cache location follows `PORTO_CACHE_DIR`, `XDG_CACHE_HOME`, `HOME/.cache`, or `LOCALAPPDATA` on Windows, using the same `<base>/porto` directory as remote recipe caching.

## Notes

- Only the currently running Porto executable is deleted; empty install directories and shell PATH entries are left alone.
- On Windows, a running binary cannot be deleted while active. Porto renames it to a temporary file and runs a short hidden cleanup that deletes it shortly after the command exits; no administrator terminal is required. The plan prints `Binary removal scheduled:` on Windows. Remove the installer-created user PATH entry manually if present.
- On Unix, run `hash -r` or open a new terminal if the shell cached the old command path.
- `--purge` refuses to remove a symlinked cache path or a cache path that contains the running binary.

## Related commands

- [Getting started](../../getting-started/) — reinstall Porto later with the install scripts.
- [porto self-update](../self-update/) — update before uninstalling if needed.
