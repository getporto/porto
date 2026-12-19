use std::{
    fs,
    hash::Hasher,
    path::Path,
    process::{Command, Stdio},
};

use porto_adapters::{
    JS_LOCKFILES,
    add::{Ecosystem, Manager, targets},
};
use porto_core::integration::{IntegrationPlan, Operation, Verification};
use serde_json::Value;

use crate::{
    execution::write_edit,
    recipe::{Source, Step, is_exact, satisfies},
    replan,
    tailwind_astro::{
        dependency, project_file, read_project_file, read_project_file_with_limit, scoped_path,
    },
};

const POSTCSS: &str = "postcss.config.mjs";
const POSTCSS_CONTENT: &str = "const config = {\n  plugins: {\n    \"@tailwindcss/postcss\": {},\n  },\n};\n\nexport default config;\n";
const TAILWIND_IMPORT: &str = "@import \"tailwindcss\";";
const PRISMA_SCHEMA: &str = "prisma/schema.prisma";
const DASHILD_METADATA: &str = "src/generated/dashild/dashild-metadata.json";
const DASHILD_PROVIDER: &str = "dashild-prisma-generator";
const DASHILD_OUTPUT: &str = "../src/generated/dashild";
const PRISMA_MODULE_CANDIDATES: [&str; 9] = [
    "src/lib/prisma.ts",
    "src/lib/prisma.tsx",
    "lib/prisma.ts",
    "lib/prisma.tsx",
    "src/lib/db.ts",
    "src/db.ts",
    "lib/db.ts",
    "src/prisma.ts",
    "prisma.ts",
];
const AUTH_MODELS: [&str; 4] = ["User", "Session", "Account", "Verification"];

pub(super) fn plan(root: &Path, source: Source) -> Result<IntegrationPlan, String> {
    let recipe = &source.recipe;
    let package_json = read_project_file(root, "package.json")?
        .ok_or("Next.js detection requires package.json in the selected directory.")?;
    let manifest: Value = serde_json::from_str(&package_json)
        .map_err(|_| "Cannot parse package.json as JSON.".to_owned())?;
    if !manifest.is_object() || manifest.get("workspaces").is_some() {
        return Err("The Next.js recipe requires a standalone package.json; workspace roots are not supported.".into());
    }
    if pnpm_workspace_root(root)? {
        return Err("The Next.js recipe does not support pnpm workspace roots.".into());
    }

    let projects = porto_adapters::detect(root);
    let javascript = projects
        .iter()
        .find(|project| project.ecosystem == "JavaScript")
        .ok_or("No JavaScript package manager evidence was found for this Next.js project.")?;
    let next = javascript
        .frameworks
        .iter()
        .find(|framework| framework.id == "nextjs")
        .ok_or("Next.js App Router detection requires a next dependency in package.json.")?;
    if next.router != Some("app") {
        return Err(next.warning.clone().unwrap_or_else(|| {
            "Incompatible Next.js project: an App Router directory (app/ or src/app/) is required."
                .to_owned()
        }));
    }
    if let Some(warning) = &next.warning {
        return Err(warning.clone());
    }
    let next_constraint = dependency(&manifest, "next")?
        .ok_or("Next.js App Router detection requires a next dependency in package.json.")?;
    if !recipe.compatible(next_constraint) {
        return Err(format!(
            "Recipe {} does not support the declared Next.js version {next_constraint:?}.",
            recipe.id
        ));
    }

    for (path, _) in JS_LOCKFILES {
        project_file(root, path)?;
    }
    let candidates = targets(root, Some(Ecosystem::JavaScript), None)?;
    let manager = match &candidates[0].managers[..] {
        [manager] if candidates[0].warning.is_none() => *manager,
        _ => {
            return Err(
                "Cannot choose a JavaScript package manager. Resolve packageManager and lockfile evidence before retrying."
                    .into(),
            )
        }
    };
    let dashild = recipe.steps.iter().any(|step| {
        matches!(
            step,
            Step::DashildPrismaGenerator
                | Step::DashildPrismaGenerate
                | Step::DashildInitNone
                | Step::DashildInitBetterAuth
                | Step::DashildDoctor
                | Step::DashildMigrate
        )
    });
    if dashild && manager != Manager::Pnpm {
        return Err(
            "Dashild recipes currently require pnpm evidence from packageManager or pnpm-lock.yaml."
                .into(),
        );
    }

    let mut operations = Vec::new();
    let mut verification = Vec::new();
    for dev in [false, true] {
        let dependencies: Vec<_> = if dev {
            recipe.dev_dependencies_in_order().collect()
        } else {
            recipe.regular_dependencies_in_order().collect()
        };
        let mut args = manager.add_arguments(dev, false);
        let base_len = args.len();
        let mut exact = false;
        for (package, constraint) in dependencies {
            match dependency(&manifest, package)? {
                None => {
                    exact |= is_exact(constraint);
                    args.push(format!("{package}@{constraint}"));
                }
                Some(version) if satisfies(version, constraint) => {}
                Some(_) => {
                    return Err(format!(
                        "Existing dependency {package} is incompatible with {constraint} in package.json."
                    ));
                }
            }
            verification.push(Verification::DependencyDeclared {
                package: package.into(),
                constraint: constraint.into(),
            });
        }
        if args.len() > base_len {
            if exact {
                let flag = match manager {
                    Manager::Npm | Manager::Pnpm => "--save-exact",
                    _ => "--exact",
                };
                args.insert(1, flag.into());
            }
            operations.push(Operation::NativeInstall {
                executable: manager.executable(),
                args,
            });
        }
    }

    let app_dir = if scoped_path(root, Path::new("src/app"), true)?.is_some() {
        "src/app"
    } else {
        "app"
    };
    let mut notes = Vec::new();
    for step in &recipe.steps {
        match step {
            Step::NextTailwindPostcss => {
                plan_postcss(root, &mut operations)?;
                verification.push(Verification::FileContains {
                    path: POSTCSS,
                    text: "\"@tailwindcss/postcss\": {},".into(),
                });
            }
            Step::NextTailwindStylesheet => {
                let path = if app_dir == "src/app" {
                    "src/app/globals.css"
                } else {
                    "app/globals.css"
                };
                plan_tailwind_stylesheet(root, path, &mut operations)?;
                verification.push(Verification::FileContains {
                    path,
                    text: TAILWIND_IMPORT.into(),
                });
            }
            _ => {}
        }
    }
    if dashild {
        plan_dashild(
            root,
            recipe,
            app_dir,
            &mut operations,
            &mut verification,
            &mut notes,
        )?;
    }

    let mut input_fingerprints = Vec::new();
    for path in [".env", "prisma.config.ts"] {
        let contents = read_project_file_with_limit(root, path, 256 * 1024)?;
        input_fingerprints.push((path, contents.as_deref().map(fingerprint)));
    }
    let display_app_dir = app_dir;

    Ok(IntegrationPlan {
        root: root.into(),
        recipe: recipe.id.clone(),
        recipe_version: recipe.version.clone(),
        recipe_package: recipe.package.clone(),
        recipe_source: source.source,
        recipe_input: source.input,
        presentation: recipe.presentation(),
        framework: "Next.js App Router",
        framework_requirement: format!(
            "package.json: next {next_constraint}; app: {display_app_dir}"
        ),
        manager: manager.executable(),
        manifest_before: package_json,
        input_fingerprints,
        operations,
        verification,
        notes,
    })
}

fn pnpm_workspace_root(root: &Path) -> Result<bool, String> {
    let Some(contents) = read_project_file(root, "pnpm-workspace.yaml")? else {
        return Ok(false);
    };
    Ok(contents
        .lines()
        .map(str::trim_start)
        .any(|line| line == "packages:" || line.starts_with("packages: ")))
}

fn plan_postcss(root: &Path, operations: &mut Vec<Operation>) -> Result<(), String> {
    for path in [
        "postcss.config.js",
        "postcss.config.cjs",
        "postcss.config.ts",
        "postcss.config.cts",
        "postcss.config.mts",
    ] {
        if project_file(root, path)?.is_some() {
            return Err(format!(
                "Unsupported PostCSS configuration file: {path}. Only {POSTCSS} is supported."
            ));
        }
    }
    match read_project_file(root, POSTCSS)? {
        Some(content) if content.replace("\r\n", "\n") == POSTCSS_CONTENT => Ok(()),
        Some(_) => Err(format!(
            "Conflicting PostCSS configuration: {POSTCSS} already exists. Review Tailwind CSS 4 wiring manually."
        )),
        None => {
            operations.push(Operation::CreateFile {
                path: POSTCSS,
                content: POSTCSS_CONTENT.into(),
            });
            Ok(())
        }
    }
}

fn plan_tailwind_stylesheet(
    root: &Path,
    path: &'static str,
    operations: &mut Vec<Operation>,
) -> Result<(), String> {
    let Some(content) = read_project_file(root, path)? else {
        return Err(format!(
            "Missing {path}; create a global stylesheet imported by the App Router layout before applying Tailwind."
        ));
    };
    if content.lines().any(|line| line.trim() == TAILWIND_IMPORT) {
        return Ok(());
    }
    let newline = if content.contains("\r\n") {
        "\r\n"
    } else {
        "\n"
    };
    let after = format!("{TAILWIND_IMPORT}{newline}");
    operations.push(Operation::ReplacePrefix {
        path,
        original: content,
        before: String::new(),
        after,
    });
    Ok(())
}

#[derive(Clone)]
struct SchemaBlock {
    kind: String,
    name: String,
    body: String,
}

fn plan_dashild(
    root: &Path,
    recipe: &crate::recipe::Recipe,
    app_dir: &'static str,
    operations: &mut Vec<Operation>,
    verification: &mut Vec<Verification>,
    notes: &mut Vec<String>,
) -> Result<(), String> {
    let better_auth = recipe.steps.contains(&Step::DashildInitBetterAuth);
    let has_migration = recipe.steps.contains(&Step::DashildMigrate);
    let schema = read_project_file(root, PRISMA_SCHEMA)?
        .ok_or("Dashild requires prisma/schema.prisma in the selected Next.js project.")?;
    let blocks = parse_schema_blocks(&schema);
    let datasource = blocks
        .iter()
        .find(|block| block.kind == "datasource")
        .ok_or("prisma/schema.prisma must declare a datasource for Dashild.")?;
    let database_provider = block_field(&datasource.body, "provider")
        .ok_or("prisma/schema.prisma datasource must declare a provider.")?;
    if !matches!(
        database_provider.as_str(),
        "postgresql" | "mysql" | "sqlite"
    ) {
        return Err(format!(
            "Dashild supports PostgreSQL, MySQL, or SQLite; found datasource provider {database_provider:?}."
        ));
    }
    let client_generator = blocks.iter().any(|block| {
        block.kind == "generator"
            && block_field(&block.body, "provider").as_deref() == Some("prisma-client")
    });
    if !client_generator {
        return Err("Dashild requires a Prisma generator with provider \"prisma-client\" in prisma/schema.prisma.".into());
    }
    let existing_dashild = blocks
        .iter()
        .find(|block| block.kind == "generator" && block.name == "dashild");
    let generator_configured = match existing_dashild {
        Some(block) => {
            let provider = block_field(&block.body, "provider");
            let output = block_field(&block.body, "output");
            if provider.as_deref() != Some(DASHILD_PROVIDER)
                || output.as_deref() != Some(DASHILD_OUTPUT)
            {
                return Err("Conflict in prisma/schema.prisma: an existing dashild generator has different provider or output settings. Review it manually.".into());
            }
            true
        }
        None => {
            if blocks.iter().any(|block| {
                block.kind == "generator"
                    && block_field(&block.body, "provider").as_deref() == Some(DASHILD_PROVIDER)
            }) {
                return Err("Conflict in prisma/schema.prisma: dashild-prisma-generator is already declared under another generator name.".into());
            }
            false
        }
    };
    let schema_models: Vec<String> = blocks
        .iter()
        .filter(|block| block.kind == "model")
        .map(|block| block.name.clone())
        .collect();
    let existing_auth_models: Vec<_> = AUTH_MODELS
        .iter()
        .filter(|name| schema_models.iter().any(|model| model == *name))
        .map(|name| (*name).to_owned())
        .collect();
    let prisma_module = PRISMA_MODULE_CANDIDATES
        .into_iter()
        .find_map(|candidate| match project_file(root, candidate) {
            Ok(Some(_)) => Some(Ok(candidate)),
            Ok(None) => None,
            Err(error) => Some(Err(error)),
        })
        .transpose()?
        .ok_or("Dashild requires a Prisma client module (for example src/lib/prisma.ts) before integration.")?;
    let _ = prisma_module;

    let lib_dir = if scoped_path(root, Path::new("src/lib"), true)?.is_some() {
        "src/lib"
    } else if scoped_path(root, Path::new("lib"), true)?.is_some() {
        "lib"
    } else if app_dir == "src/app" {
        "src/lib"
    } else {
        "lib"
    };
    let components_dir = if scoped_path(root, Path::new("src/components"), true)?.is_some() {
        "src/components"
    } else if scoped_path(root, Path::new("components"), true)?.is_some() {
        "components"
    } else if app_dir == "src/app" {
        "src/components"
    } else {
        "components"
    };
    let route = format!("{app_dir}/admin/[[...dashild]]/page.tsx");
    let route_conflict = format!("{app_dir}/admin/page.tsx");
    if project_file(root, &route_conflict)?.is_some() {
        return Err(format!(
            "Collision: {route_conflict} already exists, so the Dashild panel route /admin is unavailable. Move or rename that page before integrating."
        ));
    }
    let mut creates = vec![
        "src/dashild/panel.ts".to_owned(),
        "src/dashild/policies.ts".to_owned(),
        "src/dashild/actions/index.ts".to_owned(),
        "src/dashild/icons.tsx".to_owned(),
        "src/dashild/runtime.ts".to_owned(),
        "src/dashild/server.ts".to_owned(),
        format!("{lib_dir}/safe-redirect.ts"),
        "src/dashild/registry.tsx".to_owned(),
        route.clone(),
    ];
    let mut updates = vec!["package.json".to_owned()];
    if better_auth {
        creates.extend([
            format!("{lib_dir}/auth.ts"),
            format!("{lib_dir}/auth-client.ts"),
            format!("{lib_dir}/auth-actions.ts"),
            format!("{lib_dir}/email.ts"),
            format!("{lib_dir}/session.ts"),
            format!("{app_dir}/api/auth/[...all]/route.ts"),
            format!("{app_dir}/login/page.tsx"),
            format!("{app_dir}/signup/page.tsx"),
            format!("{app_dir}/forgot-password/page.tsx"),
            format!("{app_dir}/reset-password/page.tsx"),
            format!("{components_dir}/dashild/login-form.tsx"),
            format!("{components_dir}/dashild/signup-form.tsx"),
            format!("{components_dir}/dashild/forgot-password-form.tsx"),
            format!("{components_dir}/dashild/reset-password-form.tsx"),
        ]);
        updates.push(PRISMA_SCHEMA.to_owned());
        updates.push(".env.example".to_owned());
    }

    let mut existing = Vec::new();
    for path in &creates {
        if project_file(root, path)?.is_some() {
            existing.push(path.clone());
        }
    }
    let all_exist = existing.len() == creates.len();
    if !existing.is_empty() && !all_exist {
        return Err(format!(
            "Collision: existing files overlap Dashild integration outputs ({}). Porto will not overwrite panel, auth, or Prisma files; move or remove them first.",
            existing.join(", ")
        ));
    }
    if !all_exist && better_auth && !existing_auth_models.is_empty() {
        return Err(format!(
            "Collision in prisma/schema.prisma: existing auth models ({}) overlap with Dashild Better Auth models. Porto will not modify existing auth models; connect your authentication manually.",
            existing_auth_models.join(", ")
        ));
    }
    let mut complete_init = all_exist;
    if complete_init {
        let mut missing_markers = Vec::new();
        let mut glue = vec![
            "src/dashild/panel.ts".to_owned(),
            "src/dashild/policies.ts".to_owned(),
            "src/dashild/actions/index.ts".to_owned(),
            "src/dashild/icons.tsx".to_owned(),
            "src/dashild/runtime.ts".to_owned(),
            "src/dashild/server.ts".to_owned(),
            "src/dashild/registry.tsx".to_owned(),
            route.clone(),
        ];
        if better_auth {
            glue.push(format!("{lib_dir}/session.ts"));
            glue.push(format!("{lib_dir}/auth-actions.ts"));
        }
        for path in glue {
            if !read_project_file(root, &path)?
                .is_some_and(|content| content.contains("// dashild:generated"))
            {
                missing_markers.push(path);
            }
        }
        if !missing_markers.is_empty() {
            return Err(format!(
                "Collision: existing files overlap Dashild integration outputs without Dashild's generated marker ({}). Porto will not overwrite panel, auth, or Prisma files.",
                missing_markers.join(", ")
            ));
        }
        if !generator_configured {
            return Err(
                "Conflict: Dashild panel files exist but prisma/schema.prisma does not define the expected dashild generator. Review the project manually.".into(),
            );
        }
        if better_auth
            && !AUTH_MODELS
                .iter()
                .all(|name| schema_models.iter().any(|model| model == name))
        {
            return Err(
                "Conflict: Dashild Better Auth files exist but prisma/schema.prisma is missing one or more Better Auth models. Review the project manually."
                    .into(),
            );
        }
        complete_init = true;
    }

    let metadata_raw = read_project_file(root, DASHILD_METADATA)?;
    if !generator_configured && metadata_raw.is_some() {
        return Err(format!(
            "Collision: {DASHILD_METADATA} already exists without a dashild generator in {PRISMA_SCHEMA}. Review the Prisma output before integrating."
        ));
    }
    let metadata = metadata_raw.as_deref().and_then(parse_metadata);
    let metadata_ready = metadata.is_some();
    let metadata_auth_ready = metadata.as_ref().is_some_and(|models| {
        AUTH_MODELS
            .iter()
            .all(|name| models.iter().any(|model| model == name))
    });

    if !complete_init {
        if !generator_configured {
            let newline = if schema.contains("\r\n") {
                "\r\n"
            } else {
                "\n"
            };
            let block = format!(
                "generator dashild {{{newline}  provider = \"{DASHILD_PROVIDER}\"{newline}  output   = \"{DASHILD_OUTPUT}\"{newline}}}{newline}"
            );
            let separator = if schema.ends_with("\r\n\r\n") || schema.ends_with("\n\n") {
                ""
            } else if schema.ends_with('\n') {
                "\n"
            } else {
                "\n\n"
            };
            let appended = format!("{separator}{block}").replace('\n', newline);
            operations.push(Operation::AppendFile {
                path: PRISMA_SCHEMA,
                original: schema.clone(),
                appended,
            });
            operations.push(prisma_generate());
        } else if !metadata_ready {
            operations.push(prisma_generate());
        }
        let auth = if better_auth { "better-auth" } else { "none" };
        operations.push(Operation::DashildInit {
            executable: "pnpm",
            args: vec![
                "exec".into(),
                "dashild".into(),
                "init".into(),
                "--auth".into(),
                auth.into(),
                "--path".into(),
                "/admin".into(),
                "--yes".into(),
            ],
            better_auth,
            creates,
            updates,
        });
        if better_auth {
            operations.push(prisma_generate());
        }
    } else if !metadata_ready || (better_auth && !metadata_auth_ready) {
        operations.push(prisma_generate());
    }

    verification.push(Verification::PrismaMetadata {
        path: DASHILD_METADATA,
    });
    verification.push(Verification::FileContains {
        path: "src/dashild/panel.ts",
        text: "// dashild:generated".into(),
    });
    if better_auth {
        verification.push(Verification::FileContains {
            path: PRISMA_SCHEMA,
            text: "model User {".into(),
        });
        verification.push(Verification::FileContains {
            path: PRISMA_SCHEMA,
            text: "model Session {".into(),
        });
    }
    verification.push(Verification::DashildDoctor);
    if has_migration {
        operations.push(Operation::PrismaMigrateDeploy {
            executable: "pnpm",
            args: vec![
                "exec".into(),
                "prisma".into(),
                "migrate".into(),
                "deploy".into(),
            ],
        });
    }
    notes.push(
        "Dashild init writes a `dashild` script into package.json while preserving existing dependencies and scripts. Dependency and lockfile changes are delegated to pnpm."
            .into(),
    );
    notes.push(
        "Set DATABASE_URL before Prisma generation; the recipe never reads, creates, or modifies `.env` credentials."
            .into(),
    );
    notes.push(
        "Database migrations and user bootstrap are separate: pass --migrate to authorize pending Prisma migrations, and create users through your application's authentication flow."
            .into(),
    );
    if better_auth {
        notes.push(
            "Dashild init appends missing Better Auth keys to `.env.example` and Better Auth models to `prisma/schema.prisma`; it never writes `.env`."
                .into(),
        );
    }
    Ok(())
}

fn prisma_generate() -> Operation {
    Operation::PrismaGenerate {
        executable: "pnpm",
        args: vec!["exec".into(), "prisma".into(), "generate".into()],
    }
}

fn parse_schema_blocks(schema: &str) -> Vec<SchemaBlock> {
    let mut blocks = Vec::new();
    let mut current: Option<(String, String, Vec<String>, i32)> = None;
    for raw_line in schema.lines() {
        let line = raw_line.split("//").next().unwrap_or("").trim_end();
        if let Some((_, _, body, depth)) = current.as_mut() {
            body.push(line.to_owned());
            *depth += line.matches('{').count() as i32 - line.matches('}').count() as i32;
            if *depth <= 0 {
                let (kind, name, body, _) = current.take().expect("active block");
                blocks.push(SchemaBlock {
                    kind,
                    name,
                    body: body.join("\n"),
                });
            }
            continue;
        }
        let trimmed = line.trim_start();
        let Some((kind, rest)) = ["datasource", "generator", "model", "enum"]
            .into_iter()
            .find_map(|kind| {
                trimmed
                    .strip_prefix(&format!("{kind} "))
                    .map(|rest| (kind, rest))
            })
        else {
            continue;
        };
        let name = rest
            .split(|character: char| character.is_whitespace() || character == '{')
            .next()
            .unwrap_or("")
            .to_owned();
        if name.is_empty() {
            continue;
        }
        let depth = line.matches('{').count() as i32 - line.matches('}').count() as i32;
        if depth <= 0 {
            continue;
        }
        current = Some((kind.to_owned(), name, vec![line.to_owned()], depth));
    }
    blocks
}

fn block_field(body: &str, key: &str) -> Option<String> {
    for line in body.lines() {
        let trimmed = line.trim_start();
        let Some(rest) = trimmed.strip_prefix(key) else {
            continue;
        };
        let rest = rest.trim_start();
        let Some(rest) = rest.strip_prefix('=') else {
            continue;
        };
        let rest = rest.trim_start();
        let value = if let Some(rest) = rest.strip_prefix('"') {
            rest.split('"').next()?
        } else {
            rest.split(|character: char| character.is_whitespace() || character == ',')
                .next()
                .unwrap_or("")
        };
        if !value.is_empty() {
            return Some(value.to_owned());
        }
    }
    None
}

fn parse_metadata(raw: &str) -> Option<Vec<String>> {
    let value: Value = serde_json::from_str(raw).ok()?;
    if value.get("formatVersion")?.as_u64()? != 1 {
        return None;
    }
    let models = value.get("models")?.as_array()?;
    Some(
        models
            .iter()
            .filter_map(|model| model.get("name")?.as_str().map(str::to_owned))
            .collect(),
    )
}

fn fingerprint(contents: &str) -> u64 {
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    hasher.write(contents.as_bytes());
    hasher.finish()
}

/// Apply the approved Next.js Dashild plan. Migrations run only when explicitly selected.
pub fn apply(approved: &IntegrationPlan, selected_migrate: bool) -> Result<(), String> {
    let root = &approved.root;
    let current =
        replan(approved).map_err(|error| format!("Cannot revalidate the plan: {error}"))?;
    if current != *approved {
        return Err("The project changed after preview. Run the integration again.".into());
    }
    let mut required = approved.operations.clone();
    let optional = if matches!(required.last(), Some(Operation::PrismaMigrateDeploy { .. })) {
        required.pop()
    } else {
        None
    };
    if selected_migrate && optional.is_none() {
        return Err("The requested Prisma migration step was not part of the preview.".into());
    }

    let mut index = 0;
    while index < required.len() {
        let operation = required[index].clone();
        match &operation {
            Operation::NativeInstall { executable, args } => {
                run_quiet(root, executable, args)?;
            }
            Operation::CreateFile { .. }
            | Operation::ReplacePrefix { .. }
            | Operation::AppendFile { .. } => {
                write_edit(root, &operation)?;
            }
            Operation::PrismaGenerate { executable, args } => {
                run_inherit(root, executable, args, "Prisma generate")?;
            }
            Operation::DashildInit {
                executable, args, ..
            } => {
                run_inherit(root, executable, args, "Dashild init")?;
            }
            Operation::PrismaMigrateDeploy { .. } | Operation::Artisan(_) => {
                return Err(
                    "Unexpected optional operation during the required operation phase.".into(),
                );
            }
        }
        let updated = replan(approved).map_err(|error| {
            format!(
                "Operation finished, but revalidation failed: {error} Review changes and run --dry-run before retrying."
            )
        })?;
        let mut expected = required[index + 1..].to_vec();
        if let Some(optional) = &optional {
            expected.push(optional.clone());
        }
        if updated.operations != expected
            || updated.recipe_input != approved.recipe_input
            || updated.manager != approved.manager
            || updated.framework_requirement != approved.framework_requirement
            || updated.verification != approved.verification
            || updated.input_fingerprints != approved.input_fingerprints
        {
            return Err("The operation completed, but project state no longer matches the approved plan. Review changes and run --dry-run before retrying.".into());
        }
        index += 1;
    }

    if selected_migrate {
        if let Some(Operation::PrismaMigrateDeploy { executable, args }) = &optional {
            run_inherit(root, executable, args, "Prisma migrate deploy")?;
        }
    }
    verify(root, &approved.verification)?;
    Ok(())
}

fn run_quiet(root: &Path, executable: &str, args: &[String]) -> Result<(), String> {
    let status = Command::new(executable)
        .args(args)
        .current_dir(root)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .map_err(|error| {
            format!("Could not start {executable}: {error}. No later operations were run.")
        })?;
    if !status.success() {
        return Err(format!(
            "{executable} failed ({status}). No later operations were run; inspect native changes and retry."
        ));
    }
    Ok(())
}

fn run_inherit(root: &Path, executable: &str, args: &[String], label: &str) -> Result<(), String> {
    let status = Command::new(executable)
        .args(args)
        .current_dir(root)
        .stdin(Stdio::null())
        .status()
        .map_err(|error| {
            format!("Could not start {executable} for {label}: {error}. Later steps were skipped.")
        })?;
    if !status.success() {
        return Err(format!(
            "{label} failed ({status}). Later steps were skipped; completed changes were kept."
        ));
    }
    Ok(())
}

fn verify(root: &Path, checks: &[Verification]) -> Result<(), String> {
    for check in checks {
        match check {
            Verification::DependencyDeclared { .. } | Verification::FilamentLoginRoute => {}
            Verification::FileContains { path, text } => {
                if !read_project_file(root, path)?.is_some_and(|content| content.contains(text)) {
                    return Err(format!(
                        "Verification failed: {path} does not contain the expected {text:?}."
                    ));
                }
            }
            Verification::PrismaMetadata { path } => {
                let raw = read_project_file(root, path)?
                    .ok_or_else(|| format!("Verification failed: {path} was not generated."))?;
                if parse_metadata(&raw).is_none() {
                    return Err(format!(
                        "Verification failed: {path} is not valid Dashild metadata (formatVersion 1)."
                    ));
                }
            }
            Verification::DashildDoctor => {
                let Some(resources) = scoped_path(root, Path::new("src/dashild/resources"), true)?
                else {
                    println!("Dashild diagnostics skipped: no resource files exist yet.");
                    continue;
                };
                let has_resources = fs::read_dir(&resources)
                    .map_err(|error| format!("Cannot inspect Dashild resources: {error}"))?
                    .filter_map(Result::ok)
                    .any(|entry| {
                        let name = entry.file_name();
                        let name = name.to_string_lossy();
                        entry.file_type().is_ok_and(|kind| kind.is_file())
                            && name.ends_with(".ts")
                            && !name.ends_with(".d.ts")
                    });
                if !has_resources {
                    println!("Dashild diagnostics skipped: no resource files exist yet.");
                    continue;
                }
                let output = Command::new("pnpm")
                    .args(["exec", "dashild", "doctor", "--json"])
                    .current_dir(root)
                    .output()
                    .map_err(|error| format!("Could not run Dashild diagnostics: {error}"))?;
                let report: Value = serde_json::from_slice(&output.stdout).map_err(|_| {
                    "Verification failed: dashild doctor did not return JSON diagnostics."
                        .to_owned()
                })?;
                if !output.status.success()
                    || report.get("ok").and_then(Value::as_bool) != Some(true)
                {
                    return Err(
                        "Verification failed: dashild doctor reported diagnostics that need attention."
                            .into(),
                    );
                }
            }
        }
    }
    Ok(())
}
