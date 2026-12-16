use std::{
    fs,
    path::{Path, PathBuf},
    process::{Command, ExitStatus},
};

use crate::add::Manager;

/// A typed native command that restores dependencies from the project manifests.
pub struct InstallPlan {
    root: PathBuf,
    manager: Manager,
    args: Vec<&'static str>,
}

impl InstallPlan {
    pub fn new(root: &Path, manager: Manager, locked: bool) -> Result<Self, String> {
        let args = match (manager, locked) {
            (Manager::Composer, false) => vec!["install"],
            (Manager::Composer, true) => {
                if !root.join("composer.lock").is_file() {
                    return Err(
                        "Locked Composer install requires composer.lock in the project directory."
                            .into(),
                    );
                }
                vec!["install"]
            }
            (Manager::Npm, false) => vec!["install"],
            (Manager::Npm, true) => vec!["ci"],
            (Manager::Pnpm, false) => vec!["install"],
            (Manager::Pnpm, true) => vec!["install", "--frozen-lockfile"],
            (Manager::Yarn, false) => vec!["install"],
            (Manager::Yarn, true) => vec!["install", yarn_locked_flag(root)],
            (Manager::Bun, false) => vec!["install"],
            (Manager::Bun, true) => vec!["install", "--frozen-lockfile"],
            (Manager::Cargo, false) => vec!["fetch"],
            (Manager::Cargo, true) => vec!["fetch", "--locked"],
            (Manager::Go, false) => vec!["mod", "download"],
            (Manager::Go, true) => {
                return Err(
                    "Go Modules does not provide a generic locked mode for go mod download. Omit --locked or run go mod download directly."
                        .into(),
                );
            }
        };
        Ok(Self {
            root: root.into(),
            manager,
            args,
        })
    }

    pub fn executable(&self) -> &'static str {
        self.manager.executable()
    }

    pub fn args(&self) -> &[&'static str] {
        &self.args
    }

    pub fn run(&self) -> std::io::Result<ExitStatus> {
        Command::new(self.executable())
            .args(&self.args)
            .current_dir(&self.root)
            .status()
    }
}

fn yarn_locked_flag(root: &Path) -> &'static str {
    if yarn_is_berry(root) {
        "--immutable"
    } else {
        "--frozen-lockfile"
    }
}

pub(crate) fn yarn_is_berry(root: &Path) -> bool {
    let major = fs::read_to_string(root.join("package.json"))
        .ok()
        .and_then(|contents| serde_json::from_str::<serde_json::Value>(&contents).ok())
        .and_then(|manifest| {
            manifest
                .get("packageManager")
                .and_then(|value| value.as_str())
                .and_then(|value| value.strip_prefix("yarn@"))
                .and_then(|version| version.split('.').next())
                .and_then(|major| major.parse::<u32>().ok())
        });
    major.map_or_else(|| root.join(".yarnrc.yml").is_file(), |major| major >= 2)
}
