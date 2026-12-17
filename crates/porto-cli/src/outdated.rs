use std::{io::Write, path::Path, process::ExitCode};

use clap::ArgGroup;
use porto_adapters::{add::Manager, outdated::OutdatedPlan};

#[derive(clap::Args)]
#[command(group(ArgGroup::new("ecosystem").args(["php", "js", "rust", "go"])))]
pub struct Args {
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
    let ecosystem = crate::add::selected_ecosystem(args.php, args.js, args.rust, args.go);
    let manager = match crate::target::select(root, ecosystem, args.manager.as_deref()) {
        Ok(manager) => manager,
        Err(error) => {
            eprintln!("{error}");
            return ExitCode::FAILURE;
        }
    };
    let plan = match OutdatedPlan::new(root, manager) {
        Ok(plan) => plan,
        Err(error) => {
            eprintln!("{error}");
            return ExitCode::FAILURE;
        }
    };
    let command = format!("{} {}", plan.executable(), plan.args().join(" "));
    if args.dry_run {
        println!("Would run in {}: {command}", root.display());
        return ExitCode::SUCCESS;
    }
    eprintln!("Running in {}: {command}", root.display());
    let output = match plan.run() {
        Ok(output) => output,
        Err(error) => {
            eprintln!("Could not run {}: {error}", plan.executable());
            return ExitCode::FAILURE;
        }
    };
    let mut stdout = std::io::stdout().lock();
    let _ = stdout.write_all(&output.stdout);
    let _ = stdout.flush();
    let mut stderr = std::io::stderr().lock();
    let _ = stderr.write_all(&output.stderr);
    let _ = stderr.flush();
    let found_updates = plan.reports_updates_with_status_one()
        && output.status.code() == Some(1)
        && !output.stdout.is_empty();
    if output.status.success() || found_updates {
        ExitCode::SUCCESS
    } else {
        eprintln!("{} failed: {}", plan.executable(), output.status);
        output
            .status
            .code()
            .and_then(|code| u8::try_from(code).ok())
            .map_or(ExitCode::FAILURE, ExitCode::from)
    }
}
