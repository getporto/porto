use std::{
    fs,
    path::{Path, PathBuf},
    process::{Command, Output},
    sync::atomic::{AtomicU64, Ordering},
};

const ASTRO_RECIPE: &str = "recipes/official/tailwindcss-astro/recipe.json";

fn workspace() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

struct Project(PathBuf);

impl Project {
    fn new() -> Self {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        loop {
            let path = std::env::temp_dir().join(format!(
                "porto-recipe-test-{}-{}",
                std::process::id(),
                NEXT.fetch_add(1, Ordering::Relaxed)
            ));
            match fs::create_dir(&path) {
                Ok(()) => break Self(path),
                Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => continue,
                Err(error) => panic!("could not create fixture: {error}"),
            }
        }
    }

    fn write(&self, name: &str, content: &str) {
        let path = self.0.join(name);
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).unwrap();
        }
        fs::write(path, content).unwrap();
    }
}

impl Drop for Project {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn porto(args: &[&str], path: Option<&Path>) -> Output {
    let mut command = Command::new(env!("CARGO_BIN_EXE_porto"));
    if let Some(path) = path {
        command.arg("--path").arg(path);
    }
    command
        .args(args)
        .env("PATH", "")
        .env("PORTO_FERRY_URL", "http://127.0.0.1:1")
        .output()
        .unwrap()
}

fn astro_fixture() -> Project {
    let fixture = Project::new();
    fixture.write(
        "package.json",
        r#"{"packageManager":"pnpm@10","dependencies":{"astro":"^7.5.2"}}"#,
    );
    fixture.write(
        "astro.config.mjs",
        "import { defineConfig } from 'astro/config';\n\nexport default defineConfig({});\n",
    );
    fixture.write("src/pages/index.astro", "<h1>Hello</h1>\n");
    fixture
}

fn recipe(fixture: &Project, name: &str, content: &serde_json::Value) -> PathBuf {
    let path = fixture.0.join(name);
    fs::write(&path, serde_json::to_vec_pretty(content).unwrap()).unwrap();
    path
}

fn default_recipe() -> serde_json::Value {
    serde_json::from_str(&fs::read_to_string(workspace().join(ASTRO_RECIPE)).unwrap()).unwrap()
}

#[test]
fn validates_bundled_recipe_and_fixture_without_side_effects() {
    let recipe = workspace().join(ASTRO_RECIPE);
    let schema = porto(&["recipe", "validate", recipe.to_str().unwrap()], None);
    assert!(schema.status.success(), "{schema:?}");
    assert!(
        String::from_utf8_lossy(&schema.stdout).contains("Valid recipe: tailwindcss/astro@0.2.0")
    );

    let fixture = astro_fixture();
    let before = fs::read(fixture.0.join("package.json")).unwrap();
    let output = porto(
        &[
            "recipe",
            "validate",
            recipe.to_str().unwrap(),
            "--fixture",
            fixture.0.to_str().unwrap(),
        ],
        None,
    );
    assert!(output.status.success(), "{output:?}");
    assert!(String::from_utf8_lossy(&output.stdout).contains("pnpm add tailwindcss@^4"));
    assert!(!String::from_utf8_lossy(&output.stdout).contains('\x1b'));
    assert_eq!(fs::read(fixture.0.join("package.json")).unwrap(), before);
    assert!(!fixture.0.join("src/styles/global.css").exists());
}

#[test]
fn rejects_invalid_schema_step_duplicates_controls_and_bad_compatibility() {
    let fixture = astro_fixture();
    let valid = default_recipe();
    let mut cases = Vec::new();
    let mut unknown = valid.clone();
    unknown["operations"] = serde_json::json!([]);
    cases.push(("unknown", unknown));
    let mut duplicate = valid.clone();
    duplicate["steps"] = serde_json::json!(["install_dependencies", "install_dependencies"]);
    cases.push(("duplicate", duplicate));
    let mut controls = valid.clone();
    controls["presentation"] = serde_json::json!({"title":"Hi\u{001b}[31m", "art":[]});
    cases.push(("controls", controls));
    let mut incompatible = valid.clone();
    incompatible["compatibility"] = serde_json::json!({"min":"8.0.0", "before":"7.0.0"});
    cases.push(("range", incompatible));
    let mut stray_step = valid;
    stray_step["steps"] = serde_json::json!(["install_dependencies", "laravel_migrate"]);
    cases.push(("cross-framework", stray_step));

    for (name, candidate) in cases {
        let path = recipe(&fixture, &format!("{name}.json"), &candidate);
        let output = porto(
            &[
                "recipe",
                "validate",
                path.to_str().unwrap(),
                "--fixture",
                fixture.0.to_str().unwrap(),
            ],
            None,
        );
        assert!(!output.status.success(), "{name}: {output:?}");
        assert!(
            String::from_utf8_lossy(&output.stderr).contains("Recipe validation failed"),
            "{name}"
        );
    }
}

#[test]
fn generates_static_index_matching_catalog_and_searches_bundled_or_local_index() {
    let project = Project::new();
    let recipes = workspace().join("recipes");
    let output_path = project.0.join("index.json");
    let generated = porto(
        &[
            "recipe",
            "index",
            "--recipes-dir",
            recipes.to_str().unwrap(),
            "--output",
            output_path.to_str().unwrap(),
        ],
        None,
    );
    assert!(generated.status.success(), "{generated:?}");
    assert_eq!(
        fs::read_to_string(&output_path).unwrap(),
        fs::read_to_string(recipes.join("index.json")).unwrap()
    );

    let bundled = porto(&["search", "tailwind"], None);
    assert!(bundled.status.success(), "{bundled:?}");
    let text = String::from_utf8_lossy(&bundled.stdout);
    assert!(text.contains("tailwindcss/astro@0.2.0"));
    assert!(text.contains("source: bundled index"));
    assert!(!text.contains("()"));

    let framework = porto(&["search", "laravel"], None);
    assert!(framework.status.success());
    assert!(String::from_utf8_lossy(&framework.stdout).contains("filament/laravel-php@0.1.0"));

    let next = porto(&["search", "next"], None);
    assert!(next.status.success(), "{next:?}");
    let next_text = String::from_utf8_lossy(&next.stdout);
    assert!(
        next_text.contains("dashild/nextjs-app-router@0.1.0"),
        "{next_text}"
    );
    assert!(
        next_text.contains("tailwindcss/nextjs-app-router@0.1.0"),
        "{next_text}"
    );

    let dashild = porto(&["search", "dashild"], None);
    assert!(dashild.status.success(), "{dashild:?}");
    let dashild_text = String::from_utf8_lossy(&dashild.stdout);
    assert!(dashild_text.contains("dashild/nextjs-app-router@0.1.0"));
    assert!(dashild_text.contains("dashild-better-auth/nextjs-app-router@0.1.0"));

    let axum = porto(&["search", "axum"], None);
    assert!(axum.status.success(), "{axum:?}");
    let axum_text = String::from_utf8_lossy(&axum.stdout);
    assert!(axum_text.contains("serde/axum@0.1.0"), "{axum_text}");
    assert!(axum_text.contains("tower-http/axum@0.1.0"), "{axum_text}");
    assert_eq!(axum_text.matches("— package").count(), 20, "{axum_text}");

    let gin = porto(&["search", "gin"], None);
    assert!(gin.status.success(), "{gin:?}");
    let gin_text = String::from_utf8_lossy(&gin.stdout);
    assert!(gin_text.contains("uuid/gin@0.1.0"), "{gin_text}");
    assert_eq!(
        gin_text.matches("/gin@0.1.0 — package").count(),
        20,
        "{gin_text}"
    );

    let alias = porto(
        &[
            "search",
            "filament",
            "--index",
            output_path.to_str().unwrap(),
        ],
        None,
    );
    assert!(alias.status.success(), "{alias:?}");
    let text = String::from_utf8_lossy(&alias.stdout);
    assert!(text.contains("aliases: filament"));
    assert!(text.contains("source: local index"));

    let missing = porto(&["search", "not-a-recipe"], None);
    assert!(missing.status.success());
    assert!(String::from_utf8_lossy(&missing.stdout).contains("No recipes found"));

    fs::write(&output_path, "{\"schema\":1,\"recipes\":[{\"id\":\"x\"}]}").unwrap();
    let invalid = porto(
        &["search", "x", "--index", output_path.to_str().unwrap()],
        None,
    );
    assert!(!invalid.status.success());
}

#[test]
fn integrate_consumes_local_recipe_with_presentation_and_custom_dependencies() {
    let fixture = astro_fixture();
    let mut custom = default_recipe();
    custom["dependencies"]["is-number"] = serde_json::json!("^7.0.0");
    custom["presentation"] = serde_json::json!({
        "title": "Community Tailwind",
        "color": "cyan",
        "art": ["  *  ", " *** "]
    });
    let path = recipe(&fixture, "custom.json", &custom);
    let output = porto(
        &[
            "integrate",
            "tailwindcss",
            "--recipe",
            path.to_str().unwrap(),
            "--dry-run",
        ],
        Some(&fixture.0),
    );
    assert!(output.status.success(), "{output:?}");
    let text = String::from_utf8_lossy(&output.stdout);
    assert!(text.contains("Community Tailwind"));
    assert!(text.contains(" *** "));
    assert!(text.contains("local file"));
    assert!(text.contains("pnpm add tailwindcss@^4 @tailwindcss/vite@^4 is-number@^7.0.0"));
    assert!(!text.contains('\x1b'));
    let wrong_package = porto(
        &[
            "integrate",
            "filament",
            "--recipe",
            path.to_str().unwrap(),
            "--dry-run",
        ],
        Some(&fixture.0),
    );
    assert!(!wrong_package.status.success());
}
