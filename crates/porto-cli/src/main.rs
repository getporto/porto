use clap::{Parser, Subcommand};
use std::path::PathBuf;

mod add;
mod audit;
mod install;
mod integrate;
mod list;
mod outdated;
mod recipe;
mod remove;
mod search;
mod self_update;
mod target;
mod uninstall;
mod update;
#[cfg(windows)]
mod windows_cleanup;

#[derive(Parser)]
#[command(name = "porto", version, about = "All packages. One port.")]
struct Cli {
    #[arg(long, global = true, default_value = ".")]
    path: PathBuf,
    #[command(subcommand)]
    command: Action,
}
#[derive(Subcommand)]
enum Action {
    /// Detect ecosystems in the selected directory
    Detect,
    /// Diagnose project detection and native tools
    Doctor,
    /// Add a dependency through the project's native package manager
    Add(add::Args),
    /// Restore dependencies through the project's native package manager
    Install(install::Args),
    /// Remove a dependency through the project's native package manager
    Remove(remove::Args),
    /// List direct dependencies declared in project manifests
    List(list::Args),
    /// Report available dependency updates from the native manager
    Outdated(outdated::Args),
    /// Report security advisories from the native manager
    Audit(audit::Args),
    /// Update dependencies within their declared native constraints
    Update(update::Args),
    /// Update the installed Porto CLI from the official release repository
    SelfUpdate(self_update::Args),
    /// Plan and apply a framework-aware package integration
    Integrate(integrate::Args),
    /// Validate or index local Integration Recipes
    Recipe(recipe::Args),
    /// Search the static recipe catalog
    Search(search::Args),
    /// Uninstall the Porto CLI from this machine
    Uninstall(uninstall::Args),
}
fn main() -> std::process::ExitCode {
    let cli = Cli::parse();
    match cli.command {
        Action::Recipe(args) => return recipe::run(args),
        Action::Search(args) => return search::run(args),
        Action::SelfUpdate(args) => return self_update::run(args),
        Action::Uninstall(args) => return uninstall::run(args),
        _ => {}
    }
    let root = match cli.path.canonicalize() {
        Ok(p) if p.is_dir() => p,
        _ => {
            eprintln!("Invalid project directory: {}", cli.path.display());
            return std::process::ExitCode::FAILURE;
        }
    };
    match cli.command {
        Action::Add(args) => return add::run(&root, args),
        Action::Install(args) => return install::run(&root, args),
        Action::Remove(args) => return remove::run(&root, args),
        Action::List(args) => return list::run(&root, args),
        Action::Outdated(args) => return outdated::run(&root, args),
        Action::Audit(args) => return audit::run(&root, args),
        Action::Update(args) => return update::run(&root, args),
        Action::Integrate(args) => return integrate::run(&root, args),
        Action::Detect | Action::Doctor => {}
        Action::Recipe(_) | Action::Search(_) | Action::SelfUpdate(_) | Action::Uninstall(_) => {
            unreachable!("commands without a project directory were handled earlier")
        }
    }
    let projects = porto_adapters::detect(&root);
    println!("Project: {}", root.display());
    if projects.is_empty() {
        println!("No supported manifests found.");
    }
    for project in &projects {
        println!(
            "{}: {}",
            project.ecosystem,
            if project.managers.is_empty() {
                "undetermined".into()
            } else {
                project.managers.join(", ")
            }
        );
        if let Some(warning) = &project.warning {
            println!("  Warning: {warning}");
        }
        for framework in &project.frameworks {
            let router = match (framework.id, framework.router) {
                ("nextjs", Some("app")) => " (App Router)",
                ("nextjs", Some("pages")) => " (Pages Router)",
                _ => "",
            };
            let version = framework
                .version
                .as_deref()
                .map_or_else(String::new, |version| format!("; {version}"));
            println!(
                "  Framework: {}{router}{version} [{}]",
                framework.name,
                framework.evidence.join(", ")
            );
            if let Some(warning) = &framework.warning {
                println!("    Warning: {warning}");
            }
        }
    }
    if matches!(cli.command, Action::Doctor) {
        println!("\nNative tools (version probes):");
        for tool in [
            "composer", "cargo", "go", "node", "npm", "pnpm", "yarn", "bun",
        ] {
            println!(
                "  {tool}: {}",
                if porto_adapters::available(tool) {
                    "available"
                } else {
                    "unavailable or probe failed"
                }
            );
        }
    }
    std::process::ExitCode::SUCCESS
}
