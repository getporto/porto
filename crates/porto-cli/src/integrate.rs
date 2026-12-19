use std::{
    io::{self, BufRead, IsTerminal, Read, Write},
    path::{Path, PathBuf},
    process::ExitCode,
};

use porto_core::integration::{
    ArtisanStep, IntegrationPlan, Operation, RecipeColor, RecipeSource, Verification,
};
use porto_recipes::filament_laravel::{self, UserCredentials};
use porto_recipes::nextjs;

#[derive(clap::Args)]
pub struct Args {
    /// Canonical integration package or recipe alias
    package: String,
    /// Select a local JSON recipe instead of the bundled catalog
    #[arg(long, conflicts_with = "remote")]
    recipe: Option<PathBuf>,
    /// Download a recipe from a signed remote registry; omit URL to use the official GitHub catalog
    #[arg(long, num_args = 0..=1, default_missing_value = porto_registry::OFFICIAL_REGISTRY_URL, conflicts_with = "recipe")]
    remote: Option<String>,
    /// Trusted Ed25519 public key for the remote registry
    #[arg(long, requires = "remote")]
    public_key: Option<String>,
    /// Use the previously verified remote registry cache without network access
    #[arg(long, requires = "remote")]
    offline: bool,
    /// Preview the plan without writing files or starting native tools
    #[arg(long)]
    dry_run: bool,
    /// Approve the dependency plan and skip unselected optional steps
    #[arg(long)]
    yes: bool,
    /// Approve the Filament panel installer
    #[arg(long)]
    install_panel: bool,
    /// Approve pending Laravel or Prisma migrations against the configured database
    #[arg(long)]
    migrate: bool,
    /// Approve creation of a Filament admin user
    #[arg(long)]
    create_user: bool,
    /// Name for scripted Filament user creation
    #[arg(long, requires = "password_stdin")]
    user_name: Option<String>,
    /// Email for scripted Filament user creation
    #[arg(long, requires = "password_stdin")]
    user_email: Option<String>,
    /// Read one password line from stdin for scripted Filament user creation
    #[arg(long, requires_all = ["yes", "create_user", "user_name", "user_email"])]
    password_stdin: bool,
}

pub fn run(root: &Path, args: Args) -> ExitCode {
    let preferred_frameworks = porto_recipes::preferred_frameworks(root);
    let plan = if let Some(url) = args.remote.as_deref() {
        porto_registry::resolve_public_key(url, args.public_key.as_deref()).and_then(|public_key| {
            porto_registry::load_remote(url, &public_key, args.offline).and_then(|bundle| {
                let recipe = bundle.recipe_for(&args.package, &preferred_frameworks)?;
                porto_recipes::plan_with_content(root, &args.package, recipe)
            })
        })
    } else {
        porto_recipes::plan_with_recipe(root, &args.package, args.recipe.as_deref())
    };
    let plan = match plan {
        Ok(plan) => plan,
        Err(error) => {
            eprintln!("Cannot plan integration: {error}");
            return ExitCode::FAILURE;
        }
    };
    let laravel = plan.framework == "Laravel PHP";
    let dashild = plan.recipe.starts_with("dashild");
    let laravel_only = args.install_panel
        || args.create_user
        || args.user_name.is_some()
        || args.user_email.is_some()
        || args.password_stdin;
    if !laravel && laravel_only {
        eprintln!("These approval flags are currently supported only for Laravel PHP recipes.");
        return ExitCode::FAILURE;
    }
    if !laravel && !dashild && args.migrate {
        eprintln!(
            "--migrate is currently supported only for Laravel PHP and Next.js Dashild recipes."
        );
        return ExitCode::FAILURE;
    }
    print_plan(&plan);
    if args.dry_run || plan.operations.is_empty() {
        println!("\nNo files were modified and no commands were executed.");
        return ExitCode::SUCCESS;
    }
    if laravel {
        return match apply_filament(&plan, args) {
            Ok(()) => ExitCode::SUCCESS,
            Err(error) => {
                eprintln!("{error}");
                ExitCode::FAILURE
            }
        };
    }
    if dashild {
        return match apply_dashild(&plan, args) {
            Ok(()) => ExitCode::SUCCESS,
            Err(error) => {
                eprintln!("{error}");
                ExitCode::FAILURE
            }
        };
    }

    let applied = if args.yes {
        porto_recipes::apply(&plan)
    } else {
        approve().and_then(|()| porto_recipes::apply(&plan))
    };
    match applied {
        Ok(paths) => {
            if !paths.is_empty() {
                println!("\nRecipe files updated: {}", paths.join(", "));
            }
            println!(
                "Integration verified: dependencies are declared and the supported files are configured."
            );
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("{error}");
            ExitCode::FAILURE
        }
    }
}

fn apply_dashild(plan: &IntegrationPlan, args: Args) -> Result<(), String> {
    let required = plan
        .operations
        .iter()
        .any(|operation| !matches!(operation, Operation::PrismaMigrateDeploy { .. }));
    let has_migrate = plan
        .operations
        .iter()
        .any(|operation| matches!(operation, Operation::PrismaMigrateDeploy { .. }));
    if args.migrate && !has_migrate {
        return Err(
            "This recipe does not offer the Prisma migration step. No operations were applied."
                .into(),
        );
    }
    if (required || args.migrate) && !args.yes {
        if !io::stdin().is_terminal() || !io::stderr().is_terminal() {
            return Err("Applying an integration requires an interactive terminal. Use --dry-run to preview without applying, or --yes with explicit Dashild flags.".into());
        }
        if !ask("\nApply this Dashild integration plan?")? {
            return Err("Integration cancelled. No operations were applied.".into());
        }
    }
    let migrate = if args.migrate {
        true
    } else if args.yes {
        false
    } else if has_migrate {
        ask("Do you want to run pending Prisma migrations against the configured database?")?
    } else {
        false
    };
    nextjs::apply(plan, migrate)?;
    if migrate {
        println!("Dashild integration verified. Prisma migrations were applied as approved.");
    } else {
        println!(
            "Dashild integration verified. Pending database migrations and user bootstrap remain separate."
        );
    }
    Ok(())
}

fn apply_filament(plan: &IntegrationPlan, args: Args) -> Result<(), String> {
    if !args.yes && !ask("\nInstall the required dependencies or proceed with Laravel setup?")? {
        return Err("Integration cancelled. No operations were applied.".into());
    }
    let mut selected = Vec::new();
    for (step, enabled) in [
        (ArtisanStep::InstallPanel, args.install_panel),
        (ArtisanStep::Migrate, args.migrate),
        (ArtisanStep::CreateUser, args.create_user),
    ] {
        if !plan.operations.contains(&Operation::Artisan(step)) {
            if enabled && step == ArtisanStep::InstallPanel {
                println!("No panel installer pending; skipping this step.");
            } else if enabled {
                return Err(format!(
                    "This recipe does not offer the step to {}.",
                    step.label()
                ));
            }
            continue;
        }
        if enabled || (!args.yes && ask(&format!("Do you want to {}?", step.label()))?) {
            selected.push(step);
        }
    }
    if args.yes && selected.contains(&ArtisanStep::CreateUser) && !args.password_stdin {
        return Err("Scripted user creation requires --user-name, --user-email and --password-stdin. No operations were applied.".into());
    }
    let credentials = if args.password_stdin {
        let mut password = String::new();
        io::stdin()
            .lock()
            .take(1026)
            .read_line(&mut password)
            .map_err(|_| "Could not read the password from stdin.")?;
        if password.ends_with('\n') {
            password.pop();
            if password.ends_with('\r') {
                password.pop();
            }
        }
        if password.len() > 1024 || password.chars().count() < 8 {
            return Err("Provide a password between 8 characters and 1024 bytes. No operations were applied.".into());
        }
        let name = args.user_name.unwrap_or_default();
        let email = args.user_email.unwrap_or_default();
        if name.trim().is_empty()
            || email
                .split_once('@')
                .is_none_or(|(local, domain)| local.is_empty() || domain.is_empty())
            || name.chars().any(char::is_control)
            || email
                .chars()
                .any(|character| character.is_whitespace() || character.is_control())
        {
            return Err(
                "Provide a nonempty name and a valid email address. No operations were applied."
                    .into(),
            );
        }
        Some(UserCredentials {
            name,
            email,
            password,
        })
    } else {
        None
    };
    filament_laravel::apply(plan, &selected, credentials.as_ref())?;
    println!("Laravel integration plan finished. Unapproved optional steps were skipped.");
    Ok(())
}

fn ask(question: &str) -> Result<bool, String> {
    if !io::stdin().is_terminal() || !io::stderr().is_terminal() {
        return Err(
            "Use an interactive terminal, --dry-run, or --yes with explicit Filament step flags."
                .into(),
        );
    }
    io::stdout().flush().map_err(|error| error.to_string())?;
    eprint!("{question} [y/N] ");
    io::stderr().flush().map_err(|error| error.to_string())?;
    let mut answer = String::new();
    if io::stdin()
        .read_line(&mut answer)
        .map_err(|error| error.to_string())?
        == 0
    {
        return Err("Integration cancelled. No operations were applied.".into());
    }
    Ok(matches!(answer.trim(), "yes" | "y" | "Y" | "YES"))
}

fn approve() -> Result<(), String> {
    if !io::stdin().is_terminal() || !io::stderr().is_terminal() {
        return Err("Applying an integration requires an interactive terminal. Use --dry-run to preview without applying.".into());
    }
    io::stdout().flush().map_err(|error| error.to_string())?;
    eprint!("\nApply this plan? Type 'yes' to confirm: ");
    io::stderr().flush().map_err(|error| error.to_string())?;
    let mut answer = String::new();
    io::stdin()
        .read_line(&mut answer)
        .map_err(|error| error.to_string())?;
    if answer.trim() == "yes" {
        Ok(())
    } else {
        Err("Integration cancelled. No operations were applied.".into())
    }
}

pub(crate) fn print_plan(plan: &IntegrationPlan) {
    if let Some(presentation) = &plan.presentation {
        let color = presentation.color.filter(|_| {
            io::stdout().is_terminal()
                && std::env::var_os("NO_COLOR").is_none()
                && std::env::var_os("TERM").as_deref() != Some(std::ffi::OsStr::new("dumb"))
        });
        for line in std::iter::once(&presentation.title).chain(&presentation.art) {
            if let Some(color) = color {
                let ansi = match color {
                    RecipeColor::Red => 31,
                    RecipeColor::Green => 32,
                    RecipeColor::Yellow => 33,
                    RecipeColor::Blue => 34,
                    RecipeColor::Magenta => 35,
                    RecipeColor::Cyan => 36,
                };
                println!("\x1b[{ansi}m{line}\x1b[0m");
            } else {
                println!("{line}");
            }
        }
    }
    println!("Integration plan");
    println!("Project: {}", plan.root.display());
    match &plan.recipe_source {
        RecipeSource::Bundled => {
            println!("Recipe: {}@{} (built-in)", plan.recipe, plan.recipe_version);
        }
        RecipeSource::Local(source) => println!(
            "Recipe: {}@{} (local file: {:?})",
            plan.recipe, plan.recipe_version, source
        ),
        RecipeSource::Remote => println!(
            "Recipe: {}@{} (verified remote registry)",
            plan.recipe, plan.recipe_version
        ),
    }
    println!(
        "Framework: {} ({})",
        plan.framework, plan.framework_requirement,
    );
    println!("Package manager: {}", plan.manager);
    if !plan.notes.is_empty() {
        println!("\nNotes:");
        for note in &plan.notes {
            println!("  {note}");
        }
    }

    println!("\nPlanned operations:");
    if plan.operations.is_empty() {
        println!("  No changes needed in the supported files and dependency declarations.");
    }
    for operation in &plan.operations {
        match operation {
            Operation::NativeInstall { executable, args } => {
                println!("  Run in project: {executable} {}", args.join(" "));
                match plan.manager {
                    "composer" => println!(
                        "    May contact registries and update native files; Composer scripts and plugins are disabled."
                    ),
                    "cargo" => println!(
                        "    May contact registries and update Cargo.toml and Cargo.lock; no build is run."
                    ),
                    "go" => {
                        println!("    May contact module proxies and update go.mod and go.sum.")
                    }
                    _ => println!(
                        "    May contact registries, update native files, and run lifecycle scripts."
                    ),
                }
            }
            Operation::Artisan(step) => {
                println!(
                    "  Optional (approval required): php {}",
                    step.args().join(" ")
                );
                println!("    {}", step.label());
                if *step == ArtisanStep::InstallPanel {
                    println!(
                        "    First run: php {}",
                        filament_laravel::DISCOVER_PACKAGES.join(" ")
                    );
                }
            }
            Operation::CreateFile { path, content } => {
                println!("  Create {path}");
                print_lines('+', content);
            }
            Operation::ReplacePrefix {
                path,
                before,
                after,
                ..
            } => {
                println!("  Edit {path} (start of file)");
                print_lines('-', before);
                print_lines('+', after);
            }
            Operation::AppendFile { path, appended, .. } => {
                println!("  Append to {path}");
                print_lines('+', appended);
            }
            Operation::PrismaGenerate { executable, args } => {
                println!("  Run in project: {executable} {}", args.join(" "));
                println!(
                    "    Regenerates the Prisma client and Dashild metadata with the project's Prisma CLI."
                );
            }
            Operation::DashildInit {
                executable,
                args,
                better_auth,
                creates,
                updates,
            } => {
                println!("  Run in project: {executable} {}", args.join(" "));
                println!(
                    "    Uses the project's installed Dashild CLI to write the {}.",
                    if *better_auth {
                        "Better Auth panel"
                    } else {
                        "panel wired to your own authentication"
                    }
                );
                println!("    Creates:");
                for path in creates {
                    println!("      {path}");
                }
                println!("    Updates:");
                for path in updates {
                    println!("      {path}");
                }
            }
            Operation::PrismaMigrateDeploy { executable, args } => {
                println!(
                    "  Optional (approval required): {executable} {}",
                    args.join(" ")
                );
                println!("    Apply pending Prisma migrations against the configured database.");
            }
        }
    }

    println!("\nVerification (planned, not run):");
    for check in &plan.verification {
        match check {
            Verification::DependencyDeclared {
                package,
                constraint,
            } => {
                println!(
                    "  Confirm {package} is declared with a compatible {constraint} constraint."
                );
            }
            Verification::FileContains { path, text } => {
                println!("  Check {path} for: {text}");
            }
            Verification::FilamentLoginRoute => {
                println!(
                    "  Check the admin login route after panel installation and before user creation."
                );
            }
            Verification::PrismaMetadata { path } => {
                println!("  Check generated Dashild metadata at {path}.");
            }
            Verification::DashildDoctor => {
                println!(
                    "  Run Dashild doctor diagnostics when resource files exist and require a clean report."
                );
            }
        }
    }
}

fn print_lines(marker: char, contents: &str) {
    for line in contents.lines() {
        println!("    {marker} {line}");
    }
}
