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
