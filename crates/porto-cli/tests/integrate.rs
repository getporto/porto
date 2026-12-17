use std::{
    fs,
    path::{Path, PathBuf},
    process::{Command, Output},
    sync::atomic::{AtomicU64, Ordering},
};

const STARTER_CONFIG: &str = "// @ts-check\nimport { defineConfig } from 'astro/config';\n\n// https://astro.build/config\nexport default defineConfig({});\n";

struct Project(PathBuf);

impl Project {
    fn new() -> Self {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let project = loop {
            let path = std::env::temp_dir().join(format!(
                "porto-integrate-{}-{}",
                std::process::id(),
                NEXT.fetch_add(1, Ordering::Relaxed)
            ));
            match fs::create_dir(&path) {
                Ok(()) => break Self(path),
                Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => continue,
                Err(error) => panic!("could not create fixture: {error}"),
            }
        };
        project.write(
            "package.json",
            r#"{"packageManager":"pnpm@10","dependencies":{"astro":"^5.2.0"}}"#,
        );
        project.write("astro.config.mjs", STARTER_CONFIG);
        project.write("src/pages/index.astro", "<h1>Hello</h1>\n");
        project
    }

    fn write(&self, path: &str, content: &str) {
        let file = self.0.join(path);
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::write(file, content).unwrap();
    }

    fn run(&self, args: &[&str]) -> Output {
        Command::new(env!("CARGO_BIN_EXE_porto"))
            .arg("--path")
            .arg(&self.0)
            .arg("integrate")
            .args(args)
            .env("PATH", "")
            .output()
            .unwrap()
    }

    fn dry_run(&self) -> Output {
        self.run(&["tailwindcss", "--dry-run"])
    }
}

impl Drop for Project {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn snapshot(root: &Path) -> Vec<(PathBuf, Option<Vec<u8>>)> {
    fn capture(root: &Path, path: &Path, items: &mut Vec<(PathBuf, Option<Vec<u8>>)>) {
        for entry in fs::read_dir(path).unwrap() {
            let entry = entry.unwrap();
            let path = entry.path();
            let directory = entry.file_type().unwrap().is_dir();
            items.push((
                path.strip_prefix(root).unwrap().to_path_buf(),
                (!directory).then(|| fs::read(&path).unwrap()),
            ));
            if directory {
                capture(root, &path, items);
            }
        }
    }
    let mut items = Vec::new();
    capture(root, root, &mut items);
    items.sort();
    items
}

fn laravel_fixture(installed: bool) -> Project {
    let project = Project::new();
    project.write("artisan", "<?php\n");
    project.write("bootstrap/app.php", "<?php\n");
    project.write("vendor/autoload.php", "<?php\n");
    if installed {
        project.write(
            "composer.json",
            r#"{"require":{"php":"^8.3","laravel/framework":"^13.0","filament/filament":"^5.0"}}"#,
        );
        project.write("composer.lock", r#"{"packages":[{"name":"laravel/framework","version":"v13.48.0"},{"name":"filament/filament","version":"v5.0.0"}]}"#);
        project.write(
            "bootstrap/providers.php",
            "<?php\nreturn [\n    App\\Providers\\Filament\\AdminPanelProvider::class,\n];\n",
        );
        project.write("app/Providers/Filament/AdminPanelProvider.php", "<?php\n");
    } else {
        project.write(
            "composer.json",
            r#"{"require":{"php":"^8.3","laravel/framework":"^13.0"}}"#,
        );
        project.write(
            "composer.lock",
            r#"{"packages":[{"name":"laravel/framework","version":"v13.48.0"}]}"#,
        );
        project.write("bootstrap/providers.php", "<?php\nreturn [];\n");
    }
    project
}

#[test]
fn previews_filament_install_and_separates_artisan_approvals() {
    let project = laravel_fixture(false);
    let before = snapshot(&project.0);
    let preview = project.run(&["filament/filament", "--dry-run"]);
    assert!(preview.status.success(), "{preview:?}");
    let text = String::from_utf8_lossy(&preview.stdout);
    for expected in [
        "Laravel PHP (composer.lock: v13.48.0",
        "composer require filament/filament:^5.0 --no-interaction --no-scripts --no-plugins",
        "First run: php artisan package:discover --no-interaction",
        "Optional (approval required): php artisan filament:install --panels --no-interaction",
        "Optional (approval required): php artisan migrate --no-interaction",
        "Optional (approval required): php artisan make:filament-user --panel=admin",
    ] {
        assert!(text.contains(expected), "{text}");
    }
    assert_eq!(snapshot(&project.0), before);
}

#[test]
fn yes_does_not_authorize_database_operations_or_overwrite_a_panel() {
    let project = laravel_fixture(true);
    let before = snapshot(&project.0);
    let result = project.run(&["filament", "--yes", "--install-panel"]);
    assert!(result.status.success(), "{result:?}");
    assert!(String::from_utf8_lossy(&result.stdout).contains("No panel installer pending"));
    let missing_credentials = project.run(&["filament", "--yes", "--create-user"]);
    assert!(!missing_credentials.status.success());
    assert!(String::from_utf8_lossy(&missing_credentials.stderr).contains("--password-stdin"));
    assert_eq!(snapshot(&project.0), before);
}

#[test]
fn applying_filament_rejects_stale_database_inputs() {
    use porto_core::integration::ArtisanStep;

    let project = laravel_fixture(true);
    project.write(".env", "DB_CONNECTION=sqlite\nDB_DATABASE=first.sqlite\n");
    let plan = porto_recipes::plan(&project.0, "filament").unwrap();
    project.write(".env", "DB_CONNECTION=sqlite\nDB_DATABASE=second.sqlite\n");
    let error =
        porto_recipes::filament_laravel::apply(&plan, &[ArtisanStep::Migrate], None).unwrap_err();
    assert!(error.contains("changed after preview"), "{error}");
}

#[test]
fn previews_install_config_stylesheet_and_entry_without_modifying_project() {
    let project = Project::new();
    let before = snapshot(&project.0);
    let output = project.dry_run();
    assert!(output.status.success(), "{output:?}");
    let text = String::from_utf8_lossy(&output.stdout);
    for expected in [
        "tailwindcss/astro@0.2.0 (built-in)",
        "Astro (package.json: ^5.2.0)",
        "pnpm add tailwindcss@^4 @tailwindcss/vite@^4",
        "Edit astro.config.mjs",
        "vite: { plugins: [tailwindcss()] },",
        "Create src/styles/global.css",
        r#"@import "tailwindcss";"#,
        "Edit src/pages/index.astro",
        "import '../styles/global.css';",
        "Verification (planned, not run)",
    ] {
        assert!(text.contains(expected), "missing {expected:?} in {text}");
    }
    assert_eq!(snapshot(&project.0), before);
    assert_eq!(project.dry_run().stdout, output.stdout);
}

#[test]
fn accepts_existing_wiring_and_compatible_dependencies_as_noop() {
    let project = Project::new();
    project.write("package.json", r#"{"packageManager":"pnpm@10","dependencies":{"astro":"5.3.0","tailwindcss":"^4.1.0","@tailwindcss/vite":"4.1.0"}}"#);
    project.write("astro.config.mjs", "// @ts-check\nimport { defineConfig } from 'astro/config';\nimport tailwindcss from '@tailwindcss/vite';\n\n// https://astro.build/config\nexport default defineConfig({\n  vite: { plugins: [tailwindcss()] },\n});\n");
    project.write("src/styles/global.css", "@import \"tailwindcss\";\n");
    project.write(
        "src/layouts/Layout.astro",
        "---\r\nimport '../styles/global.css';\r\n---\r\n<slot />\r\n",
    );
    let output = project.dry_run();
    assert!(output.status.success(), "{output:?}");
    let text = String::from_utf8_lossy(&output.stdout);
    assert!(text.contains("No changes needed"));
    assert!(text.contains("Check src/layouts/Layout.astro"));
}

#[test]
fn supports_astro_5_6_and_7_manifest_requirements() {
    for version in ["5.18.2", "^6.4.8", "^7.5.2"] {
        let project = Project::new();
        project.write(
            "package.json",
            &format!(r#"{{"packageManager":"npm@10","dependencies":{{"astro":"{version}"}}}}"#),
        );
        let output = project.dry_run();
        assert!(output.status.success(), "{version}: {output:?}");
        assert!(
            String::from_utf8_lossy(&output.stdout)
                .contains("npm install tailwindcss@^4 @tailwindcss/vite@^4")
        );
    }
}

#[test]
fn blocks_ambiguous_or_unsupported_inputs_without_showing_an_applicable_plan() {
    for (path, content, expected) in [
        (
            "yarn.lock",
            "",
            "Cannot choose a JavaScript package manager",
        ),
        (
            "astro.config.mjs",
            "export default customConfig();",
            "Unsupported edits in astro.config.mjs",
        ),
        ("src/styles/global.css", "body {}", "Conflicting stylesheet"),
        (
            "src/pages/index.astro",
            "---\nconst custom = true;\n---\n<h1>Hello</h1>\n",
            "Unsupported frontmatter",
        ),
        (
            "package.json",
            r#"{"dependencies":{"astro":"^8.0.0"}}"#,
            "does not support the declared Astro version",
        ),
    ] {
        let project = Project::new();
        project.write(path, content);
        let before = snapshot(&project.0);
        let output = project.dry_run();
        assert!(!output.status.success(), "{output:?}");
        assert!(output.stdout.is_empty(), "{output:?}");
        assert!(
            String::from_utf8_lossy(&output.stderr).contains(expected),
            "{output:?}"
        );
        assert_eq!(snapshot(&project.0), before);
    }
}

#[test]
fn requires_terminal_approval_and_rejects_unknown_recipe() {
    let project = Project::new();
    let no_flag = project.run(&["tailwindcss"]);
    assert!(!no_flag.status.success());
    assert!(String::from_utf8_lossy(&no_flag.stderr).contains("requires an interactive terminal"));
    let unknown = project.run(&["prisma", "--dry-run"]);
    assert!(!unknown.status.success());
    assert!(String::from_utf8_lossy(&unknown.stderr).contains("No built-in integration recipe"));
}

#[test]
fn applying_approved_files_preserves_page_body_and_verifies_a_noop_repeat() {
    let project = Project::new();
    project.write(
        "package.json",
        r#"{"packageManager":"npm@10","dependencies":{"astro":"5.18.2","tailwindcss":"^4","@tailwindcss/vite":"^4"}}"#,
    );
    let plan = porto_recipes::plan(&project.0, "tailwindcss").unwrap();
    let changed = porto_recipes::apply(&plan).unwrap();
    assert_eq!(
        changed,
        [
            "astro.config.mjs",
            "src/styles/global.css",
            "src/pages/index.astro"
        ]
    );
    assert_eq!(
        fs::read_to_string(project.0.join("src/pages/index.astro")).unwrap(),
        "---\nimport '../styles/global.css';\n---\n<h1>Hello</h1>\n"
    );
    let after = snapshot(&project.0);
    let updated = porto_recipes::plan(&project.0, "tailwindcss").unwrap();
    assert!(porto_recipes::apply(&updated).unwrap().is_empty());
    assert_eq!(snapshot(&project.0), after);
}

#[test]
fn applying_a_stale_plan_refuses_even_if_the_file_prefix_is_unchanged() {
    let project = Project::new();
    let plan = porto_recipes::plan(&project.0, "tailwindcss").unwrap();
    project.write("src/pages/index.astro", "<h1>Edited after preview</h1>\n");
    let before = snapshot(&project.0);
    let error = porto_recipes::apply(&plan).unwrap_err();
    assert!(error.contains("changed after preview"), "{error}");
    assert_eq!(snapshot(&project.0), before);
}

#[cfg(unix)]
#[test]
fn refuses_symlinked_parent_directories() {
    use std::os::unix::fs::symlink;

    let project = Project::new();
    let outside = Project::new();
    symlink(outside.0.join("src"), project.0.join("src/styles")).unwrap();
    let output = project.dry_run();
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("symlink or reparse point"));
    assert!(!outside.0.join("src/global.css").exists());
}

fn next_fixture() -> Project {
    let project = Project::new();
    let _ = fs::remove_file(project.0.join("astro.config.mjs"));
    let _ = fs::remove_file(project.0.join("src/pages/index.astro"));
    project.write(
        "package.json",
        r#"{
  "packageManager": "pnpm@10",
  "dependencies": {
    "next": "^16.4.6",
    "react": "^19.0.0",
    "react-dom": "^19.0.0",
    "@prisma/client": "^7.10.0"
  },
  "devDependencies": {
    "prisma": "^7.10.0",
    "typescript": "^5.0.0"
  }
}"#,
    );
    project.write("pnpm-lock.yaml", "lockfileVersion: '9.0'\n");
    project.write(
        "prisma/schema.prisma",
        "datasource db {\n  provider = \"postgresql\"\n}\n\ngenerator client {\n  provider = \"prisma-client\"\n  output   = \"../src/generated/prisma\"\n}\n\nmodel Customer {\n  id    String @id @default(uuid())\n  email String @unique\n}\n",
    );
    project.write(
        "prisma.config.ts",
        "import \"dotenv/config\";\nimport { defineConfig, env } from \"prisma/config\";\nexport default defineConfig({\n  schema: \"prisma/schema.prisma\",\n  datasource: { url: process.env.DIRECT_URL || env(\"DATABASE_URL\") },\n});\n",
    );
    project.write(
        "src/lib/prisma.ts",
        "import { PrismaClient } from \"../generated/prisma/client\";\nexport const prisma = new PrismaClient();\n",
    );
    project.write(
        "src/app/layout.tsx",
        "import \"./globals.css\";\nexport default function RootLayout({ children }: { children: React.ReactNode }) { return <html><body>{children}</body></html>; }\n",
    );
    project.write(
        "src/app/page.tsx",
        "export default function Home() { return <main>Home</main>; }\n",
    );
    project.write("src/app/globals.css", "body { margin: 0; }\n");
    project.write(
        ".env.example",
        "DATABASE_URL=\"postgresql://user:password@localhost:5432/app\"\n",
    );
    project
}

#[test]
fn previews_dashild_app_router_detection_and_plan_without_writes() {
    let project = next_fixture();
    let before = snapshot(&project.0);
    let detect = Command::new(env!("CARGO_BIN_EXE_porto"))
        .arg("--path")
        .arg(&project.0)
        .arg("detect")
        .output()
        .unwrap();
    assert!(detect.status.success(), "{detect:?}");
    let detect_text = String::from_utf8_lossy(&detect.stdout);
    assert!(
        detect_text.contains("Framework: Next.js (App Router)"),
        "{detect_text}"
    );
    assert!(detect_text.contains("pnpm"), "{detect_text}");

    let output = project.run(&["dashild", "--dry-run"]);
    assert!(output.status.success(), "{output:?}");
    let text = String::from_utf8_lossy(&output.stdout);
    for expected in [
        "dashild/nextjs-app-router@0.1.0 (built-in)",
        "Framework: Next.js App Router (package.json: next ^16.4.6; app: src/app)",
        "pnpm add --save-exact @dashild/core@0.1.0-alpha.15 @dashild/admin@0.1.0-alpha.15 @dashild/prisma@0.1.0-alpha.15",
        "pnpm add --save-exact --save-dev @dashild/cli@0.1.0-alpha.15",
        "Append to prisma/schema.prisma",
        "generator dashild {",
        "pnpm exec prisma generate",
        "pnpm exec dashild init --auth none --path /admin --yes",
        "src/app/admin/[[...dashild]]/page.tsx",
        "src/lib/safe-redirect.ts",
        "Optional (approval required): pnpm exec prisma migrate deploy",
        "Check generated Dashild metadata at src/generated/dashild/dashild-metadata.json",
        "Run Dashild doctor diagnostics",
        "Database migrations and user bootstrap are separate",
    ] {
        assert!(text.contains(expected), "missing {expected:?} in {text}");
    }
    assert_eq!(snapshot(&project.0), before);
    assert_eq!(project.run(&["dashild", "--dry-run"]).stdout, output.stdout);
}

#[test]
fn distinguishes_incompatible_nextjs_projects_and_reports_collisions() {
    // Pages Router only is detected as incompatible.
    let pages = next_fixture();
    fs::remove_dir_all(pages.0.join("src/app")).unwrap();
    pages.write(
        "src/pages/index.tsx",
        "export default function Home() { return null; }\n",
    );
    let before = snapshot(&pages.0);
    let output = pages.run(&["dashild", "--dry-run"]);
    assert!(!output.status.success(), "{output:?}");
    assert!(output.stdout.is_empty());
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("Pages Router"), "{stderr}");
    assert_eq!(snapshot(&pages.0), before);

    // Non-pnpm projects are incompatible with the Dashild command runner.
    let npm = next_fixture();
    npm.write(
        "package.json",
        r#"{"packageManager":"npm@10","dependencies":{"next":"^16.4.6","@prisma/client":"^7.10.0"},"devDependencies":{"prisma":"^7.10.0"}}"#,
    );
    fs::remove_file(npm.0.join("pnpm-lock.yaml")).unwrap();
    let output = npm.run(&["dashild", "--dry-run"]);
    assert!(!output.status.success(), "{output:?}");
    assert!(String::from_utf8_lossy(&output.stderr).contains("require pnpm"));

    // Existing panel, auth, and Prisma outputs fail closed as collisions.
    for (path, content, recipe, expected) in [
        (
            "src/dashild/panel.ts",
            "export const customPanel = true;\n",
            "dashild",
            "panel.ts",
        ),
        (
            "src/lib/auth.ts",
            "export const customAuth = true;\n",
            "dashild-auth",
            "auth.ts",
        ),
        (
            "src/app/admin/page.tsx",
            "export default function Page() { return null; }\n",
            "dashild",
            "route /admin is unavailable",
        ),
        (
            "prisma/schema.prisma",
            "datasource db {\n  provider = \"postgresql\"\n}\ngenerator client {\n  provider = \"prisma-client\"\n}\ngenerator dashild {\n  provider = \"other\"\n  output = \"./x\"\n}\n",
            "dashild",
            "Conflict in prisma/schema.prisma",
        ),
        (
            "prisma/schema.prisma",
            "datasource db {\n  provider = \"postgresql\"\n}\ngenerator client {\n  provider = \"prisma-client\"\n}\nmodel User {\n  id String @id\n}\n",
            "dashild-auth",
            "existing auth models",
        ),
    ] {
        let project = next_fixture();
        project.write(path, content);
        let before = snapshot(&project.0);
        let output = project.run(&[recipe, "--dry-run"]);
        assert!(!output.status.success(), "{path}: {output:?}");
        assert!(
            String::from_utf8_lossy(&output.stderr).contains(expected),
            "{path}: {output:?}"
        );
        assert_eq!(snapshot(&project.0), before);
    }
}

#[test]
fn previews_and_applies_nextjs_tailwind_preserving_existing_styles() {
    let project = next_fixture();
    let before = snapshot(&project.0);
    let output = project.run(&["tailwindcss", "--dry-run"]);
    assert!(output.status.success(), "{output:?}");
    let text = String::from_utf8_lossy(&output.stdout);
    for expected in [
        "tailwindcss/nextjs-app-router@0.1.0 (built-in)",
        "pnpm add tailwindcss@^4 @tailwindcss/postcss@^4",
        "Create postcss.config.mjs",
        "Edit src/app/globals.css",
        "@import \"tailwindcss\";",
    ] {
        assert!(text.contains(expected), "missing {expected:?} in {text}");
    }
    assert_eq!(snapshot(&project.0), before);

    let conflict = next_fixture();
    conflict.write("postcss.config.mjs", "export default customPostcss();\n");
    let before_conflict = snapshot(&conflict.0);
    let output = conflict.run(&["tailwindcss", "--dry-run"]);
    assert!(!output.status.success(), "{output:?}");
    assert!(String::from_utf8_lossy(&output.stderr).contains("Conflicting PostCSS"));
    assert_eq!(snapshot(&conflict.0), before_conflict);

    // Apply only file edits by declaring compatible dependencies already.
    let apply_project = next_fixture();
    apply_project.write(
        "package.json",
        r#"{"packageManager":"pnpm@10","dependencies":{"next":"^16.4.6","tailwindcss":"^4.1.0","@tailwindcss/postcss":"4.1.0"}}"#,
    );
    let plan = porto_recipes::plan(&apply_project.0, "tailwindcss").unwrap();
    let changed = porto_recipes::apply(&plan).unwrap();
    assert_eq!(changed, ["postcss.config.mjs", "src/app/globals.css"]);
    assert!(
        fs::read_to_string(apply_project.0.join("src/app/globals.css"))
            .unwrap()
            .starts_with("@import \"tailwindcss\";\nbody { margin: 0; }\n")
    );
    let after = snapshot(&apply_project.0);
    let updated = porto_recipes::plan(&apply_project.0, "tailwindcss").unwrap();
    assert!(porto_recipes::apply(&updated).unwrap().is_empty());
    assert_eq!(snapshot(&apply_project.0), after);
}

#[test]
fn dashild_requires_separate_migration_approval_and_handles_complete_state() {
    let project = next_fixture();
    // Create the files a completed Dashild integration would leave behind.
    for (path, content) in [
        (
            "src/dashild/panel.ts",
            "// dashild:generated 0.1.0-alpha.15\nexport const panel = {};\n",
        ),
        (
            "src/dashild/policies.ts",
            "// dashild:generated 0.1.0-alpha.15\nexport const policies = {};\n",
        ),
        (
            "src/dashild/actions/index.ts",
            "// dashild:generated 0.1.0-alpha.15\nexport const resourceActions = {};\n",
        ),
        (
            "src/dashild/icons.tsx",
            "// dashild:generated 0.1.0-alpha.15\nexport const icons = {};\n",
        ),
        (
            "src/dashild/runtime.ts",
            "// dashild:generated 0.1.0-alpha.15\nexport const runtime = {};\n",
        ),
        (
            "src/dashild/server.ts",
            "// dashild:generated 0.1.0-alpha.15\nexport const server = {};\n",
        ),
        (
            "src/dashild/registry.tsx",
            "// dashild:generated 0.1.0-alpha.15\nexport const registry = {};\n",
        ),
        (
            "src/lib/safe-redirect.ts",
            "export function safeRedirectPath() { return \"/admin\"; }\n",
        ),
        (
            "src/app/admin/[[...dashild]]/page.tsx",
            "// dashild:generated 0.1.0-alpha.15\nexport default function Page() { return null; }\n",
        ),
        (
            "src/generated/dashild/dashild-metadata.json",
            "{\"formatVersion\":1,\"models\":[{\"name\":\"Customer\"}],\"enums\":[]}\n",
        ),
    ] {
        project.write(path, content);
    }
    project.write(
        "prisma/schema.prisma",
        "datasource db {\n  provider = \"postgresql\"\n}\ngenerator client {\n  provider = \"prisma-client\"\n  output = \"../src/generated/prisma\"\n}\ngenerator dashild {\n  provider = \"dashild-prisma-generator\"\n  output = \"../src/generated/dashild\"\n}\nmodel Customer {\n  id String @id\n}\n",
    );
    project.write(
        "package.json",
        r#"{"packageManager":"pnpm@10","dependencies":{"next":"^16.4.6","@dashild/core":"0.1.0-alpha.15","@dashild/admin":"0.1.0-alpha.15","@dashild/prisma":"0.1.0-alpha.15","@prisma/client":"^7.10.0"},"devDependencies":{"@dashild/cli":"0.1.0-alpha.15","prisma":"^7.10.0"}}"#,
    );
    let before = snapshot(&project.0);
    let migrate_only = project.run(&["dashild", "--migrate"]);
    assert!(!migrate_only.status.success(), "{migrate_only:?}");
    assert!(
        String::from_utf8_lossy(&migrate_only.stderr).contains("requires an interactive terminal")
    );
    assert_eq!(snapshot(&project.0), before);
    let already_done = project.run(&["dashild", "--yes"]);
    assert!(already_done.status.success(), "{already_done:?}");
    assert_eq!(snapshot(&project.0), before);
}

#[test]
fn applies_and_chains_astro_integration_recipes() {
    let project = Project::new();
    project.write(
        "package.json",
        r#"{"packageManager":"pnpm@10","dependencies":{"astro":"^7.5.2","@astrojs/react":"^7.1","react":"^19.0","react-dom":"^19.0","@astrojs/vue":"^7.1","vue":"^3.5","tailwindcss":"^4","@tailwindcss/vite":"^4"}}"#,
    );
    let react = porto_recipes::plan(&project.0, "react").unwrap();
    assert_eq!(porto_recipes::apply(&react).unwrap(), ["astro.config.mjs"]);
    let vue = porto_recipes::plan(&project.0, "vue").unwrap();
    assert_eq!(porto_recipes::apply(&vue).unwrap(), ["astro.config.mjs"]);
    let tailwind = porto_recipes::plan(&project.0, "tailwindcss").unwrap();
    porto_recipes::apply(&tailwind).unwrap();
    let config = fs::read_to_string(project.0.join("astro.config.mjs")).unwrap();
    assert_eq!(
        config,
        "// @ts-check\nimport { defineConfig } from 'astro/config';\nimport react from '@astrojs/react';\nimport vue from '@astrojs/vue';\nimport tailwindcss from '@tailwindcss/vite';\n\n// https://astro.build/config\nexport default defineConfig({\n  vite: { plugins: [tailwindcss()] },\n  integrations: [react(), vue()],\n});\n"
    );
    let noop = porto_recipes::plan(&project.0, "react").unwrap();
    assert!(porto_recipes::apply(&noop).unwrap().is_empty());
}

#[test]
fn previews_dev_dependency_recipes_for_laravel() {
    let project = laravel_fixture(false);
    let before = snapshot(&project.0);
    let output = project.run(&["pint", "--dry-run"]);
    assert!(output.status.success(), "{output:?}");
    let text = String::from_utf8_lossy(&output.stdout);
    assert!(text.contains("pint/laravel-php@0.1.0 (built-in)"), "{text}");
    assert!(
        text.contains(
            "composer require --dev laravel/pint:^1.33 --no-interaction --no-scripts --no-plugins"
        ),
        "{text}"
    );
    assert_eq!(snapshot(&project.0), before);
}

#[test]
fn previews_dependency_recipes_for_express_rust_and_go_frameworks() {
    // Express middleware recipe selects by declared framework.
    let express = Project::new();
    let _ = fs::remove_file(express.0.join("astro.config.mjs"));
    let _ = fs::remove_file(express.0.join("src/pages/index.astro"));
    express.write(
        "package.json",
        r#"{"packageManager":"pnpm@10","dependencies":{"express":"^5.0.0"}}"#,
    );
    let before = snapshot(&express.0);
    let output = express.run(&["cors", "--dry-run"]);
    assert!(output.status.success(), "{output:?}");
    let text = String::from_utf8_lossy(&output.stdout);
    assert!(text.contains("cors/express@0.1.0 (built-in)"), "{text}");
    assert!(text.contains("Framework: Express"), "{text}");
    assert!(text.contains("pnpm add cors@^2.8"), "{text}");
    assert_eq!(snapshot(&express.0), before);

    // Rust crate recipe selects the matching framework variant.
    let rust = Project::new();
    for path in ["package.json", "astro.config.mjs", "src/pages/index.astro"] {
        let _ = fs::remove_file(rust.0.join(path));
    }
    rust.write(
        "Cargo.toml",
        "[package]\nname = \"fixture\"\nversion = \"0.1.0\"\nedition = \"2024\"\n\n[dependencies]\naxum = \"0.8\"\n",
    );
    let before = snapshot(&rust.0);
    let output = rust.run(&["serde", "--dry-run"]);
    assert!(output.status.success(), "{output:?}");
    let text = String::from_utf8_lossy(&output.stdout);
    assert!(text.contains("serde/axum@0.1.0 (built-in)"), "{text}");
    assert!(text.contains("Framework: Axum"), "{text}");
    assert!(text.contains("cargo add serde@^1.0"), "{text}");
    assert_eq!(snapshot(&rust.0), before);

    // Go module recipe selects the matching Go framework variant.
    let go = Project::new();
    for path in ["package.json", "astro.config.mjs", "src/pages/index.astro"] {
        let _ = fs::remove_file(go.0.join(path));
    }
    go.write(
        "go.mod",
        "module example.test/app\n\ngo 1.27\n\nrequire github.com/gin-gonic/gin v1.12.0\n",
    );
    let before = snapshot(&go.0);
    let output = go.run(&["github.com/google/uuid", "--dry-run"]);
    assert!(output.status.success(), "{output:?}");
    let text = String::from_utf8_lossy(&output.stdout);
    assert!(text.contains("uuid/gin@0.1.0 (built-in)"), "{text}");
    assert!(text.contains("Framework: Gin"), "{text}");
    assert!(
        text.contains("go get github.com/google/uuid@v1.6.0"),
        "{text}"
    );
    assert_eq!(snapshot(&go.0), before);

    // Incompatible framework versions fail closed without an applicable plan.
    let incompatible = Project::new();
    for path in ["package.json", "astro.config.mjs", "src/pages/index.astro"] {
        let _ = fs::remove_file(incompatible.0.join(path));
    }
    incompatible.write(
        "Cargo.toml",
        "[package]\nname = \"fixture\"\nversion = \"0.1.0\"\nedition = \"2024\"\n\n[dependencies]\naxum = \"0.7\"\n",
    );
    let before = snapshot(&incompatible.0);
    let output = incompatible.run(&["serde", "--dry-run"]);
    assert!(!output.status.success(), "{output:?}");
    assert!(String::from_utf8_lossy(&output.stderr).contains("does not support"));
    assert_eq!(snapshot(&incompatible.0), before);
}
