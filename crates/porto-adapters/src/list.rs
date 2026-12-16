use std::{fs, path::Path};

use crate::add::Ecosystem;

#[derive(Debug, PartialEq, Eq)]
pub struct DependencyReport {
    pub ecosystem: &'static str,
    pub source: &'static str,
    pub sections: Vec<DependencySection>,
}

#[derive(Debug, PartialEq, Eq)]
pub struct DependencySection {
    pub name: String,
    pub dependencies: Vec<Dependency>,
}

#[derive(Debug, PartialEq, Eq)]
pub struct Dependency {
    pub name: String,
    pub constraint: String,
}

/// Read direct dependencies from manifests in the selected directory only.
/// No native process is executed and no file is modified.
pub fn list(root: &Path, filter: Option<Ecosystem>) -> Result<Vec<DependencyReport>, String> {
    let mut reports = Vec::new();
    let selected = |ecosystem: Ecosystem| filter.is_none_or(|filter| filter == ecosystem);

    if selected(Ecosystem::Php) && root.join("composer.json").is_file() {
        reports.push(list_composer(root)?);
    }
    if selected(Ecosystem::Rust) && root.join("Cargo.toml").is_file() {
        reports.push(list_cargo(root)?);
    }
    if selected(Ecosystem::Go) && root.join("go.mod").is_file() {
        reports.push(list_go(root)?);
    }
    if selected(Ecosystem::JavaScript) && root.join("package.json").is_file() {
        reports.push(list_package_json(root)?);
    }
    Ok(reports)
}

fn list_composer(root: &Path) -> Result<DependencyReport, String> {
    let contents = fs::read_to_string(root.join("composer.json"))
        .map_err(|error| format!("Cannot read composer.json: {error}"))?;
    let manifest: serde_json::Value = serde_json::from_str(&contents)
        .map_err(|error| format!("Cannot parse composer.json: {error}"))?;
    let object = manifest
        .as_object()
        .ok_or("Cannot parse composer.json: expected an object.")?;
    let mut sections = Vec::new();
    for name in ["require", "require-dev"] {
        let Some(value) = object.get(name) else {
            continue;
        };
        let dependencies = value
            .as_object()
            .ok_or_else(|| format!("Cannot parse composer.json: {name} must be an object."))?;
        let mut entries = Vec::new();
        for (package, constraint) in dependencies {
            if is_composer_platform_package(package) {
                continue;
            }
            let constraint = constraint.as_str().ok_or_else(|| {
                format!("Cannot parse composer.json: {name}.{package} must be a string.")
            })?;
            entries.push(Dependency {
                name: package.clone(),
                constraint: constraint.to_owned(),
            });
        }
        if !entries.is_empty() {
            sections.push(DependencySection {
                name: name.into(),
                dependencies: entries,
            });
        }
    }
    Ok(DependencyReport {
        ecosystem: "PHP",
        source: "composer.json",
        sections,
    })
}

fn is_composer_platform_package(name: &str) -> bool {
    name == "php"
        || name == "hhvm"
        || name == "composer"
        || name.starts_with("php-")
        || name.starts_with("ext-")
        || name.starts_with("lib-")
        || name.starts_with("composer-")
}

fn list_cargo(root: &Path) -> Result<DependencyReport, String> {
    let contents = fs::read_to_string(root.join("Cargo.toml"))
        .map_err(|error| format!("Cannot read Cargo.toml: {error}"))?;
    let manifest: toml::Value =
        toml::from_str(&contents).map_err(|error| format!("Cannot parse Cargo.toml: {error}"))?;
    let table = manifest
        .as_table()
        .ok_or("Cannot parse Cargo.toml: expected a table.")?;
    let mut sections = Vec::new();
    for name in ["dependencies", "dev-dependencies", "build-dependencies"] {
        if let Some(value) = table.get(name) {
            let entries = dependency_table(value, name)?;
            if !entries.is_empty() {
                sections.push(DependencySection {
                    name: name.into(),
                    dependencies: entries,
                });
            }
        }
    }
    if let Some(targets) = table.get("target").and_then(toml::Value::as_table) {
        for (selector, target) in targets {
            let Some(target_table) = target.as_table() else {
                continue;
            };
            for name in ["dependencies", "dev-dependencies", "build-dependencies"] {
                if let Some(value) = target_table.get(name) {
                    let entries = dependency_table(value, &format!("target.{selector}.{name}"))?;
                    if !entries.is_empty() {
                        sections.push(DependencySection {
                            name: format!("target.{selector}.{name}"),
                            dependencies: entries,
                        });
                    }
                }
            }
        }
    }
    Ok(DependencyReport {
        ecosystem: "Rust",
        source: "Cargo.toml",
        sections,
    })
}

fn dependency_table(value: &toml::Value, section: &str) -> Result<Vec<Dependency>, String> {
    let table = value
        .as_table()
        .ok_or_else(|| format!("Cannot parse Cargo.toml: {section} must be a table."))?;
    table
        .iter()
        .map(|(name, value)| {
            Ok(Dependency {
                name: name.clone(),
                constraint: cargo_constraint(value, section, name)?,
            })
        })
        .collect()
}

fn cargo_constraint(value: &toml::Value, section: &str, name: &str) -> Result<String, String> {
    if let Some(version) = value.as_str() {
        return Ok(version.to_owned());
    }
    let table = value.as_table().ok_or_else(|| {
        format!("Cannot parse Cargo.toml: {section}.{name} must be a string or table.")
    })?;
    if let Some(version) = table.get("version").and_then(toml::Value::as_str) {
        return Ok(version.to_owned());
    }
    if let Some(path) = table.get("path").and_then(toml::Value::as_str) {
        return Ok(format!("path: {path}"));
    }
    if let Some(git) = table.get("git").and_then(toml::Value::as_str) {
        return Ok(format!("git: {git}"));
    }
    Ok("unspecified".into())
}

fn list_package_json(root: &Path) -> Result<DependencyReport, String> {
    let contents = fs::read_to_string(root.join("package.json"))
        .map_err(|error| format!("Cannot read package.json: {error}"))?;
    let manifest: serde_json::Value = serde_json::from_str(&contents)
        .map_err(|error| format!("Cannot parse package.json: {error}"))?;
    let object = manifest
        .as_object()
        .ok_or("Cannot parse package.json: expected an object.")?;
    let mut sections = Vec::new();
    for name in [
        "dependencies",
        "devDependencies",
        "peerDependencies",
        "optionalDependencies",
    ] {
        let Some(value) = object.get(name) else {
            continue;
        };
        let dependencies = value
            .as_object()
            .ok_or_else(|| format!("Cannot parse package.json: {name} must be an object."))?;
        let mut entries = Vec::new();
        for (package, constraint) in dependencies {
            let constraint = constraint.as_str().ok_or_else(|| {
                format!("Cannot parse package.json: {name}.{package} must be a string.")
            })?;
            entries.push(Dependency {
                name: package.clone(),
                constraint: constraint.to_owned(),
            });
        }
        if !entries.is_empty() {
            sections.push(DependencySection {
                name: name.into(),
                dependencies: entries,
            });
        }
    }
    Ok(DependencyReport {
        ecosystem: "JavaScript",
        source: "package.json",
        sections,
    })
}

fn list_go(root: &Path) -> Result<DependencyReport, String> {
    let contents = fs::read_to_string(root.join("go.mod"))
        .map_err(|error| format!("Cannot read go.mod: {error}"))?;
    let mut dependencies = Vec::new();
    let mut in_require = false;
    for (line_number, raw) in contents.lines().enumerate() {
        let code = raw
            .split_once("//")
            .map_or(raw, |(before, _)| before)
            .trim();
        if code.is_empty() {
            continue;
        }
        if in_require {
            if code == ")" {
                in_require = false;
                continue;
            }
            if raw.contains("// indirect") {
                continue;
            }
            dependencies.push(parse_go_require(code, line_number + 1)?);
            continue;
        }
        if code == "require (" || code == "require(" {
            in_require = true;
            continue;
        }
        if let Some(rest) = code.strip_prefix("require") {
            if rest.starts_with(char::is_whitespace) || rest.starts_with('(') {
                let rest = rest.trim();
                if rest == "(" {
                    in_require = true;
                    continue;
                }
                if raw.contains("// indirect") {
                    continue;
                }
                dependencies.push(parse_go_require(rest, line_number + 1)?);
            }
        }
    }
    let mut sections = Vec::new();
    if !dependencies.is_empty() {
        sections.push(DependencySection {
            name: "require".into(),
            dependencies,
        });
    }
    Ok(DependencyReport {
        ecosystem: "Go",
        source: "go.mod",
        sections,
    })
}

fn parse_go_require(code: &str, line: usize) -> Result<Dependency, String> {
    let mut parts = code.split_whitespace();
    let Some(name) = parts.next() else {
        return Err(format!(
            "Cannot parse go.mod line {line}: missing module path."
        ));
    };
    let Some(constraint) = parts.next() else {
        return Err(format!(
            "Cannot parse go.mod line {line}: missing module version."
        ));
    };
    Ok(Dependency {
        name: name.into(),
        constraint: constraint.into(),
    })
}
