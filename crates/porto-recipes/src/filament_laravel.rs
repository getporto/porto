use std::{
    hash::Hasher,
    io::Write,
    path::Path,
    process::{Command, Stdio},
};

use porto_core::integration::{ArtisanStep, IntegrationPlan, Operation, Verification};
use serde_json::Value;

use crate::{
    recipe::{Source, Step, satisfies},
    replan,
    tailwind_astro::{project_file, read_project_file, read_project_file_with_limit},
};

pub const DISCOVER_PACKAGES: &[&str] = &["artisan", "package:discover", "--no-interaction"];
const PROVIDER: &str = "app/Providers/Filament/AdminPanelProvider.php";
const PROVIDERS: &str = "bootstrap/providers.php";
const REGISTRATION: &str = r"App\Providers\Filament\AdminPanelProvider::class,";
const LOGIN_ROUTE: &str = "filament.admin.auth.login";
const MAX_LOCK_BYTES: u64 = 4 * 1024 * 1024;
const PROJECT_INPUTS: [&str; 5] = [
    "artisan",
    "bootstrap/app.php",
    ".env",
    "config/database.php",
    "bootstrap/cache/config.php",
];

pub struct UserCredentials {
    pub name: String,
    pub email: String,
    pub password: String,
}

pub(super) fn plan(root: &Path, source: Source) -> Result<IntegrationPlan, String> {
    let recipe = &source.recipe;
    let manifest = read_project_file(root, "composer.json")?
        .ok_or("Filament requires composer.json in an installed Laravel PHP application.")?;
    let requirements =
        serde_json::from_str::<Value>(&manifest).map_err(|_| "Cannot parse composer.json.")?;
    let require = requirements
        .get("require")
        .and_then(Value::as_object)
        .ok_or("Missing require section in composer.json.")?;
    if !require
        .get("laravel/framework")
        .is_some_and(Value::is_string)
    {
        return Err("No laravel/framework dependency declared in composer.json.".into());
    }
    let lock = read_project_file_with_limit(root, "composer.lock", MAX_LOCK_BYTES)?
        .ok_or("Missing composer.lock. Install Laravel dependencies with Composer first.")?;
    let locked = serde_json::from_str::<Value>(&lock).map_err(|_| "Cannot parse composer.lock.")?;
    let laravel = locked_version(&locked, "laravel/framework")
        .ok_or("No Laravel framework version found in composer.lock.")?;
    if !recipe.compatible(laravel.strip_prefix('v').unwrap_or(laravel)) {
        return Err(format!(
            "Recipe {} does not support locked Laravel {laravel:?}.",
            recipe.id
        ));
    }

    let mut input_fingerprints = vec![("composer.lock", Some(fingerprint(&lock)))];
    for path in PROJECT_INPUTS {
        let contents = read_project_file(root, path)?;
        if matches!(path, "artisan" | "bootstrap/app.php") && contents.is_none() {
            return Err(format!(
                "Missing {path}; select the Laravel application root."
            ));
        }
        input_fingerprints.push((path, contents.as_deref().map(fingerprint)));
    }
    project_file(root, "vendor/autoload.php")?
        .ok_or("Missing vendor/autoload.php. Install Laravel dependencies with Composer first.")?;
    let require_dev = requirements.get("require-dev").and_then(Value::as_object);
    let mut operations = Vec::new();
    let mut verification = Vec::new();
    for dev in [false, true] {
        let dependencies: Vec<_> = if dev {
            recipe.dev_dependencies_in_order().collect()
        } else {
            recipe.regular_dependencies_in_order().collect()
        };
        let mut args = vec!["require".to_owned()];
        if dev {
            args.push("--dev".into());
        }
        for (package, constraint) in dependencies {
            let declared = if dev {
                require_dev.is_some_and(|section| section.contains_key(package))
                    || require.contains_key(package)
            } else {
                require.contains_key(package)
            };
            if declared {
                if !locked_version(&locked, package).is_some_and(|version| {
                    satisfies(version.strip_prefix('v').unwrap_or(version), constraint)
                }) {
                    return Err(format!(
                        "Existing dependency {package} must be locked to a version compatible with {constraint}. Review it in Composer first."
                    ));
                }
            } else {
                args.push(format!("{package}:{constraint}"));
            }
            verification.push(Verification::DependencyDeclared {
                package: package.into(),
                constraint: constraint.into(),
            });
        }
        if args.len() > if dev { 2 } else { 1 } {
            args.extend(["--no-interaction", "--no-scripts", "--no-plugins"].map(str::to_owned));
            operations.push(Operation::NativeInstall {
                executable: "composer",
                args,
            });
        }
    }
    let installs_panel = recipe.steps.contains(&Step::FilamentInstallPanel);
    let creates_user = recipe.steps.contains(&Step::FilamentCreateUser);
    let mut registered = false;
    if installs_panel || creates_user {
        let providers = read_project_file(root, PROVIDERS)?.ok_or(
            "Missing bootstrap/providers.php; this Laravel configuration is not supported.",
        )?;
        let admin = read_project_file(root, PROVIDER)?;
        input_fingerprints.push((PROVIDERS, Some(fingerprint(&providers))));
        input_fingerprints.push((PROVIDER, admin.as_deref().map(fingerprint)));
        registered = providers.lines().any(|line| line.trim() == REGISTRATION);
        if registered != admin.is_some()
            || (!registered && providers.contains(r"Providers\Filament\"))
        {
            return Err("Existing Filament provider setup is not recognized. Review bootstrap/providers.php before retrying; Porto will not overwrite a panel.".into());
        }
        if creates_user && !registered && !installs_panel {
            return Err("A Filament user step requires an existing admin panel or a panel installation step.".into());
        }
        verification.push(Verification::FilamentLoginRoute);
    }
    for step in &recipe.steps {
        let artisan = match step {
            Step::FilamentInstallPanel if !registered => ArtisanStep::InstallPanel,
            Step::LaravelMigrate => ArtisanStep::Migrate,
            Step::FilamentCreateUser => ArtisanStep::CreateUser,
            _ => continue,
        };
        operations.push(Operation::Artisan(artisan));
    }

    Ok(IntegrationPlan {
        root: root.into(),
        recipe: recipe.id.clone(),
        recipe_version: recipe.version.clone(),
        recipe_package: recipe.package.clone(),
        recipe_source: source.source,
        recipe_input: source.input,
        presentation: recipe.presentation(),
        framework: "Laravel PHP",
        framework_requirement: format!(
            "composer.lock: {laravel}; composer.json PHP requirement: {}",
            require
                .get("php")
                .and_then(Value::as_str)
                .map_or_else(|| "not declared".into(), |version| format!("{version:?}"))
        ),
        manager: "composer",
        manifest_before: manifest,
        input_fingerprints,
        operations,
        verification,
        notes: Vec::new(),
    })
}

/// Run only the approved built-in steps. Optional database operations are never implicit.
pub fn apply(
    approved: &IntegrationPlan,
    selected: &[ArtisanStep],
    credentials: Option<&UserCredentials>,
) -> Result<(), String> {
    let root = &approved.root;
    if replan(approved)? != *approved {
        return Err("The Laravel project changed after preview. Run the integration again.".into());
    }
    if selected
        .iter()
        .any(|step| !approved.operations.contains(&Operation::Artisan(*step)))
    {
        return Err("The requested Artisan step was not part of the preview.".into());
    }
    let panel_missing = approved
        .operations
        .contains(&Operation::Artisan(ArtisanStep::InstallPanel));
    if panel_missing
        && selected.contains(&ArtisanStep::CreateUser)
        && !selected.contains(&ArtisanStep::InstallPanel)
    {
        return Err("Install the admin panel before creating its user.".into());
    }

    let mut operations = approved.operations.clone();
    let mut index = 0;
    while index < operations.len() {
        if matches!(operations[index], Operation::NativeInstall { .. }) {
            let (executable, args) = match &operations[index] {
                Operation::NativeInstall { executable, args } => (*executable, args.clone()),
                _ => unreachable!(),
            };
            run(root, executable, &args)?;
            let updated = replan(approved)?;
            let remaining = operations[index + 1..].to_vec();
            if updated.operations != remaining
                || approved.recipe_input != updated.recipe_input
                || approved.framework_requirement != updated.framework_requirement
                || approved.verification != updated.verification
                || !approved
                    .input_fingerprints
                    .iter()
                    .skip(1)
                    .eq(updated.input_fingerprints.iter().skip(1))
            {
                return Err("Composer ran, but the dependencies or Laravel inputs changed unexpectedly. No Artisan steps were run; review the project and retry.".into());
            }
            operations = updated.operations;
            index = 0;
            continue;
        }
        if let Operation::Artisan(step) = operations[index] {
            if selected.contains(&step) {
                if matches!(step, ArtisanStep::Migrate | ArtisanStep::CreateUser) {
                    verify_database_inputs(approved)?;
                }
                if step == ArtisanStep::CreateUser {
                    verify_login(root)?;
                    if let Some(credentials) = credentials {
                        create_scripted_user(root, credentials)?;
                        index += 1;
                        continue;
                    }
                }
                if step == ArtisanStep::InstallPanel {
                    run(root, "php", DISCOVER_PACKAGES)?;
                }
                run(root, "php", step.args())?;
                if step == ArtisanStep::InstallPanel {
                    verify_login(root)?;
                }
            }
        }
        index += 1;
    }
    Ok(())
}

fn verify_database_inputs(approved: &IntegrationPlan) -> Result<(), String> {
    for (path, expected) in &approved.input_fingerprints {
        if matches!(
            *path,
            ".env" | "config/database.php" | "bootstrap/cache/config.php"
        ) && read_project_file(&approved.root, path)?
            .as_deref()
            .map(fingerprint)
            != *expected
        {
            return Err("Laravel database configuration files changed after approval. No further database steps were run. Review the project and preview it again.".into());
        }
    }
    Ok(())
}

fn run(root: &Path, program: &str, args: &[impl AsRef<std::ffi::OsStr>]) -> Result<(), String> {
    let status = Command::new(program)
        .args(args)
        .current_dir(root)
        .status()
        .map_err(|error| {
            format!("Could not start {program}: {error}. Later steps were skipped.")
        })?;
    if !status.success() {
        return Err(format!(
            "{program} failed ({status}). Later steps were skipped; completed changes were kept."
        ));
    }
    Ok(())
}

fn verify_login(root: &Path) -> Result<(), String> {
    let output = Command::new("php")
        .args([
            "artisan",
            "route:list",
            "--name=filament.admin.auth.login",
            "--json",
            "--no-interaction",
        ])
        .current_dir(root)
        .output()
        .map_err(|error| format!("Could not verify the Filament login route: {error}"))?;
    let found = output.status.success()
        && serde_json::from_slice::<Vec<Value>>(&output.stdout).is_ok_and(|routes| {
            routes
                .iter()
                .any(|route| route["name"].as_str() == Some(LOGIN_ROUTE))
        });
    if !found {
        return Err("Could not verify the Filament admin login route. Check the provider registration with Artisan before retrying. Later steps were skipped.".into());
    }
    Ok(())
}

fn create_scripted_user(root: &Path, credentials: &UserCredentials) -> Result<(), String> {
    // Filament's native command accepts a password option. Construct the Artisan input
    // inside PHP so the password never appears in OS argv or the environment.
    const CREATE_USER: &str = r#"
        $data = json_decode(stream_get_contents(STDIN), true, 512, JSON_THROW_ON_ERROR);
        if (!filter_var($data['email'], FILTER_VALIDATE_EMAIL)) { exit(2); }
        require getcwd() . '/vendor/autoload.php';
        $app = require getcwd() . '/bootstrap/app.php';
        $app->make(\Illuminate\Contracts\Console\Kernel::class)->bootstrap();
        $provider = \Filament\Facades\Filament::getPanel('admin')->auth()->getProvider();
        if ($provider->retrieveByCredentials(['email' => $data['email']])) { exit(3); }
        exit($app->handleCommand(new \Symfony\Component\Console\Input\ArrayInput([
            'command' => 'make:filament-user',
            '--panel' => 'admin',
            '--name' => $data['name'],
            '--email' => $data['email'],
            '--password' => $data['password'],
            '--no-interaction' => true,
        ])));
    "#;
    let payload = serde_json::to_vec(&serde_json::json!({
        "name": credentials.name,
        "email": credentials.email,
        "password": credentials.password,
    }))
    .map_err(|_| "Could not encode the Filament user credentials.")?;
    let mut child = Command::new("php")
        .args([
            "-d",
            "display_errors=0",
            "-d",
            "zend.exception_ignore_args=1",
            "-r",
            CREATE_USER,
        ])
        .current_dir(root)
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|error| format!("Could not start Artisan user creation: {error}"))?;
    let sent = child
        .stdin
        .take()
        .ok_or("Could not open the credential pipe.")?
        .write_all(&payload);
    let status = child
        .wait()
        .map_err(|error| format!("Could not wait for Artisan user creation: {error}"))?;
    if status.code() == Some(3) {
        return Err("The Filament user already exists. No new account was created; completed changes were kept.".into());
    }
    if sent.is_err() || !status.success() {
        return Err(format!(
            "Filament user creation failed ({status}). Verify the account inputs and database; completed changes were kept."
        ));
    }
    println!("Artisan created the Filament user.");
    Ok(())
}

fn locked_version<'a>(lock: &'a Value, package: &str) -> Option<&'a str> {
    lock.get("packages")?
        .as_array()?
        .iter()
        .find(|entry| entry["name"].as_str() == Some(package))?
        .get("version")?
        .as_str()
}

// Only used to detect changes within one preview/apply session, not as a trust digest.
fn fingerprint(contents: &str) -> u64 {
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    hasher.write(contents.as_bytes());
    hasher.finish()
}
