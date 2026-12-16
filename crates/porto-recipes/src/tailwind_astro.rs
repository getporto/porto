use std::{
    fs::{self, File, Metadata},
    io::{self, Read},
    path::{Path, PathBuf},
};

use porto_adapters::{
    JS_LOCKFILES,
    add::{Ecosystem, Manager, targets},
};
use porto_core::integration::{IntegrationPlan, Operation, Verification};
use serde_json::Value;

use crate::recipe::{Source, Step, is_exact, satisfies};
const CONFIG: &str = "astro.config.mjs";
const STYLESHEET: &str = "src/styles/global.css";
const LAYOUT: &str = "src/layouts/Layout.astro";
const INDEX: &str = "src/pages/index.astro";
const CSS_IMPORT: &str = r#"@import "tailwindcss";"#;
const ASTRO_IMPORT: &str = "import { defineConfig } from 'astro/config';";
const VITE_IMPORT: &str = "import tailwindcss from '@tailwindcss/vite';";
const VITE_PLUGIN: &str = "vite: { plugins: [tailwindcss()] },";
const MAX_FILE_BYTES: u64 = 256 * 1024;

pub(super) fn plan(root: &Path, source: Source) -> Result<IntegrationPlan, String> {
    let recipe = &source.recipe;
    let package_json = read_project_file(root, "package.json")?
        .ok_or("Astro detection requires package.json in the selected directory.")?;
    let manifest: Value = serde_json::from_str(&package_json)
        .map_err(|_| "Cannot parse package.json as JSON.".to_owned())?;
    if !manifest.is_object() || manifest.get("workspaces").is_some() {
        return Err("The Astro recipe requires a standalone package.json; workspace roots are not supported.".into());
    }
    if project_file(root, "pnpm-workspace.yaml")?.is_some() {
        return Err("The Astro recipe does not support pnpm workspace roots.".into());
    }
    let astro =
        dependency(&manifest, "astro")?.ok_or("No Astro dependency declared in package.json.")?;
    if !recipe.compatible(astro) {
        return Err(format!(
            "Recipe {} does not support the declared Astro version {astro:?}.",
            recipe.id
        ));
    }
    if recipe.steps.contains(&Step::AstroTailwindVite)
        && dependency(&manifest, "@astrojs/tailwind")?.is_some()
    {
        return Err("Remove or migrate the legacy @astrojs/tailwind integration before planning Tailwind 4.".into());
    }

    for (path, _) in JS_LOCKFILES {
        project_file(root, path)?;
    }
    let candidates = targets(root, Some(Ecosystem::JavaScript), None)?;
    let manager = match &candidates[0].managers[..] {
        [manager] if candidates[0].warning.is_none() => *manager,
        _ => return Err(
            "Cannot choose a JavaScript package manager. Resolve packageManager and lockfile evidence before retrying."
                .into(),
        ),
    };

    let mut args = vec![manager.add_subcommand().into()];
    let mut verification = Vec::new();
    let mut exact = false;
    for (package, constraint) in recipe.dependencies_in_order() {
        match dependency(&manifest, package)? {
            None => {
                exact |= is_exact(constraint);
                args.push(format!("{package}@{constraint}"));
            }
            Some(version) if satisfies(version, constraint) => {}
            Some(_) => {
                return Err(format!(
                    "Existing dependency {package} is incompatible with {constraint} in package.json."
                ));
            }
        }
        verification.push(Verification::DependencyDeclared {
            package: package.into(),
            constraint: constraint.into(),
        });
    }

    let mut operations = Vec::new();
    if args.len() > 1 {
        if exact {
            let flag = match manager {
                Manager::Npm | Manager::Pnpm => "--save-exact",
                _ => "--exact",
            };
            args.insert(1, flag.into());
        }
        operations.push(Operation::NativeInstall {
            executable: manager.executable(),
            args,
        });
    }
    for step in &recipe.steps {
        match step {
            Step::AstroTailwindVite => {
                plan_config(root, &mut operations)?;
                verification.push(file_check(CONFIG, VITE_PLUGIN));
            }
            Step::AstroTailwindStylesheet => {
                plan_stylesheet(root, &mut operations)?;
                verification.push(file_check(STYLESHEET, CSS_IMPORT));
            }
            Step::AstroTailwindEntry => {
                let (entry, import) = plan_entry(root, &mut operations)?;
                verification.push(file_check(entry, &import));
            }
            _ => {}
        }
    }

    Ok(IntegrationPlan {
        root: root.into(),
        recipe: recipe.id.clone(),
        recipe_version: recipe.version.clone(),
        recipe_package: recipe.package.clone(),
        recipe_source: source.source,
        recipe_input: source.input,
        presentation: recipe.presentation(),
        framework: "Astro",
        framework_requirement: format!("package.json: {astro}"),
        manager: manager.executable(),
        manifest_before: package_json,
        input_fingerprints: Vec::new(),
        operations,
        verification,
    })
}

fn dependency<'a>(manifest: &'a Value, name: &str) -> Result<Option<&'a str>, String> {
    let mut requirement = None;
    for section in [
        "dependencies",
        "devDependencies",
        "optionalDependencies",
        "peerDependencies",
    ] {
        let Some(dependencies) = manifest.get(section) else {
            continue;
        };
        let dependencies = dependencies
            .as_object()
            .ok_or_else(|| format!("{section} in package.json must be an object."))?;
        if let Some(value) = dependencies.get(name) {
            if requirement.is_some() || !matches!(section, "dependencies" | "devDependencies") {
                return Err(format!(
                    "Dependency {name} has an unsupported declaration in package.json."
                ));
            }
            requirement = Some(value.as_str().ok_or_else(|| {
                format!("Dependency {name} must have a string version in package.json.")
            })?);
        }
    }
    Ok(requirement)
}

fn plan_config(root: &Path, operations: &mut Vec<Operation>) -> Result<(), String> {
    for path in [
        "astro.config.js",
        "astro.config.ts",
        "astro.config.cjs",
        "astro.config.mts",
        "astro.config.cts",
    ] {
        if project_file(root, path)?.is_some() {
            return Err(format!(
                "Unsupported Astro configuration file: {path}. Only {CONFIG} is supported."
            ));
        }
    }
    let content = read_project_file(root, CONFIG)?.ok_or_else(|| {
        format!("Missing {CONFIG}; the proof of concept requires an existing starter config.")
    })?;
    let line_ending = if content.contains("\r\n") {
        "\r\n"
    } else {
        "\n"
    };
    for (prefix, comment) in [
        ("", ""),
        ("// @ts-check\n", "// https://astro.build/config\n"),
    ] {
        let before =
            format!("{prefix}{ASTRO_IMPORT}\n\n{comment}export default defineConfig({{}});\n")
                .replace('\n', line_ending);
        let after = format!("{prefix}{ASTRO_IMPORT}\n{VITE_IMPORT}\n\n{comment}export default defineConfig({{\n  {VITE_PLUGIN}\n}});\n")
            .replace('\n', line_ending);
        if content == after {
            return Ok(());
        }
        if content == before {
            operations.push(Operation::ReplacePrefix {
                path: CONFIG,
                original: content,
                before,
                after,
            });
            return Ok(());
        }
    }
    Err(format!(
        "Unsupported edits in {CONFIG}; review the Astro Tailwind wiring manually."
    ))
}

fn plan_stylesheet(root: &Path, operations: &mut Vec<Operation>) -> Result<(), String> {
    let expected = format!("{CSS_IMPORT}\n");
    match read_project_file(root, STYLESHEET)? {
        Some(content) if content.replace("\r\n", "\n") == expected => Ok(()),
        Some(_) => Err(format!(
            "Conflicting stylesheet: {STYLESHEET} already has other content."
        )),
        None => {
            operations.push(Operation::CreateFile {
                path: STYLESHEET,
                content: expected,
            });
            Ok(())
        }
    }
}

fn plan_entry(
    root: &Path,
    operations: &mut Vec<Operation>,
) -> Result<(&'static str, String), String> {
    let (path, content) = match read_project_file(root, LAYOUT)? {
        Some(content) => (LAYOUT, content),
        None => (
            INDEX,
            read_project_file(root, INDEX)?.ok_or_else(|| {
                format!("No supported Astro entry found. Expected {LAYOUT} or {INDEX}.")
            })?,
        ),
    };
    let newline = if content.contains("\r\n") {
        "\r\n"
    } else {
        "\n"
    };
    let import = "import '../styles/global.css';".to_owned();
    let empty_prefix = format!("---{newline}---{newline}");
    let with_import = format!("---{newline}{import}{newline}---{newline}");
    let before = if content.starts_with(&with_import) {
        return Ok((path, import));
    } else if content.starts_with(&empty_prefix) {
        empty_prefix
    } else if content.trim_start().starts_with('<') {
        String::new()
    } else {
        return Err(format!(
            "Unsupported frontmatter in {path}; import ../styles/global.css manually."
        ));
    };
    operations.push(Operation::ReplacePrefix {
        path,
        original: content,
        before,
        after: with_import,
    });
    Ok((path, import))
}

fn file_check(path: &'static str, text: &str) -> Verification {
    Verification::FileContains {
        path,
        text: text.into(),
    }
}

fn is_symlink_or_reparse_point(metadata: &Metadata) -> bool {
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        const REPARSE_POINT: u32 = 0x400;
        if metadata.file_attributes() & REPARSE_POINT != 0 {
            return true;
        }
    }
    metadata.is_symlink()
}

// Callers supply only fixed, relative paths from the built-in recipe.
pub(super) fn project_file(root: &Path, path: &str) -> Result<Option<PathBuf>, String> {
    scoped_path(root, Path::new(path), false)
}

pub(super) fn scoped_path(
    root: &Path,
    path: &Path,
    directory: bool,
) -> Result<Option<PathBuf>, String> {
    let display = path.display();
    let mut current = root.to_path_buf();
    let components = path.components();
    let count = components.clone().count();
    for (index, component) in components.enumerate() {
        let std::path::Component::Normal(name) = component else {
            return Err(format!("Invalid project path: {display}."));
        };
        current.push(name);
        let metadata = match fs::symlink_metadata(&current) {
            Ok(metadata) => metadata,
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
            Err(error) => return Err(format!("Cannot inspect {display}: {error}")),
        };
        if is_symlink_or_reparse_point(&metadata) {
            return Err(format!("Cannot use a symlink or reparse point: {display}."));
        }
        let expected_type = if index + 1 == count && !directory {
            metadata.is_file()
        } else {
            metadata.is_dir()
        };
        if !expected_type {
            return Err(format!("Unexpected file type while inspecting {display}."));
        }
    }
    Ok(Some(current))
}

pub(super) fn read_project_file(root: &Path, path: &str) -> Result<Option<String>, String> {
    read_project_file_with_limit(root, path, MAX_FILE_BYTES)
}

pub(super) fn read_project_file_with_limit(
    root: &Path,
    path: &str,
    limit: u64,
) -> Result<Option<String>, String> {
    let Some(file) = project_file(root, path)? else {
        return Ok(None);
    };
    let mut contents = String::new();
    File::open(file)
        .and_then(|file| file.take(limit + 1).read_to_string(&mut contents))
        .map_err(|error| format!("Cannot read {path}: {error}"))?;
    if contents.len() as u64 > limit {
        return Err(format!(
            "Cannot plan with {path}: file exceeds {limit} bytes."
        ));
    }
    Ok(Some(contents))
}
