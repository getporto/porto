use std::{
    io,
    path::{Path, PathBuf},
    process::{Command, ExitStatus},
};

use crate::add::{Manager, resolve_package};

/// A typed native command that removes one direct dependency.
pub struct RemovePlan {
    root: PathBuf,
    manager: Manager,
    package: String,
}

impl RemovePlan {
    pub fn new(root: &Path, manager: Manager, spec: &str) -> Result<Self, String> {
        if manager == Manager::Go {
            return Err(
                "Go Modules does not provide a generic remove command because removal and tidy depend on imports. Remove the import and run go mod tidy directly."
                    .into(),
            );
        }
        let (package, version) = resolve_package(manager, spec)?;
        if version.is_some() {
            return Err(
                "Remove does not accept a version or tag selector; pass only the package name."
                    .into(),
            );
        }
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
        [
            match self.manager {
                Manager::Composer => "remove",
                Manager::Npm => "uninstall",
                Manager::Pnpm | Manager::Yarn | Manager::Bun | Manager::Cargo => "remove",
                Manager::Go => unreachable!("Go removal is rejected during planning"),
            },
            &self.package,
        ]
    }

    pub fn run(&self) -> io::Result<ExitStatus> {
        Command::new(self.executable())
            .args(self.args())
            .current_dir(&self.root)
            .status()
    }
}
