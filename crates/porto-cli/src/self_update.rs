use std::{
    io::{self, IsTerminal, Write},
    process::{Command, ExitCode},
};

use porto_registry::{latest_porto_release, release_version};

#[derive(clap::Args)]
pub struct Args {
    /// Check for a newer release without changing anything
    #[arg(long, conflicts_with_all = ["dry_run", "yes"])]
    check: bool,
    /// Print the self-update command without running it
    #[arg(long, conflicts_with_all = ["check", "yes"])]
    dry_run: bool,
    /// Approve the self-update without an interactive prompt
    #[arg(long, conflicts_with_all = ["check", "dry_run"])]
    yes: bool,
}

pub fn run(args: Args) -> ExitCode {
    let current = env!("CARGO_PKG_VERSION");
    let release = match latest_porto_release() {
        Ok(release) => release,
        Err(error) => {
            eprintln!("Cannot check for Porto updates: {error}");
            return ExitCode::FAILURE;
        }
    };
    let latest_version = release_version(&release.tag);
    let current_version = release_version(&format!("v{current}"));
    let (Some(latest_version), Some(current_version)) = (latest_version, current_version) else {
        eprintln!(
            "Cannot compare Porto versions: current {current:?}, latest {:?}.",
            release.tag
        );
        return ExitCode::FAILURE;
    };
    if latest_version <= current_version {
        println!(
            "Porto is up to date (current {current}, latest {}).",
            release.tag
        );
        return ExitCode::SUCCESS;
    }
    if args.check {
        println!("Update available: {current} -> {}", release.tag);
        println!("Commit: {}", release.commit);
        return ExitCode::SUCCESS;
    }

    let command = [
        "cargo",
        "install",
        "--git",
        "https://github.com/getporto/porto.git",
        "--rev",
        &release.commit,
        "--locked",
        "--force",
        "porto-cli",
    ];
    let display = command.join(" ");
    if args.dry_run {
        println!("Would run: {display}");
        return ExitCode::SUCCESS;
    }
    if !args.yes {
        match confirm(&release.tag, &release.commit) {
            Ok(true) => {}
            Ok(false) => {
                eprintln!("Self-update cancelled.");
                return ExitCode::FAILURE;
            }
            Err(error) => {
                eprintln!("{error}");
                return ExitCode::FAILURE;
            }
        }
    }
    eprintln!("Running: {display}");
    match Command::new("cargo")
        .args([
            "install",
            "--git",
            "https://github.com/getporto/porto.git",
            "--rev",
            &release.commit,
            "--locked",
            "--force",
            "porto-cli",
        ])
        .status()
    {
        Ok(status) => {
            if !status.success() {
                eprintln!("cargo install failed: {status}");
            }
            status
                .code()
                .and_then(|code| u8::try_from(code).ok())
                .map_or(ExitCode::FAILURE, |code| {
                    if code == 0 {
                        println!("Self-update completed. Restart your terminal and verify with porto --version.");
                    }
                    ExitCode::from(code)
                })
        }
        Err(error) => {
            eprintln!("Could not start cargo: {error}");
            ExitCode::FAILURE
        }
    }
}

fn confirm(tag: &str, commit: &str) -> Result<bool, String> {
    if !io::stdin().is_terminal() || !io::stderr().is_terminal() {
        return Err(
            "Self-update requires an interactive terminal or --yes. It compiles Porto from the official GitHub repository at the resolved release commit."
                .into(),
        );
    }
    io::stdout().flush().map_err(|error| error.to_string())?;
    eprint!("Update Porto to {tag} (commit {commit}) using cargo install? [y/N] ");
    io::stderr().flush().map_err(|error| error.to_string())?;
    let mut answer = String::new();
    io::stdin()
        .read_line(&mut answer)
        .map_err(|error| error.to_string())?;
    Ok(matches!(answer.trim(), "yes" | "y" | "Y" | "YES"))
}
