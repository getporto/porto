# Official recipes

Recipe JSON files in this repository are official Porto integrations, validated by Porto's engine. Official recipes live in `official/<integration>/recipe.json`. Markdown files beside a recipe are optional human documentation.

Community recipes live in the separate curated repository [getporto/recipes](https://github.com/getporto/recipes) with its own CI and signed publication. They should not be added to this repository. Local recipes can still be tested with `integrate --recipe <file>`.

Before opening a pull request, validate the recipe syntax and, where available, its read-only plan against a disposable project fixture:

```sh
porto recipe validate recipes/official/<integration>/recipe.json
porto recipe validate recipes/official/<integration>/recipe.json --fixture /tmp/porto-fixture
porto recipe index --recipes-dir recipes --output recipes/index.json
```

`recipe validate` does not install packages or edit the fixture. Use `porto --path /tmp/porto-fixture integrate <package> --recipe <recipe.json>` for an interactive or explicitly approved test. See [docs/recipes.md](../docs/recipes.md) and [docs/contributing-recipes.md](../docs/contributing-recipes.md).
