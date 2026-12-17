use std::{collections::BTreeMap, path::Path};

use porto_adapters::{
    JS_LOCKFILES,
    add::{Ecosystem, Manager, targets},
};
use porto_core::integration::{IntegrationPlan, Operation, Verification};
use serde_json::Value;

use crate::{
    recipe::{Framework, Source, is_exact, satisfies},
    tailwind_astro::{dependency, read_project_file},
};

pub(super) fn plan(root: &Path, source: Source) -> Result<IntegrationPlan, String> {
    match source.recipe.framework {
        Framework::Express | Framework::Nestjs | Framework::Fastify => {
            plan_javascript(root, source)
        }
        Framework::Axum
        | Framework::ActixWeb
        | Framework::Rocket
        | Framework::Warp
        | Framework::Poem => plan_rust(root, source),
        Framework::Gin
        | Framework::Echo
        | Framework::Fiber
        | Framework::Chi
        | Framework::GorillaMux => plan_go(root, source),
        _ => Err("This framework is not handled by the dependency planner.".into()),
    }
}

fn plan_javascript(root: &Path, source: Source) -> Result<IntegrationPlan, String> {
    let recipe = &source.recipe;
    let package_json = read_project_file(root, "package.json")?
        .ok_or("JavaScript detection requires package.json in the selected directory.")?;
    let manifest: Value = serde_json::from_str(&package_json)
        .map_err(|_| "Cannot parse package.json as JSON.".to_owned())?;
    if !manifest.is_object() || manifest.get("workspaces").is_some() {
        return Err(
            "This recipe requires a standalone package.json; workspace roots are not supported."
                .into(),
        );
    }
    if pnpm_workspace_root(root)? {
        return Err("This recipe does not support pnpm workspace roots.".into());
    }
    let (id, package) = javascript_framework(recipe.framework)?;
    let projects = porto_adapters::detect(root);
    let framework = projects
        .iter()
        .flat_map(|project| project.frameworks.iter())
        .find(|framework| framework.id == id)
        .ok_or_else(|| format!("No {package} dependency declared in package.json."))?;
    let version = framework.version.as_deref().ok_or_else(|| {
        format!("Cannot determine the declared {package} version in package.json.")
    })?;
    if !recipe.compatible(version) {
        return Err(format!(
            "Recipe {} does not support the declared {package} version {version:?}.",
            recipe.id
        ));
    }
    for (path, _) in JS_LOCKFILES {
        crate::tailwind_astro::project_file(root, path)?;
    }
    let candidates = targets(root, Some(Ecosystem::JavaScript), None)?;
    let manager = match &candidates[0].managers[..] {
        [manager] if candidates[0].warning.is_none() => *manager,
        _ => {
            return Err(
                "Cannot choose a JavaScript package manager. Resolve packageManager and lockfile evidence before retrying."
                    .into(),
            )
        }
    };
    let mut operations = Vec::new();
    let mut verification = Vec::new();
    for dev in [false, true] {
        let dependencies: Vec<_> = if dev {
            recipe.dev_dependencies_in_order().collect()
        } else {
            recipe.regular_dependencies_in_order().collect()
        };
        let mut args = manager.add_arguments(dev, false);
        let base_len = args.len();
        let mut exact = false;
        for (package, constraint) in dependencies {
            match dependency(&manifest, package)? {
                None => {
                    exact |= is_exact(constraint);
                    args.push(format!("{package}@{constraint}"));
                }
                Some(observed) if satisfies(observed, constraint) => {}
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
        if args.len() > base_len {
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
    }
    Ok(finish(
        root,
        source,
        PlanParts {
            framework: framework.name,
            framework_requirement: framework.evidence.first().cloned().unwrap_or_default(),
            manager: manager.executable(),
            manifest_before: package_json,
            operations,
            verification,
        },
    ))
}

fn plan_rust(root: &Path, source: Source) -> Result<IntegrationPlan, String> {
    let recipe = &source.recipe;
    let cargo_toml = read_project_file(root, "Cargo.toml")?
        .ok_or("Rust detection requires Cargo.toml in the selected directory.")?;
    let manifest: toml::Value = cargo_toml
        .parse()
        .map_err(|_| "Cannot parse Cargo.toml.".to_owned())?;
    if manifest
        .get("package")
        .and_then(toml::Value::as_table)
        .is_none()
    {
        return Err(
            "This recipe requires a standalone Cargo package; virtual workspace roots are not supported."
                .into(),
        );
    }
    let (id, package, name) = rust_framework(recipe.framework);
    let projects = porto_adapters::detect(root);
    let framework = projects
        .iter()
        .flat_map(|project| project.frameworks.iter())
        .find(|framework| framework.id == id)
        .ok_or_else(|| format!("No {package} dependency declared in Cargo.toml."))?;
    let version = framework
        .version
        .as_deref()
        .ok_or_else(|| format!("Cannot determine the declared {package} version in Cargo.toml."))?;
    let normalized = version.trim_start_matches('=');
    if !recipe.compatible(normalized) {
        return Err(format!(
            "Recipe {} does not support the declared {package} version {version:?}.",
            recipe.id
        ));
    }
    let manager = Manager::Cargo;
    let mut operations = Vec::new();
    let mut verification = Vec::new();
    for dev in [false, true] {
        let dependencies: Vec<_> = if dev {
            recipe.dev_dependencies_in_order().collect()
        } else {
            recipe.regular_dependencies_in_order().collect()
        };
        let mut operands = Vec::new();
        let mut exact = false;
        for (package, constraint) in dependencies {
            match cargo_dependency_version(&manifest, package)? {
                Some(observed) => {
                    let observed = observed.trim_start_matches('=');
                    if !satisfies(observed, constraint) {
                        return Err(format!(
                            "Existing dependency {package} is incompatible with {constraint} in Cargo.toml."
                        ));
                    }
                }
                None => {
                    exact |= is_exact(constraint);
                    operands.push(format!("{package}@{constraint}"));
                }
            }
            verification.push(Verification::DependencyDeclared {
                package: package.into(),
                constraint: constraint.into(),
            });
        }
        if !operands.is_empty() {
            let mut args = manager.add_arguments(dev, exact);
            args.extend(operands);
            operations.push(Operation::NativeInstall {
                executable: manager.executable(),
                args,
            });
        }
    }
    Ok(finish(
        root,
        source,
        PlanParts {
            framework: name,
            framework_requirement: framework.evidence.first().cloned().unwrap_or_default(),
            manager: manager.executable(),
            manifest_before: cargo_toml,
            operations,
            verification,
        },
    ))
}

fn plan_go(root: &Path, source: Source) -> Result<IntegrationPlan, String> {
    let recipe = &source.recipe;
    if !recipe.dev_dependencies.is_empty() {
        return Err("Go recipes do not support dev_dependencies.".into());
    }
    let go_mod = read_project_file(root, "go.mod")?
        .ok_or("Go detection requires go.mod in the selected directory.")?;
    let (id, module, name) = go_framework(recipe.framework);
    let projects = porto_adapters::detect(root);
    let framework = projects
        .iter()
        .flat_map(|project| project.frameworks.iter())
        .find(|framework| framework.id == id)
        .ok_or_else(|| format!("No {module} dependency declared in go.mod."))?;
    let version = framework
        .version
        .as_deref()
        .ok_or_else(|| format!("Cannot determine the declared {module} version in go.mod."))?;
    if !recipe.compatible(version) {
        return Err(format!(
            "Recipe {} does not support the declared {module} version {version:?}.",
            recipe.id
        ));
    }
    let requires = go_mod_requires(&go_mod);
    let mut operands = Vec::new();
    let mut verification = Vec::new();
    for (package, constraint) in recipe.regular_dependencies_in_order() {
        match requires.get(package) {
            Some(observed) => {
                let observed = observed.strip_prefix('v').unwrap_or(observed);
                if !satisfies(observed, constraint) {
                    return Err(format!(
                        "Existing dependency {package} is incompatible with {constraint} in go.mod."
                    ));
                }
            }
            None => operands.push(format!("{package}@{}", go_version_operand(constraint))),
        }
        verification.push(Verification::DependencyDeclared {
            package: package.into(),
            constraint: constraint.into(),
        });
    }
    let mut operations = Vec::new();
    if !operands.is_empty() {
        let mut args = vec!["get".to_owned()];
        args.extend(operands);
        operations.push(Operation::NativeInstall {
            executable: "go",
            args,
        });
    }
    Ok(finish(
        root,
        source,
        PlanParts {
            framework: name,
            framework_requirement: framework.evidence.first().cloned().unwrap_or_default(),
            manager: "go",
            manifest_before: go_mod,
            operations,
            verification,
        },
    ))
}

struct PlanParts {
    framework: &'static str,
    framework_requirement: String,
    manager: &'static str,
    manifest_before: String,
    operations: Vec<Operation>,
    verification: Vec<Verification>,
}

fn finish(root: &Path, source: Source, parts: PlanParts) -> IntegrationPlan {
    let recipe = &source.recipe;
    IntegrationPlan {
        root: root.into(),
        recipe: recipe.id.clone(),
        recipe_version: recipe.version.clone(),
        recipe_package: recipe.package.clone(),
        recipe_source: source.source,
        recipe_input: source.input,
        presentation: recipe.presentation(),
        framework: parts.framework,
        framework_requirement: parts.framework_requirement,
        manager: parts.manager,
        manifest_before: parts.manifest_before,
        input_fingerprints: Vec::new(),
        operations: parts.operations,
        verification: parts.verification,
        notes: vec![
            "Dependency-only recipe: it delegates to the native package manager and leaves framework wiring to your application."
                .into(),
        ],
    }
}

fn javascript_framework(framework: Framework) -> Result<(&'static str, &'static str), String> {
    match framework {
        Framework::Express => Ok(("express", "express")),
        Framework::Nestjs => Ok(("nestjs", "@nestjs/core")),
        Framework::Fastify => Ok(("fastify", "fastify")),
        _ => Err("Not a JavaScript framework.".into()),
    }
}

fn rust_framework(framework: Framework) -> (&'static str, &'static str, &'static str) {
    match framework {
        Framework::Axum => ("axum", "axum", "Axum"),
        Framework::ActixWeb => ("actix_web", "actix-web", "Actix Web"),
        Framework::Rocket => ("rocket", "rocket", "Rocket"),
        Framework::Warp => ("warp", "warp", "Warp"),
        Framework::Poem => ("poem", "poem", "Poem"),
        _ => unreachable!("only Rust framework variants reach this mapping"),
    }
}

fn go_framework(framework: Framework) -> (&'static str, &'static str, &'static str) {
    match framework {
        Framework::Gin => ("gin", "github.com/gin-gonic/gin", "Gin"),
        Framework::Echo => ("echo", "github.com/labstack/echo/v4", "Echo"),
        Framework::Fiber => ("fiber", "github.com/gofiber/fiber/v3", "Fiber"),
        Framework::Chi => ("chi", "github.com/go-chi/chi/v5", "Chi"),
        Framework::GorillaMux => ("gorilla_mux", "github.com/gorilla/mux", "Gorilla Mux"),
        _ => unreachable!("only Go framework variants reach this mapping"),
    }
}

fn pnpm_workspace_root(root: &Path) -> Result<bool, String> {
    let Some(contents) = read_project_file(root, "pnpm-workspace.yaml")? else {
        return Ok(false);
    };
    Ok(contents
        .lines()
        .map(str::trim_start)
        .any(|line| line == "packages:" || line.starts_with("packages: ")))
}

fn cargo_dependency_version(manifest: &toml::Value, name: &str) -> Result<Option<String>, String> {
    for table_name in ["dependencies", "dev-dependencies", "build-dependencies"] {
        let Some(dependencies) = manifest.get(table_name).and_then(toml::Value::as_table) else {
            continue;
        };
        let Some(dependency) = dependencies.get(name) else {
            continue;
        };
        return match dependency {
            toml::Value::String(version) => Ok(Some(version.clone())),
            toml::Value::Table(table) => match table.get("version").and_then(toml::Value::as_str) {
                Some(version) => Ok(Some(version.to_owned())),
                None => Err(format!(
                    "Dependency {name} in Cargo.toml has an unsupported declaration without a version requirement."
                )),
            },
            _ => Err(format!(
                "Dependency {name} in Cargo.toml has an unsupported declaration."
            )),
        };
    }
    Ok(None)
}

fn go_mod_requires(contents: &str) -> BTreeMap<String, String> {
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

fn go_version_operand(constraint: &str) -> String {
    let version = constraint.trim_start_matches('^').trim_start_matches('=');
    if version.starts_with('v') {
        version.to_owned()
    } else {
        format!("v{version}")
    }
}
