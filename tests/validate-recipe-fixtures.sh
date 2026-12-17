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

check tailwindcss-nextjs-app-router \
  recipes/official/tailwindcss-nextjs-app-router/recipe.json \
  tests/fixtures/recipes/tailwindcss-nextjs-app-router \
  "pnpm add tailwindcss@^4 @tailwindcss/postcss@^4" \
  "Create postcss.config.mjs" \
  "Edit src/app/globals.css"

check dashild-nextjs-app-router \
  recipes/official/dashild-nextjs-app-router/recipe.json \
  tests/fixtures/recipes/dashild-nextjs-app-router \
  "pnpm exec prisma generate" \
  "pnpm exec dashild init --auth none --path /admin --yes" \
  "generator dashild {" \
  "Optional (approval required): pnpm exec prisma migrate deploy"

check dashild-better-auth-nextjs-app-router \
  recipes/official/dashild-better-auth-nextjs-app-router/recipe.json \
  tests/fixtures/recipes/dashild-better-auth-nextjs-app-router \
  "pnpm add --save-exact better-auth@^1.7.27" \
  "pnpm exec dashild init --auth better-auth --path /admin --yes" \
  "src/app/api/auth/[...all]/route.ts" \
  "model User {"

check react-astro \
  recipes/official/react-astro/recipe.json \
  tests/fixtures/recipes/react-astro \
  "pnpm add @astrojs/react@^7.1 react@^19.0 react-dom@^19.0" \
  "import react from '@astrojs/react';" \
  "integrations: [react()],"

check cloudflare-astro \
  recipes/official/cloudflare-astro/recipe.json \
  tests/fixtures/recipes/cloudflare-astro \
  "pnpm add @astrojs/cloudflare@^15.0" \
  "pnpm add --save-dev cf@^1.1" \
  "adapter: cloudflare(),"

check pint-laravel-php \
  recipes/official/pint-laravel-php/recipe.json \
  tests/fixtures/recipes/pint-laravel-php \
  "composer require --dev laravel/pint:^1.33 --no-interaction --no-scripts --no-plugins"

check cors-express \
  recipes/official/cors-express/recipe.json \
  tests/fixtures/recipes/cors-express \
  "pnpm add cors@^2.8" \
  "Confirm cors is declared with a compatible ^2.8 constraint."

check serde-axum \
  recipes/official/serde-axum/recipe.json \
  tests/fixtures/recipes/serde-axum \
  "cargo add serde@^1.0" \
  "Framework: Axum (Cargo.toml: axum 0.8)"

check uuid-gin \
  recipes/official/uuid-gin/recipe.json \
  tests/fixtures/recipes/uuid-gin \
  "go get github.com/google/uuid@v1.6.0" \
  "Framework: Gin (go.mod: github.com/gin-gonic/gin v1.12.0)"

check laravel-horizon \
  recipes/official/laravel-horizon/recipe.json \
  tests/fixtures/recipes/laravel-horizon \
  "composer require laravel/horizon:^5.52 --no-interaction --no-scripts --no-plugins"

shopt -s nullglob
for recipe in recipes/official/*/recipe.json; do
  folder="$(basename "$(dirname "$recipe")")"
  fixture="tests/fixtures/recipes/$folder"
  if [[ ! -d "$fixture" ]]; then
    echo "Missing official recipe fixture: $fixture" >&2
    exit 1
  fi
  "$porto" recipe validate "$recipe" --fixture "$fixture" > "$tmp/all-$folder.txt"
done
echo "Validated all official recipe fixtures."
