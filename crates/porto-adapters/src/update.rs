use std::{
    io,
    path::{Path, PathBuf},
    process::{Command, ExitStatus},
};

use crate::{add::Manager, install::yarn_is_berry};

/// A typed native command that updates dependencies within their declared constraints.
pub struct UpdatePlan {
    root: PathBuf,
    manager: Manager,
    args: Vec<&'static str>,
}

impl UpdatePlan {
    pub fn new(root: &Path, manager: Manager) -> Self {
        let args = match manager {
            Manager::Composer => vec!["update"],
            Manager::Npm => vec!["update"],
            Manager::Pnpm => vec!["update"],
            Manager::Yarn if yarn_is_berry(root) => vec!["up"],
            Manager::Yarn => vec!["upgrade"],
            Manager::Bun => vec!["update"],
            Manager::Cargo => vec!["update"],
            Manager::Go => vec!["get", "-u", "./..."],
        };
        Self {
            root: root.into(),
            manager,
            args,
        }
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
