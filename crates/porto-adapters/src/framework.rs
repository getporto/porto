use std::{collections::BTreeMap, fs, path::Path};

use porto_core::Framework;
use serde_json::{Map, Value};

const APP_ROUTE_STEMS: [&str; 9] = [
    "page",
    "layout",
    "route",
    "not-found",
    "error",
    "global-error",
    "loading",
    "template",
    "default",
];

const RUST_FRAMEWORKS: [(&str, &str, &str); 5] = [
    ("axum", "axum", "Axum"),
    ("actix-web", "actix_web", "Actix Web"),
    ("rocket", "rocket", "Rocket"),
    ("warp", "warp", "Warp"),
    ("poem", "poem", "Poem"),
];

const GO_FRAMEWORKS: [(&str, &str, &str); 5] = [
    ("github.com/gin-gonic/gin", "gin", "Gin"),
    ("github.com/labstack/echo/v4", "echo", "Echo"),
    ("github.com/gofiber/fiber/v3", "fiber", "Fiber"),
    ("github.com/go-chi/chi/v5", "chi", "Chi"),
    ("github.com/gorilla/mux", "gorilla_mux", "Gorilla Mux"),
];

/// Detect frameworks from the selected directory and its parsed package.json.
/// This is read-only and never evaluates project code.
pub(crate) fn detect(root: &Path, manifest: &Map<String, Value>) -> Vec<Framework> {
    let mut frameworks = Vec::new();
    if let Some(version) = manifest_dependency(manifest, "next") {
        let app = app_router_evidence(root);
        let pages = pages_directory_evidence(root);
        let mut evidence = vec![format!("package.json: next {version}")];
        if let Some(directory) = app {
            evidence.push(format!("app:{directory}"));
        }
        if let Some(directory) = pages {
            evidence.push(format!("pages:{directory}"));
        }
        let (router, warning) = match (app, pages) {
            (Some(_), _) => (Some("app"), None),
            (None, Some(_)) => (
                Some("pages"),
                Some(
                    "Next.js Pages Router detected; App Router integrations require app/ or src/app/ with route files."
                        .to_owned(),
                ),
            ),
            (None, None) => (
                None,
                Some(
                    "Next.js was declared in package.json, but no App Router directory with route files was found under app/ or src/app/."
                        .to_owned(),
                ),
            ),
        };
        frameworks.push(Framework {
            id: "nextjs",
            name: "Next.js",
            router,
            version: Some(version),
            evidence,
            warning,
        });
    }
    for (package, id, name) in [
        ("astro", "astro", "Astro"),
        ("express", "express", "Express"),
        ("@nestjs/core", "nestjs", "NestJS"),
        ("fastify", "fastify", "Fastify"),
    ] {
        if let Some(version) = manifest_dependency(manifest, package) {
            let evidence = format!("package.json: {package} {version}");
            frameworks.push(Framework {
                id,
                name,
                router: None,
                version: Some(version),
                evidence: vec![evidence],
                warning: None,
            });
        }
    }
    frameworks
}

pub(crate) fn detect_rust(root: &Path) -> Vec<Framework> {
    let Ok(contents) = fs::read_to_string(root.join("Cargo.toml")) else {
        return Vec::new();
    };
    let Ok(manifest) = contents.parse::<toml::Value>() else {
        return Vec::new();
    };
    let mut frameworks = Vec::new();
    for (crate_name, id, name) in RUST_FRAMEWORKS {
        if let Some(version) = cargo_dependency_version(&manifest, crate_name) {
            let warning = version.is_none().then(|| {
                format!("Cannot determine declared version for {crate_name} in Cargo.toml.")
            });
            let evidence = match &version {
                Some(version) => format!("Cargo.toml: {crate_name} {version}"),
                None => format!("Cargo.toml: {crate_name}"),
            };
            frameworks.push(Framework {
                id,
                name,
                router: None,
                version,
                evidence: vec![evidence],
                warning,
            });
        }
    }
    frameworks
}

pub(crate) fn detect_go(root: &Path) -> Vec<Framework> {
    let Ok(contents) = fs::read_to_string(root.join("go.mod")) else {
        return Vec::new();
    };
    let requires = go_mod_requires(&contents);
    let mut frameworks = Vec::new();
    for (module, id, name) in GO_FRAMEWORKS {
        if let Some(version) = requires.get(module) {
            let stable = version.strip_prefix('v').unwrap_or(version).to_owned();
            frameworks.push(Framework {
                id,
                name,
                router: None,
                version: Some(stable),
                evidence: vec![format!("go.mod: {module} {version}")],
                warning: None,
            });
        }
    }
    frameworks
}

fn cargo_dependency_version(manifest: &toml::Value, name: &str) -> Option<Option<String>> {
    for table_name in ["dependencies", "dev-dependencies", "build-dependencies"] {
        let Some(dependencies) = manifest.get(table_name).and_then(toml::Value::as_table) else {
            continue;
        };
        let Some(dependency) = dependencies.get(name) else {
            continue;
        };
        return Some(match dependency {
            toml::Value::String(version) => Some(version.clone()),
            toml::Value::Table(table) => table
                .get("version")
                .and_then(toml::Value::as_str)
                .map(str::to_owned),
            _ => None,
        });
    }
    None
}

pub(crate) fn go_mod_requires(contents: &str) -> BTreeMap<String, String> {
    let mut requires = BTreeMap::new();
    let mut in_block = false;
    for raw_line in contents.lines() {
        let line = raw_line.split("//").next().unwrap_or("").trim();
        if line.is_empty() {
            continue;
        }
        if in_block {
            if line == ")" {
                in_block = false;
                continue;
            }
            if let Some((module, version)) = go_require_entry(line) {
                requires.insert(module.to_owned(), version.to_owned());
            }
            continue;
        }
        if line == "require (" {
            in_block = true;
            continue;
        }
        if let Some(rest) = line.strip_prefix("require ") {
            let rest = rest.trim();
            if rest == "(" {
                in_block = true;
            } else if let Some((module, version)) = go_require_entry(rest) {
                requires.insert(module.to_owned(), version.to_owned());
            }
        }
    }
    requires
}

fn go_require_entry(line: &str) -> Option<(&str, &str)> {
    let mut parts = line.split_whitespace();
    let module = parts.next()?;
    let version = parts.next()?;
    version.starts_with('v').then_some((module, version))
}

fn manifest_dependency(manifest: &Map<String, Value>, name: &str) -> Option<String> {
    ["dependencies", "devDependencies"]
        .into_iter()
        .find_map(|section| manifest.get(section)?.as_object()?.get(name)?.as_str())
        .map(str::to_owned)
}

fn app_router_evidence(root: &Path) -> Option<&'static str> {
    for candidate in ["src/app", "app"] {
        let directory = root.join(candidate);
        if directory.is_dir() && has_app_route_file(&directory, 0) {
            return Some(candidate);
        }
    }
    None
}

fn pages_directory_evidence(root: &Path) -> Option<&'static str> {
    for candidate in ["src/pages", "pages"] {
        let directory = root.join(candidate);
        if directory.is_dir() && has_any_route_file(&directory, 0) {
            return Some(candidate);
        }
    }
    None
}

fn has_app_route_file(directory: &Path, depth: usize) -> bool {
    if depth > 5 {
        return false;
    }
    let Ok(entries) = fs::read_dir(directory) else {
        return false;
    };
    for entry in entries.flatten() {
        let Ok(file_type) = entry.file_type() else {
            continue;
        };
        if file_type.is_symlink() {
            continue;
        }
        let path = entry.path();
        if file_type.is_file() {
            if let Some(stem) = path.file_stem().and_then(|name| name.to_str()) {
                if APP_ROUTE_STEMS.contains(&stem) {
                    return true;
                }
            }
        } else if file_type.is_dir() && has_app_route_file(&path, depth + 1) {
            return true;
        }
    }
    false
}

fn has_any_route_file(directory: &Path, depth: usize) -> bool {
    if depth > 5 {
        return false;
    }
    let Ok(entries) = fs::read_dir(directory) else {
        return false;
    };
    for entry in entries.flatten() {
        let Ok(file_type) = entry.file_type() else {
            continue;
        };
        if file_type.is_symlink() {
            continue;
        }
        if file_type.is_file() {
            return true;
        }
        if file_type.is_dir() && has_any_route_file(&entry.path(), depth + 1) {
            return true;
        }
    }
    false
}
