use std::{path::Path, process::ExitCode};

use clap::ArgGroup;
use porto_adapters::list::list;

#[derive(clap::Args)]
#[command(group(ArgGroup::new("ecosystem").args(["php", "js", "rust", "go"])))]
pub struct Args {
    /// Show only PHP/Composer dependencies
    #[arg(long)]
    php: bool,
    /// Show only JavaScript dependencies
    #[arg(long)]
    js: bool,
    /// Show only Rust/Cargo dependencies
    #[arg(long)]
    rust: bool,
    /// Show only Go modules
    #[arg(long)]
    go: bool,
}

pub fn run(root: &Path, args: Args) -> ExitCode {
    let ecosystem = crate::add::selected_ecosystem(args.php, args.js, args.rust, args.go);
    let reports = match list(root, ecosystem) {
        Ok(reports) => reports,
        Err(error) => {
            eprintln!("{error}");
            return ExitCode::FAILURE;
        }
    };
    println!("Project: {}", root.display());
    if reports.is_empty() {
        println!("No supported manifests found.");
        return ExitCode::SUCCESS;
    }
    for report in reports {
        if report.sections.is_empty() {
            println!(
                "{} ({}): no direct dependencies.",
                report.ecosystem, report.source
            );
            continue;
        }
        println!("{} ({}):", report.ecosystem, report.source);
        for section in report.sections {
            println!("  {}:", section.name);
            for dependency in section.dependencies {
                println!("    {} {}", dependency.name, dependency.constraint);
            }
        }
    }
    ExitCode::SUCCESS
}
