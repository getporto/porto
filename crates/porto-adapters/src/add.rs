use std::{
    fs, io,
    path::{Path, PathBuf},
    process::{Command, ExitStatus},
};

use crate::detect;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Ecosystem {
    Php,
    JavaScript,
    Rust,
    Go,
}

impl Ecosystem {
    pub fn label(self) -> &'static str {
        match self {
            Self::Php => "PHP",
            Self::JavaScript => "JavaScript",
            Self::Rust => "Rust",
            Self::Go => "Go",
        }
    }

    pub fn flag(self) -> &'static str {
        match self {
            Self::Php => "--php",
            Self::JavaScript => "--js",
            Self::Rust => "--rust",
            Self::Go => "--go",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Manager {
    Composer,
    Npm,
    Pnpm,
    Yarn,
    Bun,
    Cargo,
    Go,
}

impl Manager {
    pub const ALL: [Self; 7] = [
        Self::Composer,
        Self::Npm,
        Self::Pnpm,
        Self::Yarn,
        Self::Bun,
        Self::Cargo,
        Self::Go,
    ];

    pub fn executable(self) -> &'static str {
        match self {
            Self::Composer => "composer",
            Self::Npm => "npm",
            Self::Pnpm => "pnpm",
            Self::Yarn => "yarn",
            Self::Bun => "bun",
            Self::Cargo => "cargo",
            Self::Go => "go",
        }
    }

    pub fn ecosystem(self) -> Ecosystem {
        match self {
            Self::Composer => Ecosystem::Php,
            Self::Npm | Self::Pnpm | Self::Yarn | Self::Bun => Ecosystem::JavaScript,
            Self::Cargo => Ecosystem::Rust,
            Self::Go => Ecosystem::Go,
        }
    }

    pub fn add_subcommand(self) -> &'static str {
        match self {
            Self::Composer => "require",
            Self::Npm => "install",
            Self::Go => "get",
            Self::Pnpm | Self::Yarn | Self::Bun | Self::Cargo => "add",
        }
    }

    /// Build the argument prefix for adding one or more registry packages.
    /// The caller appends the package operands after the returned arguments.
    pub fn add_arguments(self, dev: bool, exact: bool) -> Vec<String> {
        let mut args = vec![self.add_subcommand().to_owned()];
        match self {
            Self::Npm | Self::Pnpm => {
                if dev {
                    args.push("--save-dev".into());
                }
                if exact {
                    args.push("--save-exact".into());
                }
            }
            Self::Yarn | Self::Bun => {
                if dev {
                    args.push("--dev".into());
                }
                if exact {
                    args.push("--exact".into());
                }
            }
            Self::Composer => {
                if dev {
                    args.push("--dev".into());
                }
            }
            Self::Cargo => {
                if dev {
                    args.push("--dev".into());
                }
                if exact {
                    args.push("--exact".into());
                }
            }
            Self::Go => {}
        }
        args
    }
}

pub struct Target {
    pub ecosystem: Ecosystem,
    pub managers: Vec<Manager>,
    pub warning: Option<String>,
}

pub fn targets(
    root: &Path,
    ecosystem: Option<Ecosystem>,
    manager: Option<Manager>,
) -> Result<Vec<Target>, String> {
    if let (Some(ecosystem), Some(manager)) = (ecosystem, manager) {
        if ecosystem != manager.ecosystem() {
            return Err(format!(
                "{} and --manager {} select different ecosystems.",
                ecosystem.flag(),
                manager.executable(),
            ));
        }
    }

    let selected_ecosystem = ecosystem.or_else(|| manager.map(Manager::ecosystem));
    let projects = detect(root);
    let candidates: Vec<_> = [
        Ecosystem::Php,
        Ecosystem::Rust,
        Ecosystem::Go,
        Ecosystem::JavaScript,
    ]
    .into_iter()
    .filter(|ecosystem| selected_ecosystem.is_none_or(|selected| selected == *ecosystem))
    .filter_map(|ecosystem| {
        let project = projects
            .iter()
            .find(|project| project.ecosystem == ecosystem.label())?;
        let mut managers: Vec<_> = Manager::ALL
            .into_iter()
            .filter(|candidate| project.managers.contains(&candidate.executable()))
            .collect();

        if let Some(manager) = manager {
            if !managers.contains(&manager)
                && !(managers.is_empty()
                    && ecosystem == Ecosystem::JavaScript
                    && has_no_js_manager_pin(root))
            {
                return None;
            }
            managers = vec![manager];
        }

        Some(Target {
            ecosystem,
            managers,
            warning: project.warning.clone(),
        })
    })
    .collect();

    if candidates.is_empty() {
        return Err(match (selected_ecosystem, manager) {
            (_, Some(manager)) => format!(
                "{} is not a valid target in the selected directory. Run porto detect to see the available targets.",
                manager.executable(),
            ),
            (Some(ecosystem), None) => format!(
                "No {} project detected in the selected directory.",
                ecosystem.label(),
            ),
            (None, None) => "No supported manifests found in the selected directory.".into(),
        });
    }
    Ok(candidates)
}

fn has_no_js_manager_pin(root: &Path) -> bool {
    fs::read_to_string(root.join("package.json"))
        .ok()
        .and_then(|contents| serde_json::from_str::<serde_json::Value>(&contents).ok())
        .and_then(|manifest| {
            manifest
                .as_object()
                .map(|fields| !fields.contains_key("packageManager"))
        })
        .unwrap_or(false)
}

pub struct AddPlan {
    root: PathBuf,
    manager: Manager,
    package: String,
}

pub(crate) fn resolve_package(
    manager: Manager,
    spec: &str,
) -> Result<(String, Option<String>), String> {
    // A leading @ belongs to a scoped npm name, not to the version separator.
    let (package, version) = spec
        .rsplit_once('@')
        .filter(|(name, _)| !name.is_empty())
        .map_or((spec, None), |(name, version)| (name, Some(version)));
    let ecosystem = manager.ecosystem();
    let package = match (ecosystem, package) {
        // https://packagist.org/packages/stripe/stripe-php
        (Ecosystem::Php, "stripe") => "stripe/stripe-php",
        // Porto's explicit alias for the Tailwind CSS npm package.
        (Ecosystem::JavaScript, "tailwind") => "tailwindcss",
        _ => package,
    };
    let valid = match ecosystem {
        Ecosystem::Php => package.split_once('/').is_some_and(|(vendor, name)| {
            is_name(vendor) && is_name(name) && !package.bytes().any(|b| b.is_ascii_uppercase())
        }),
        Ecosystem::JavaScript => {
            if is_archive(package) {
                // npm can interpret these as local tarballs instead of registry names.
                false
            } else if let Some(scoped) = package.strip_prefix('@') {
                scoped
                    .split_once('/')
                    .is_some_and(|(scope, name)| is_name(scope) && is_name(name))
            } else {
                is_name(package)
            }
        }
        Ecosystem::Rust => is_name(package) && !package.contains('.'),
        Ecosystem::Go => {
            package.split_once('/').is_some_and(|(host, path)| {
                host.contains('.') && is_name(host) && path.split('/').all(is_name)
            }) && !package.contains("...")
        }
    };
    if !valid {
        let expected = match ecosystem {
            Ecosystem::Php => "a canonical Composer name (vendor/package) or a known alias",
            Ecosystem::JavaScript => "a registry package name (name or @scope/name)",
            Ecosystem::Rust => "a crate name",
            Ecosystem::Go => "a Go import path (example.com/project)",
        };
        return Err(format!(
            "Invalid package name for {}: {package:?}. Use {expected}.",
            manager.executable(),
        ));
    }
    Ok((package.into(), version.map(str::to_owned)))
}

impl AddPlan {
    pub fn new(root: &Path, manager: Manager, spec: &str) -> Result<Self, String> {
        let (package, version) = resolve_package(manager, spec)?;
        let ecosystem = manager.ecosystem();
        let package = match version {
            None => package,
            Some(version) if is_version_selector(&version) => {
                let separator = if ecosystem == Ecosystem::Php {
                    ':'
                } else {
                    '@'
                };
                let operand = format!("{package}{separator}{version}");
                if ecosystem == Ecosystem::JavaScript && is_archive(&operand) {
                    return Err("A registry selector cannot end in an archive extension.".into());
                }
                operand
            }
            Some(version) => {
                return Err(format!(
                    "Invalid version or tag: {version:?}. Use a version or a simple tag supported by {}.",
                    manager.executable()
                ));
            }
        };
        Ok(Self {
            root: root.into(),
            manager,
            package,
        })
    }

    pub fn executable(&self) -> &'static str {
        self.manager.executable()
    }

    pub fn args(&self) -> [&str; 2] {
        [self.manager.add_subcommand(), &self.package]
    }

    pub fn run(&self) -> io::Result<ExitStatus> {
        Command::new(self.executable())
            .args(self.args())
            .current_dir(&self.root)
            .status()
    }
}

fn is_version_selector(value: &str) -> bool {
    match value.split_once('+') {
        Some((version, metadata)) => is_name(version) && is_name(metadata),
        None => is_name(value),
    }
}

fn is_archive(value: &str) -> bool {
    let lowercase = value.to_ascii_lowercase();
    [".tgz", ".tar", ".tar.gz"]
        .iter()
        .any(|suffix| lowercase.ends_with(suffix))
}

fn is_name(value: &str) -> bool {
    value
        .as_bytes()
        .first()
        .is_some_and(u8::is_ascii_alphanumeric)
        && value
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.'))
}
