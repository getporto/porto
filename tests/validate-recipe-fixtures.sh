#!/usr/bin/env bash
set -euo pipefail

porto="${PORTO_BIN:-target/debug/porto}"
if [[ ! -x "$porto" ]]; then
  echo "Porto binary not found or not executable: $porto" >&2
  exit 1
fi

tmp="$(mktemp -d "${TMPDIR:-/tmp}/porto-recipe-fixtures.XXXXXX")"
trap 'rm -rf "$tmp"' EXIT

check() {
  local name="$1"
  local recipe="$2"
  local fixture="$3"
  shift 3
  local output="$tmp/$name.txt"
  "$porto" recipe validate "$recipe" --fixture "$fixture" > "$output"
  for expected in "$@"; do
    if ! grep -Fq -- "$expected" "$output"; then
      cat "$output" >&2
      echo "Missing expected plan line for $recipe: $expected" >&2
      exit 1
    fi
  done
  echo "Validated fixture for $recipe"
}

check tailwindcss-astro \
  recipes/official/tailwindcss-astro/recipe.json \
  tests/fixtures/recipes/tailwindcss-astro \
  "pnpm add tailwindcss@^4 @tailwindcss/vite@^4" \
  "Create src/styles/global.css" \
  "Edit src/pages/index.astro"

check filament-laravel-php \
  recipes/official/filament-laravel-php/recipe.json \
  tests/fixtures/recipes/filament-laravel-php \
  "composer require filament/filament:^5.0 --no-interaction --no-scripts --no-plugins" \
  "php artisan filament:install --panels --no-interaction" \
  "php artisan migrate --no-interaction" \
  "php artisan make:filament-user --panel=admin"
