use std::{
    fs::{self, OpenOptions},
    io::Write,
    path::PathBuf,
    process::ExitCode,
};

#[derive(clap::Args)]
pub struct Args {
    #[command(subcommand)]
    action: Action,
}

#[derive(clap::Subcommand)]
enum Action {
    /// Check recipe syntax and optionally plan it against a fixture without execution
    Validate {
        /// Local JSON recipe
        file: PathBuf,
        /// Disposable project used to check compatibility, preconditions, and the plan
        #[arg(long)]
        fixture: Option<PathBuf>,
    },
    /// Generate a static index with paths and SHA-256 digests for recipe files
    Index {
        /// Directory containing official/ or community/ recipe folders
        #[arg(long, default_value = "recipes")]
        recipes_dir: PathBuf,
        /// Write the index to this path instead of stdout
        #[arg(long)]
        output: Option<PathBuf>,
    },
    /// Build the signed-catalog payload containing validated recipe contents
    Bundle {
        /// Directory containing official/ or community/ recipe folders
        #[arg(long, default_value = "recipes")]
        recipes_dir: PathBuf,
        /// Write the bundle to this path instead of stdout
        #[arg(long)]
        output: Option<PathBuf>,
    },
    /// Sign a bundle with an Ed25519 private key file (32 bytes as hex)
    Sign {
        /// Unsigned bundle file
        #[arg(long)]
        input: PathBuf,
        /// Detached hex signature output file
        #[arg(long)]
        output: PathBuf,
        /// File containing the 32-byte seed as hex; keep it secret
        #[arg(long)]
        key_file: PathBuf,
    },
    /// Generate an Ed25519 signing key pair; writes the private key file
    Keygen {
        /// New private key file to create (32-byte seed as hex)
        #[arg(long)]
        output: PathBuf,
    },
}

pub fn run(args: Args) -> ExitCode {
    match args.action {
        Action::Validate { file, fixture } => {
            match porto_recipes::validate(&file, fixture.as_deref()) {
                Ok(validation) => {
                    println!(
                        "Valid recipe: {}@{} (schema 1)",
                        validation.id, validation.version
                    );
                    if let Some(plan) = validation.plan {
                        crate::integrate::print_plan(&plan);
                        println!(
                            "\nFixture planning passed. No files were modified and no commands were executed."
                        );
                    } else {
                        println!(
                            "Schema and capabilities checked. Pass --fixture to validate the plan against a project."
                        );
                    }
                    ExitCode::SUCCESS
                }
                Err(error) => {
                    eprintln!("Recipe validation failed: {error}");
                    ExitCode::FAILURE
                }
            }
        }
        Action::Index {
            recipes_dir,
            output,
        } => write_or_print(
            porto_recipes::registry::generate(&recipes_dir),
            output,
            "recipe index",
        ),
        Action::Bundle {
            recipes_dir,
            output,
        } => write_or_print(
            porto_registry::generate_bundle(&recipes_dir),
            output,
            "recipe bundle",
        ),
        Action::Sign {
            input,
            output,
            key_file,
        } => {
            let result = (|| -> Result<(), String> {
                let key = porto_registry::read_key_file(&key_file)?;
                let bytes = fs::read(&input)
                    .map_err(|error| format!("Cannot read bundle {}: {error}", input.display()))?;
                if bytes.len() > 4 * 1024 * 1024 {
                    return Err("Bundle exceeds 4 MiB.".into());
                }
                let signature = porto_registry::sign_bytes(&bytes, &key)?;
                fs::write(&output, format!("{signature}\n"))
                    .map_err(|error| format!("Cannot write signature: {error}"))?;
                println!("Signed {} -> {}", input.display(), output.display());
                Ok(())
            })();
            finish(result)
        }
        Action::Keygen { output } => {
            let result = (|| -> Result<(), String> {
                let (public, private) = porto_registry::generate_keypair()?;
                let mut options = OpenOptions::new();
                options.write(true).create_new(true);
                #[cfg(unix)]
                {
                    use std::os::unix::fs::OpenOptionsExt;
                    options.mode(0o600);
                }
                let mut file = options
                    .open(&output)
                    .map_err(|error| format!("Cannot create {}: {error}", output.display()))?;
                if let Err(error) = writeln!(file, "{private}") {
                    let _ = fs::remove_file(&output);
                    return Err(format!("Cannot write private key: {error}"));
                }
                println!(
                    "Private key written to {} (keep it secret)",
                    output.display()
                );
                println!("Public key (hex): {public}");
                Ok(())
            })();
            finish(result)
        }
    }
}

fn write_or_print(
    result: Result<String, String>,
    output: Option<PathBuf>,
    label: &str,
) -> ExitCode {
    match result {
        Ok(contents) => match output {
            Some(path) => match fs::write(&path, contents) {
                Ok(()) => {
                    println!("Wrote {label}: {}", path.display());
                    ExitCode::SUCCESS
                }
                Err(error) => {
                    eprintln!("Cannot write {label}: {error}");
                    ExitCode::FAILURE
                }
            },
            None => {
                print!("{contents}");
                ExitCode::SUCCESS
            }
        },
        Err(error) => {
            eprintln!("{label} generation failed: {error}");
            ExitCode::FAILURE
        }
    }
}

fn finish(result: Result<(), String>) -> ExitCode {
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("{error}");
            ExitCode::FAILURE
        }
    }
}
