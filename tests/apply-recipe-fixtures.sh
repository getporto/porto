#!/usr/bin/env bash
set -euo pipefail

family="${1:-}"
if [[ "$family" != "js" && "$family" != "rust" && "$family" != "go" && "$family" != "laravel" ]]; then
  echo "Usage: tests/apply-recipe-fixtures.sh <js|rust|go|laravel>" >&2
  exit 2
fi

porto="${PORTO_BIN:-target/debug/porto}"
if [[ ! -x "$porto" ]]; then
  echo "Porto binary not found or not executable: $porto" >&2
  exit 1
fi

workspace="$(cd "$(dirname "$0")/.." && pwd)"
export PATH="$workspace/tests/fake-bin:$PATH"
tmp="$(mktemp -d "${TMPDIR:-/tmp}/porto-apply-fixtures.XXXXXX")"
trap 'rm -rf "$tmp"' EXIT

mapfile -t entries < <(python3 - "$workspace" "$family" <<'PY'
import json
import pathlib
import sys

workspace = pathlib.Path(sys.argv[1])
family = sys.argv[2]
families = {
    "js": {"astro", "nextjs_app_router", "express", "nestjs", "fastify"},
    "rust": {"axum", "actix_web", "rocket", "warp", "poem"},
    "go": {"gin", "echo", "fiber", "chi", "gorilla_mux"},
    "laravel": {"laravel_php"},
}
for recipe_path in sorted((workspace / "recipes" / "official").glob("*/recipe.json")):
    recipe = json.loads(recipe_path.read_text())
    if recipe["framework"] in families[family]:
        print(f"{recipe_path.parent.name}\t{recipe['package']}")
PY
)

if ((${#entries[@]} == 0)); then
  echo "No recipes found for family $family" >&2
  exit 1
fi

count=0
for entry in "${entries[@]}"; do
  IFS=$'\t' read -r folder package <<< "$entry"
  recipe="$workspace/recipes/official/$folder/recipe.json"
  fixture="$workspace/tests/fixtures/recipes/$folder"
  if [[ ! -d "$fixture" ]]; then
    echo "Missing fixture for $folder" >&2
    exit 1
  fi
  echo "::group::Apply fixture $folder"
  "$porto" recipe validate "$recipe" --fixture "$fixture" > "$tmp/validate.log"
  project="$tmp/$folder"
  cp -R "$fixture" "$project"
  if ! "$porto" --path "$project" integrate "$package" --yes > "$tmp/apply.log" 2>&1; then
    cat "$tmp/apply.log" >&2
    echo "Apply failed for $folder ($package)" >&2
    exit 1
  fi
  if ! "$porto" --path "$project" integrate "$package" --dry-run > "$tmp/after.log" 2>&1; then
    cat "$tmp/after.log" >&2
    echo "Post-apply preview failed for $folder ($package)" >&2
    exit 1
  fi
  if grep -Eq '^  (Run in project:|Create |Edit |Append to )' "$tmp/after.log"; then
    cat "$tmp/after.log" >&2
    echo "Recipe still reports required operations after apply: $folder ($package)" >&2
    exit 1
  fi
  echo "Applied and verified $folder ($package)"
  echo "::endgroup::"
  count=$((count + 1))
done

echo "Applied and verified $count $family recipes."
