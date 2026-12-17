#!/usr/bin/env bash
set -euo pipefail

suite="${1:-}"
porto="${PORTO_BIN:-target/debug/porto}"
if [[ "$suite" != "astro" && "$suite" != "laravel" ]]; then
  echo "Usage: tests/real-integration.sh <astro|laravel>" >&2
  exit 2
fi

tmp="$(mktemp -d "${TMPDIR:-/tmp}/porto-real-${suite}.XXXXXX")"
trap 'rm -rf "$tmp"' EXIT

run_astro() {
  local project="$tmp/astro"
  mkdir -p "$project/src/pages"
  cat > "$project/package.json" <<'JSON'
{
  "name": "porto-astro-integration",
  "private": true,
  "type": "module",
  "scripts": {
    "build": "astro build"
  },
  "dependencies": {
    "astro": "^7.5.2"
  }
}
JSON
  cat > "$project/astro.config.mjs" <<'JS'
import { defineConfig } from 'astro/config';

export default defineConfig({});
JS
  cat > "$project/src/pages/index.astro" <<'ASTRO'
---
---
<!doctype html>
<html lang="en">
  <head><meta charset="utf-8" /><title>Porto integration</title></head>
  <body><h1 class="text-red-500 p-4">Porto integration</h1></body>
</html>
ASTRO
  (cd "$project" && npm install --no-audit --no-fund)
  "$porto" --path "$project" integrate tailwindcss --dry-run > "$tmp/astro-dry-run.txt"
  grep -q "npm install tailwindcss@^4 @tailwindcss/vite@^4" "$tmp/astro-dry-run.txt"

  python3 - "$porto" "$project" <<'PY'
import errno
import os
import pty
import select
import subprocess
import sys
import time

binary, project = sys.argv[1], sys.argv[2]
master, slave = pty.openpty()
transcript = b""
with subprocess.Popen(
    [binary, "--path", project, "integrate", "tailwindcss"],
    stdin=slave,
    stdout=slave,
    stderr=slave,
) as child:
    os.close(slave)
    sent = False
    deadline = time.monotonic() + 120
    while time.monotonic() < deadline:
        if not select.select([master], [], [], 1)[0]:
            continue
        try:
            transcript += os.read(master, 8192)
        except OSError as error:
            if error.errno == errno.EIO:
                break
            raise
        if not sent and b"Type 'yes' to confirm:" in transcript:
            os.write(master, b"yes\n")
            sent = True
    if child.poll() is None:
        child.kill()
    code = child.wait(timeout=5)
    os.close(master)
if code != 0 or b"Integration verified" not in transcript:
    sys.stderr.buffer.write(transcript)
    sys.exit(code or 1)
PY

  (cd "$project" && npm run build)
  grep -Rq "text-red-500" "$project/dist"
  "$porto" --path "$project" integrate tailwindcss > "$tmp/astro-noop.txt"
  grep -q "No changes needed" "$tmp/astro-noop.txt"
  echo "Astro/Tailwind real integration passed."
}

run_laravel() {
  local project="$tmp/laravel"
  composer create-project laravel/laravel:^13.0 "$project" \
    --no-interaction --no-scripts --prefer-dist
  cp "$project/.env.example" "$project/.env"
  touch "$project/database/database.sqlite"
  (cd "$project" && php artisan key:generate --no-interaction)

  local password
  password="$(php -r 'echo bin2hex(random_bytes(16));')"
  printf '%s\n' "$password" | "$porto" --path "$project" integrate filament/filament \
    --yes --install-panel --migrate --create-user \
    --user-name "Porto CI" --user-email "porto-ci@example.test" --password-stdin

  cat > "$project/tests/Feature/PortoFilamentTest.php" <<'PHP'
<?php

namespace Tests\Feature;

use App\Models\User;
use Tests\TestCase;

class PortoFilamentTest extends TestCase
{
    public function test_porto_configured_filament_panel(): void
    {
        config([
            'app.env' => 'local',
            'database.default' => 'sqlite',
            'database.connections.sqlite.database' => database_path('database.sqlite'),
        ]);
        $this->get('/admin/login')->assertOk();
        $user = User::where('email', 'porto-ci@example.test')->sole();
        $this->actingAs($user)->get('/admin')->assertOk();
        $this->assertFileExists(public_path('css/filament/filament/app.css'));
    }
}
PHP
  (cd "$project" && php artisan test --filter=PortoFilamentTest)
  echo "Laravel/Filament real integration passed."
}

run_"$suite"
