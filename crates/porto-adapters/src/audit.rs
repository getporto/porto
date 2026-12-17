use std::{
    io,
    path::{Path, PathBuf},
    process::{Command, ExitStatus},
};

use crate::{add::Manager, install::yarn_is_berry};

/// A typed native security audit report command.
pub struct AuditPlan {
    root: PathBuf,
    manager: Manager,
    args: Vec<&'static str>,
}

impl AuditPlan {
    pub fn new(root: &Path, manager: Manager) -> Result<Self, String> {
        let args = match manager {
            Manager::Composer => vec!["audit", "--no-interaction"],
            Manager::Npm => vec!["audit"],
            Manager::Pnpm => vec!["audit"],
            Manager::Yarn if yarn_is_berry(root) => vec!["npm", "audit"],
            Manager::Yarn => vec!["audit"],
            Manager::Bun => vec!["audit"],
            Manager::Cargo => {
                return Err(
                    "Cargo has no built-in audit command. Install and run cargo-audit directly for this project; an unsupported audit is not a clean result."
                        .into(),
                );
            }
            Manager::Go => {
                return Err(
                    "Go Modules has no built-in vulnerability audit command. Install and run govulncheck directly for this project; an unsupported audit is not a clean result."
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

    pub fn run(&self) -> io::Result<ExitStatus> {
        Command::new(self.executable())
            .args(&self.args)
            .current_dir(&self.root)
            .status()
    }
}
