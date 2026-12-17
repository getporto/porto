#!/usr/bin/env bash
set -euo pipefail

suite="${1:-}"
porto="${PORTO_BIN:-target/debug/porto}"
if [[ "$suite" != "astro" && "$suite" != "laravel" && "$suite" != "dashild" ]]; then
  echo "Usage: tests/real-integration.sh <astro|laravel|dashild>" >&2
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


run_dashild() {
  local project="$tmp/dashild"
  mkdir -p "$project/src/app" "$project/src/lib" "$project/prisma"
  cat > "$project/package.json" <<'JSON'
{
  "name": "porto-dashild-integration",
  "private": true,
  "packageManager": "pnpm@12.29.0",
  "scripts": {
    "dev": "next dev",
    "build": "next build"
  },
  "dependencies": {
    "next": "16.4.6",
    "react": "19.3.1",
    "react-dom": "19.3.1",
    "@prisma/client": "7.10.1"
  },
  "devDependencies": {
    "prisma": "7.10.1",
    "typescript": "^5.0.0"
  }
}
JSON
  cat > "$project/pnpm-workspace.yaml" <<'YAML'
allowBuilds:
  prisma: true
  "@prisma/engines": true
YAML
  cat > "$project/prisma/schema.prisma" <<'PRISMA'
datasource db {
  provider = "postgresql"
}

generator client {
  provider = "prisma-client"
  output   = "../src/generated/prisma"
}

model Customer {
  id    String @id @default(uuid())
  email String @unique
}
PRISMA
  cat > "$project/prisma.config.ts" <<'TS'
import "dotenv/config";
import { defineConfig, env } from "prisma/config";
export default defineConfig({
  schema: "prisma/schema.prisma",
  datasource: { url: process.env.DIRECT_URL || env("DATABASE_URL") },
});
TS
  cat > "$project/src/lib/prisma.ts" <<'TS'
import { PrismaClient } from "../generated/prisma/client";
// The integration only plans and verifies metadata generation; no database
// connection is made by prisma generate or dashild doctor.
export const prisma = new PrismaClient();
TS
  cat > "$project/src/app/layout.tsx" <<'TSX'
import "./globals.css";

export default function RootLayout({ children }: { children: React.ReactNode }) {
  return <html lang="en"><body>{children}</body></html>;
}
TSX
  cat > "$project/src/app/page.tsx" <<'TSX'
export default function Home() {
  return <main>Porto Dashild integration</main>;
}
TSX
  cat > "$project/src/app/globals.css" <<'CSS'
body { margin: 0; }
CSS
  cat > "$project/.env.example" <<'ENV'
DATABASE_URL="postgresql://user:password@localhost:5432/app"
ENV
  cp "$project/.env.example" "$project/.env"

  (cd "$project" && pnpm install --no-frozen-lockfile)
  "$porto" --path "$project" integrate dashild --dry-run > "$tmp/dashild-dry-run.txt"
  grep -q "pnpm exec dashild init --auth none --path /admin --yes" "$tmp/dashild-dry-run.txt"
  grep -q "Optional (approval required): pnpm exec prisma migrate deploy" "$tmp/dashild-dry-run.txt"
  grep -q "src/app/admin/[[...dashild]]/page.tsx" "$tmp/dashild-dry-run.txt"
  test ! -e "$project/src/dashild"

  # No PostgreSQL server is provisioned. --yes does not authorize migrations,
  # so a successful apply also proves migrations were not run implicitly.
  "$porto" --path "$project" integrate dashild --yes > "$tmp/dashild-apply.txt"
  grep -q "Dashild integration verified" "$tmp/dashild-apply.txt"
  test -f "$project/src/dashild/panel.ts"
  test -f "$project/src/dashild/policies.ts"
  test -f "$project/src/app/admin/[[...dashild]]/page.tsx"
  test -f "$project/src/generated/dashild/dashild-metadata.json"
  test -f "$project/src/generated/prisma/client.ts"

  python3 - "$project" <<'PYCODE'
import json
import pathlib
import sys

project = pathlib.Path(sys.argv[1])
metadata = json.loads((project / "src/generated/dashild/dashild-metadata.json").read_text())
assert metadata["formatVersion"] == 1, metadata
assert [model["name"] for model in metadata["models"]] == ["Customer"], metadata
package = json.loads((project / "package.json").read_text())
assert package["scripts"]["dev"] == "next dev"
assert package["scripts"]["dashild"] == "dashild"
assert package["dependencies"]["next"] == "16.4.6"
assert package["dependencies"]["@dashild/core"] == "0.1.0-alpha.15"
assert package["devDependencies"]["@dashild/cli"] == "0.1.0-alpha.15"
assert package["devDependencies"]["prisma"] == "7.10.1"
assert (project / "pnpm-lock.yaml").is_file()
PYCODE

  (cd "$project" && pnpm exec dashild make:resource Customer)
  (cd "$project" && pnpm exec dashild doctor --json) > "$tmp/dashild-doctor.json"
  python3 - "$tmp/dashild-doctor.json" <<'PYCODE'
import json
import sys
report = json.load(open(sys.argv[1]))
assert report["ok"] is True, report
assert report["errors"] == 0 and report["warnings"] == 0, report
assert report["resources"][0]["model"] == "Customer", report
PYCODE

  "$porto" --path "$project" integrate dashild --yes > "$tmp/dashild-noop.txt"
  grep -q "Dashild integration verified" "$tmp/dashild-noop.txt"
  echo "Next.js Dashild real integration passed."
}

run_"$suite"
