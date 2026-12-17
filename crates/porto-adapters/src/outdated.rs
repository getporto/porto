use std::{
    io,
    path::{Path, PathBuf},
    process::{Command, Output},
};

use crate::{add::Manager, install::yarn_is_berry};

/// A native read-only report of available dependency updates.
pub struct OutdatedPlan {
    root: PathBuf,
    manager: Manager,
    args: Vec<&'static str>,
}

impl OutdatedPlan {
    pub fn new(root: &Path, manager: Manager) -> Result<Self, String> {
        let args = match manager {
            Manager::Composer => vec!["outdated", "--direct", "--no-interaction"],
            Manager::Npm => vec!["outdated"],
            Manager::Pnpm => vec!["outdated"],
            Manager::Yarn if yarn_is_berry(root) => {
                return Err(
                    "Yarn 2+/Berry has no non-interactive outdated command. Use yarn upgrade-interactive in a terminal or a compatible external tool."
                        .into(),
                );
            }
            Manager::Yarn => vec!["outdated"],
            Manager::Bun => vec!["outdated"],
            Manager::Cargo => {
                return Err(
                    "Cargo has no built-in outdated command. Install and run cargo-outdated directly for this project."
                        .into(),
                );
            }
            Manager::Go => vec!["list", "-u", "-m", "all"],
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

    /// These managers use exit status 1 for the normal "updates found" result.
    pub fn reports_updates_with_status_one(&self) -> bool {
        matches!(self.manager, Manager::Npm | Manager::Pnpm | Manager::Yarn)
    }

    pub fn run(&self) -> io::Result<Output> {
        Command::new(self.executable())
            .args(&self.args)
            .current_dir(&self.root)
            .output()
    }
}
