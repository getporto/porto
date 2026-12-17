# Integration Recipes

Bundled JSON recipes plan and apply [Tailwind CSS 4 for Astro](specification.md#implemented-astro-integration) and [Filament 5 for Laravel PHP](specification.md#implemented-filament-integration) after approval. Official recipes live in this repository under `recipes/official/`; community recipes live in the separate curated repository [getporto/recipes](https://github.com/getporto/recipes) with its own CI and signed publication. The CLI also loads a local recipe selected with `integrate --recipe <file>`. The schema is version 1. Signed remote bundles and manually approved release publication are implemented; arbitrary plugin code is not.

An Integration Recipe declares a canonical package integration for a framework, compatible versions, typed dependencies, and an ordered subset of supported engine steps. JSON is the authoring format, with optional Markdown documentation alongside it. Recipes cannot provide executable code, shell scripts, arbitrary flags, or file paths outside the engine's transformations.

## Schema version 1

The bundled authoritative examples are [recipes/official/tailwindcss-astro/recipe.json](../recipes/official/tailwindcss-astro/recipe.json) and [recipes/official/filament-laravel-php/recipe.json](../recipes/official/filament-laravel-php/recipe.json). The fields are:

| Field | Contract |
|---|---|
| `schema` | Must be `1`. Unknown fields and duplicate dependencies are rejected. Recipes are limited to 32 KiB. |
| `id` | Lowercase slug with two or three `/`-separated segments, such as `tailwindcss/astro`. The directory names are not used to resolve identity. |
| `version` | Stable three-component recipe revision, such as `0.2.0`. Use a new revision for a changed published recipe. |
| `package` | Canonical registry package ID for the recipe's primary package. |
| `aliases` | Optional array of up to eight distinct lowercase slugs. `tailwindcss` and `filament` are built-in names and aliases. |
| `framework` | Engine adapter: `astro` (npm-family projects) or `laravel_php` (Composer projects). |
| `compatibility` | Exact three-component `min` and exclusive `before` framework versions. Astro supports 5.2.0 through 7.x. Laravel supports 11.28.0 through 13.x. |
| `dependencies` | Registry-name-to-constraint map, at most 32 entries, including `package`. Constraints are stable exact versions or caret versions such as `^4`. |
| `steps` | Ordered list of supported steps. Starts with `install_dependencies`; duplicates and out-of-order steps fail validation. |
| `presentation` | Optional title, color, and ASCII art for the CLI plan header. |

## Steps and execution boundaries

| Step | Supported framework | Behavior |
|---|---|---|
| `install_dependencies` | Both | Delegate the declared missing dependencies to the project's native manager. Existing project declarations must be compatible. Dependencies not declared by a recipe are not removed. Exact versions request native exact-saving where supported; for Composer the lockfile records exact resolution. |
| `astro_tailwind_vite` | Astro | Configure the supported starter `astro.config.mjs` and verify the Vite plugin wiring. |
| `astro_tailwind_stylesheet` | Astro | Create or verify `src/styles/global.css`. |
| `astro_tailwind_entry` | Astro | Connect the stylesheet import in the supported Astro layout or page entry. |
| `filament_install_panel` | Laravel PHP | Discover the package, run the Filament panel installer with no interaction, and verify the admin login route, unless a supported panel is already registered. |
| `laravel_migrate` | Laravel PHP | Run all pending migrations against the configured database when explicitly approved. |
| `filament_create_user` | Laravel PHP | Create an admin-panel user after verifying the login route. Scripted creation uses stdin for the password. |

Astro steps may only be used together with their required Tailwind dependencies and valid compatibility bounds. Laravel PHP allows the panel, migration, and user steps with Filament 5 and valid bounds. Step validation does not add new capabilities to the engine. Adding an operation or transformation requires reviewed Rust code and tests. Configuration edits remain bounded to the exact supported forms; unsupported configuration fails planning rather than applying fragile text replacement.

## Presentation

The optional `presentation` object lets contributors add a small visual header to the plan without affecting execution:

```json
{
  "title": "Tailwind on Astro",
  "color": "cyan",
  "art": [
    "   ~   ",
    "  ~~~  ",
    " ~~~~~ "
  ]
}
```

JSON **does not support comments**, so these diagnostic examples are shown separately. A real file contains only fields. `title` is at most 64 bytes; `art` contains up to 8 lines of at most 72 bytes each. All text must be printable ASCII (`0x20`–`0x7e`) and is emitted literally: control characters, escape sequences, terminal hyperlinks, ANSI codes, and Unicode are rejected. `color` accepts `red`, `green`, `yellow`, `blue`, `magenta`, or `cyan`. Color applies only to the header when stdout is a terminal, `NO_COLOR` is absent, and `TERM` is not `dumb`. It never changes permissions, commands, or Verification.

## Validation and local use

Validation is offline and does not read recipe URLs or invoke native managers:

```sh
porto recipe validate recipes/official/tailwindcss-astro/recipe.json
porto recipe validate /path/to/local-recipe.json --fixture /tmp/disposable-astro-project
```

Without `--fixture`, validation checks JSON structure, duplicate keys, schema constraints, canonical names, compatibility bounds, allowed steps, and presentation constraints. With `--fixture`, it also runs the read-only planner against a disposable project, validating the plan, file preconditions, ordering, and Verification list without modifying files or starting commands. Official fixtures live under `tests/fixtures/recipes/` and `tests/validate-recipe-fixtures.sh` (run by the `Recipes` workflow) checks their planned commands and edits.

Use the same local file in integration planning or approved application:

```sh
porto --path /tmp/disposable-project integrate tailwindcss --recipe /path/to/recipe.json --dry-run
```

Apply mode still requires the normal interactive approval or the supported explicit Laravel flags. Local recipes and recipes loaded from signed remote bundles remain untrusted data and receive the same schema and operation checks as bundled recipes. Remote bundles require an explicit URL and trusted Ed25519 public key and are verified before use or caching; approved release publication signs the static bundle manually. See [contributing recipes](contributing-recipes.md), the [Recipe Registry](registry.md), and the [security model](security-model.md).
