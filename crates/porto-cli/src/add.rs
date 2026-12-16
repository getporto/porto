use std::{path::Path, process::ExitCode};

use clap::ArgGroup;
use porto_adapters::add::{AddPlan, Ecosystem, Manager};

#[derive(clap::Args)]
#[command(group(ArgGroup::new("ecosystem").args(["php", "js", "rust", "go"])))]
pub struct Args {
    /// Registry package or Go import path, optionally followed by @version or @tag
    package: String,
    /// Select PHP
    #[arg(long)]
    php: bool,
    /// Select JavaScript
    #[arg(long)]
    js: bool,
    /// Select Rust
    #[arg(long)]
    rust: bool,
    /// Select Go
    #[arg(long)]
    go: bool,
    /// Select a native manager
    #[arg(long, value_parser = clap::builder::PossibleValuesParser::new(Manager::ALL.map(Manager::executable)))]
    manager: Option<String>,
    /// Print the native command without running it
    #[arg(long)]
    dry_run: bool,
}

pub fn run(root: &Path, args: Args) -> ExitCode {
    let plan = match plan(root, &args) {
        Ok(plan) => plan,
        Err(error) => {
            eprintln!("{error}");
            return ExitCode::FAILURE;
        }
    };
    let [subcommand, package] = plan.args();
    let command = format!("{} {subcommand} {package}", plan.executable());
    if args.dry_run {
        println!("Would run in {}: {command}", root.display());
        return ExitCode::SUCCESS;
    }
    eprintln!("Running in {}: {command}", root.display());
    match plan.run() {
        Ok(status) => {
            if !status.success() {
                eprintln!("{} failed: {status}", plan.executable());
            }
            status
                .code()
                .and_then(|code| u8::try_from(code).ok())
                .map_or(ExitCode::FAILURE, ExitCode::from)
        }
        Err(error) => {
            eprintln!("Could not run {}: {error}", plan.executable());
            ExitCode::FAILURE
        }
    }
}

fn plan(root: &Path, args: &Args) -> Result<AddPlan, String> {
    let ecosystem = selected_ecosystem(args.php, args.js, args.rust, args.go);
    let manager = crate::target::select(root, ecosystem, args.manager.as_deref())?;
    AddPlan::new(root, manager, &args.package)
}

pub(crate) fn selected_ecosystem(php: bool, js: bool, rust: bool, go: bool) -> Option<Ecosystem> {
    [
        (php, Ecosystem::Php),
        (js, Ecosystem::JavaScript),
        (rust, Ecosystem::Rust),
        (go, Ecosystem::Go),
    ]
    .into_iter()
    .find_map(|(selected, ecosystem)| selected.then_some(ecosystem))
}
