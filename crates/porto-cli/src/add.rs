use std::{
    io::{self, IsTerminal, Write},
    path::Path,
    process::ExitCode,
};

use clap::ArgGroup;
use porto_adapters::add::{AddPlan, Ecosystem, Manager, targets};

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
    let ecosystem = [
        (args.php, Ecosystem::Php),
        (args.js, Ecosystem::JavaScript),
        (args.rust, Ecosystem::Rust),
        (args.go, Ecosystem::Go),
    ]
    .into_iter()
    .find_map(|(selected, ecosystem)| selected.then_some(ecosystem));
    let manager = Manager::ALL
        .into_iter()
        .find(|manager| Some(manager.executable()) == args.manager.as_deref());
    let candidates = targets(root, ecosystem, manager)?;
    let ecosystem_labels: Vec<_> = candidates
        .iter()
        .map(|target| {
            let managers = target
                .managers
                .iter()
                .map(|manager| manager.executable())
                .collect::<Vec<_>>()
                .join(", ");
            let managers = if managers.is_empty() {
                "manager undetermined"
            } else {
                &managers
            };
            format!(
                "{} ({managers}, {})",
                target.ecosystem.label(),
                target.ecosystem.flag()
            )
        })
        .collect();
    let target = &candidates[choose("an ecosystem", &ecosystem_labels)?];
    if let Some(warning) = &target.warning {
        eprintln!("Warning: {warning}");
    }
    if target.managers.is_empty() {
        return Err(
            "No package manager selected. For JavaScript without a manager pin or lockfile, use --manager npm, pnpm, yarn, or bun."
                .into(),
        );
    }
    let manager_labels: Vec<_> = target
        .managers
        .iter()
        .map(|manager| format!("--manager {}", manager.executable()))
        .collect();
    let manager = target.managers[choose("a package manager", &manager_labels)?];
    AddPlan::new(root, manager, &args.package)
}

fn choose(kind: &str, labels: &[String]) -> Result<usize, String> {
    if labels.len() == 1 {
        return Ok(0);
    }
    if !io::stdin().is_terminal() || !io::stderr().is_terminal() {
        return Err(format!("Select {kind} explicitly: {}", labels.join("; ")));
    }
    eprintln!("Select {kind}:");
    for (index, label) in labels.iter().enumerate() {
        eprintln!("  {}. {label}", index + 1);
    }
    eprint!("Choice (Enter to cancel): ");
    io::stderr().flush().map_err(|error| error.to_string())?;
    let mut answer = String::new();
    io::stdin()
        .read_line(&mut answer)
        .map_err(|error| error.to_string())?;
    let answer = answer.trim();
    if answer.is_empty() {
        return Err("Selection cancelled.".into());
    }
    answer
        .parse::<usize>()
        .ok()
        .filter(|choice| (1..=labels.len()).contains(choice))
        .map(|choice| choice - 1)
        .ok_or_else(|| {
            format!(
                "Invalid choice. Select a number from 1 to {}.",
                labels.len()
            )
        })
}
