# Contributing Integration Recipes

Porto ships JSON recipes, loads local recipe files, and can consume signed remote recipe bundles. **Official recipes** live in this repository under `recipes/official/` and publish to the default official GitHub Release catalog URL with an embedded public key. **Community recipes** live in the separate curated [getporto/recipes](https://github.com/getporto/recipes) repository with its own validation CI, signed release workflow, and explicit public key for custom `--remote` usage.

## Where to contribute

- **Official recipes and engine changes:** open a pull request in this repository.
- **Community recipes:** submit a pull request to [getporto/recipes](https://github.com/getporto/recipes). Do not add community recipes to this repository. Authors do not need their own repository in the initial workflow.
- **GitHub issue:** Suggest an integration, report a compatibility gap, or request a new engine step. Include the canonical package ID, framework/runtime versions, and upstream setup instructions.
- **Website:** A later static form can generate `recipe.json` in the browser and guide the author to the appropriate repository. It needs no backend, and a submission does not publish a recipe.

## Repository layout

Official recipes in this repository (320 recipes at the time of writing). `tests/apply-recipe-fixtures.sh <js|rust|go|laravel>` applies every fixture in a disposable copy with the deterministic mock managers in `tests/fake-bin/` and checks that the post-apply plan has no required operations; the `Recipes` workflow runs this matrix by family in addition to building/testing Porto and validating the catalog and fixtures.

```text
recipes/
  official/
    tailwindcss-astro/recipe.json
    dashild-nextjs-app-router/recipe.json
    serde-axum/recipe.json
    uuid-gin/recipe.json
    cors-express/recipe.json
    laravel-horizon/recipe.json
    ... one folder per recipe
  index.json
```

The bundled catalog currently covers Astro, Next.js App Router, Express, NestJS, and Fastify (20 recipes each), Axum, Actix Web, Rocket, Warp, and Poem (20 recipes each), Gin, Echo, Fiber, Chi, and Gorilla Mux (20 recipes each), and Laravel PHP (20 recipes). Recipes with only `install_dependencies` are dependency-only: they check the declared framework version and delegate to the native package manager without modifying application code. Framework wiring recipes use reviewed typed steps and require fixtures covering unsupported edits, collisions, and repeat behavior.

The community repository keeps curated JSON files with its own index and publication workflow. Bundled recipes are validated by the engine. Markdown beside a recipe is optional documentation; Rust stays in the engine and adapters. Fixture projects can live under `tests/fixtures/recipes/` and use the same recipe ID. `official` means maintained by Porto, not endorsed by the package vendor. `community` means contributed and maintained by an external author and reviewed before inclusion. Promotion changes maintenance ownership, not the stable recipe ID.

## Submission and review

1. **Describe the integration.** Link upstream installation instructions, canonical package IDs and registry, a tested framework/runtime/manager combination, and an existing-project example. Identify why the recipe helps compared with the upstream installer.
2. **Author declarative JSON.** Follow the [version 1 schema](recipes.md). Use a unique ID, immutable revision, exact compatibility bounds, supported dependencies (including optional `dev_dependencies`), and ordered steps. Do not add scripts, credentials, URLs, shell commands, or unsupported operations through fields. Optional `presentation` text allows printable ASCII titles and limited art with safe color names. Dependency-only recipes must say so in their review and docs; framework wiring must use reviewed engine steps with fixtures and collision tests.
3. **Validate locally.** Run `porto recipe validate <recipe.json>` and then `porto recipe validate <recipe.json> --fixture <disposable-project>`. This checks schema, duplicate keys, capabilities, compatibility, and the read-only plan without changing files or starting tools. In this repository the `Recipes` workflow validates every tracked `recipes/**/recipe.json` file, checks that `recipes/index.json` matches a fresh generation, and runs `tests/validate-recipe-fixtures.sh` against every official fixture under `tests/fixtures/recipes/`. Add or update the matching fixture when changing an official recipe; fixture projects use the disposable project structure and must not contain real credentials. Refresh the index with `porto recipe index --recipes-dir recipes --output recipes/index.json` before committing an official recipe change. `porto search` queries the bundled index offline; local indexes can be supplied with `--index`. Use `porto --path <disposable-project> integrate <package> --recipe <recipe.json>` only against disposable fixtures to test approved behavior. Native installs can run lifecycle code; never use real project data or credentials. Test incompatible versions, pre-existing configuration, failure handling, and repeat behavior.
4. **Review.** Require domain review of framework correctness and native semantics, plus review of dependencies, compatibility bounds, permissions, and any engine change. Presentation must not include terminal control sequences or misleading claims. Review changes to recipes even when the schema is unchanged. Use the repository issue forms for proposals or recipe problems and the pull request template for validation evidence.
5. **Release.** After CI and maintainer approval, merge the PR. Publication is a separate manual `Publish Recipes` workflow on an approved existing release tag using the `recipes-publish` environment and the `RECIPES_SIGNING_KEY` secret; it generates and signs `porto-recipes-registry.json`, attaches the bundle and `.sig` without overwriting, and merges their entries into the release's combined `SHA256SUMS`. Merging is not publication. Never replace a published revision in place.

Authors do not need Rust knowledge for recipes using existing steps. New operations or transformations require a separate reviewed library contribution and tests.
