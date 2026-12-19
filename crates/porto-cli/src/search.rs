use std::path::PathBuf;
use std::process::ExitCode;

use porto_recipes::registry;
use porto_registry::ferry::{self, FerryPackage, FerryTarget};

#[derive(clap::Args)]
#[command(group(clap::ArgGroup::new("ecosystem").args(["php", "js", "rust", "go"])))]
pub struct Args {
    /// Recipe ID, package name, alias, or framework fragment
    query: String,
    /// Select PHP recipes
    #[arg(long)]
    php: bool,
    /// Select JavaScript/TypeScript recipes
    #[arg(long)]
    js: bool,
    /// Select Rust recipes
    #[arg(long)]
    rust: bool,
    /// Select Go recipes
    #[arg(long)]
    go: bool,
    /// Filter recipes by framework (for example astro, nextjs_app_router, express, axum, gin, laravel_php)
    #[arg(long, value_name = "FRAMEWORK")]
    framework: Option<String>,
    /// Search Ferry (Laravel Go and Laravel Rust packages) directly, skipping recipe catalogs
    #[arg(long, conflicts_with_all = ["index", "remote", "public_key", "offline"])]
    ferry: bool,
    /// Read a local static recipe index instead of the bundled catalog
    #[arg(long, conflicts_with = "remote")]
    index: Option<PathBuf>,
    /// Download a signed remote recipe bundle; omit URL to use the official GitHub catalog
    #[arg(long, num_args = 0..=1, default_missing_value = porto_registry::OFFICIAL_REGISTRY_URL, conflicts_with = "index")]
    remote: Option<String>,
    /// Trusted Ed25519 public key as 64 lowercase/uppercase hex characters
    #[arg(long, requires = "remote")]
    public_key: Option<String>,
    /// Use the previously verified local cache without network access
    #[arg(long, requires = "remote")]
    offline: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum EcosystemFilter {
    Php,
    JavaScript,
    Rust,
    Go,
}

impl EcosystemFilter {
    fn label(self) -> &'static str {
        match self {
            Self::Php => "php",
            Self::JavaScript => "js",
            Self::Rust => "rust",
            Self::Go => "go",
        }
    }

    fn from_flags(php: bool, js: bool, rust: bool, go: bool) -> Option<Self> {
        match (php, js, rust, go) {
            (true, false, false, false) => Some(Self::Php),
            (false, true, false, false) => Some(Self::JavaScript),
            (false, false, true, false) => Some(Self::Rust),
            (false, false, false, true) => Some(Self::Go),
            _ => None,
        }
    }
}

#[derive(Default)]
struct Filters {
    ecosystem: Option<EcosystemFilter>,
    framework: Option<&'static str>,
}

impl Filters {
    fn matches(&self, framework: &str) -> bool {
        if self.framework.is_some_and(|wanted| wanted != framework) {
            return false;
        }
        if let Some(ecosystem) = self.ecosystem {
            if framework_ecosystem(framework) != Some(ecosystem) {
                return false;
            }
        }
        true
    }

    fn describe(&self) -> String {
        let mut parts = Vec::new();
        if let Some(ecosystem) = self.ecosystem {
            parts.push(ecosystem.label().to_owned());
        }
        if let Some(framework) = self.framework {
            parts.push(format!("framework {framework}"));
        }
        if parts.is_empty() {
            String::new()
        } else {
            format!(" with filters: {}", parts.join(", "))
        }
    }

    fn ferry_targets(&self) -> Vec<FerryTarget> {
        match self.ecosystem {
            Some(EcosystemFilter::Go) => vec![FerryTarget::Go],
            Some(EcosystemFilter::Rust) => vec![FerryTarget::Rust],
            None => vec![FerryTarget::Go, FerryTarget::Rust],
            Some(EcosystemFilter::JavaScript | EcosystemFilter::Php) => Vec::new(),
        }
    }
}

struct RecipeHit {
    id: String,
    version: String,
    package: String,
    aliases: Vec<String>,
    framework: String,
    path: String,
    sha256: String,
}

const FRAMEWORKS: &[&str] = &[
    "astro",
    "nextjs_app_router",
    "express",
    "nestjs",
    "fastify",
    "laravel_php",
    "axum",
    "actix_web",
    "rocket",
    "warp",
    "poem",
    "gin",
    "echo",
    "fiber",
    "chi",
    "gorilla_mux",
];

fn normalize_framework(value: &str) -> Result<&'static str, String> {
    let normalized = value.trim().to_ascii_lowercase();
    let canonical = match normalized.as_str() {
        "next" | "nextjs" | "next_js" | "next.js" | "nextjs_app_router" => "nextjs_app_router",
        "laravel" | "laravel_php" => "laravel_php",
        "actix" | "actix-web" | "actix_web" => "actix_web",
        "gorilla" | "gorilla-mux" | "gorilla_mux" => "gorilla_mux",
        other => FRAMEWORKS
            .iter()
            .find(|framework| **framework == other)
            .copied()
            .ok_or_else(|| {
                format!(
                    "Unknown framework {value:?}. Supported values: {}.",
                    FRAMEWORKS.join(", ")
                )
            })?,
    };
    Ok(canonical)
}

fn framework_ecosystem(framework: &str) -> Option<EcosystemFilter> {
    match framework {
        "laravel_php" => Some(EcosystemFilter::Php),
        "astro" | "nextjs_app_router" | "express" | "nestjs" | "fastify" => {
            Some(EcosystemFilter::JavaScript)
        }
        "axum" | "actix_web" | "rocket" | "warp" | "poem" => Some(EcosystemFilter::Rust),
        "gin" | "echo" | "fiber" | "chi" | "gorilla_mux" => Some(EcosystemFilter::Go),
        _ => None,
    }
}

pub fn run(args: Args) -> ExitCode {
    let query = args.query.trim();
    if query.is_empty() {
        eprintln!("Search query cannot be empty.");
        return ExitCode::FAILURE;
    }
    let filters = match build_filters(&args) {
        Ok(filters) => filters,
        Err(error) => {
            eprintln!("{error}");
            return ExitCode::FAILURE;
        }
    };
    if args.ferry {
        return run_ferry_direct(query, &filters);
    }

    let (source, hits) = if let Some(url) = args.remote.as_deref() {
        let public_key = match porto_registry::resolve_public_key(url, args.public_key.as_deref()) {
            Ok(key) => key,
            Err(error) => {
                eprintln!("Cannot load remote recipe registry: {error}");
                return ExitCode::FAILURE;
            }
        };
        let bundle = match porto_registry::load_remote(url, &public_key, args.offline) {
            Ok(bundle) => bundle,
            Err(error) => {
                eprintln!("Cannot load remote recipe registry: {error}");
                return ExitCode::FAILURE;
            }
        };
        let source = if args.offline {
            format!("verified cache ({url})")
        } else {
            format!("verified remote ({url})")
        };
        let hits: Vec<RecipeHit> = bundle
            .search(query)
            .into_iter()
            .filter(|entry| filters.matches(&entry.framework))
            .map(|entry| RecipeHit {
                id: entry.id.clone(),
                version: entry.version.clone(),
                package: entry.package.clone(),
                aliases: entry.aliases.clone(),
                framework: entry.framework.clone(),
                path: entry.path.clone(),
                sha256: entry.sha256.clone(),
            })
            .collect();
        (source, hits)
    } else {
        let index = match args
            .index
            .as_deref()
            .map_or_else(registry::built_in, registry::load)
        {
            Ok(index) => index,
            Err(error) => {
                eprintln!("Cannot read recipe index: {error}");
                return ExitCode::FAILURE;
            }
        };
        let source = if args.index.is_some() {
            "local index".to_owned()
        } else {
            "bundled index".to_owned()
        };
        let hits: Vec<RecipeHit> = registry::search(&index, query)
            .into_iter()
            .filter(|entry| filters.matches(&entry.framework))
            .map(|entry| RecipeHit {
                id: entry.id.clone(),
                version: entry.version.clone(),
                package: entry.package.clone(),
                aliases: entry.aliases.clone(),
                framework: entry.framework.clone(),
                path: entry.path.clone(),
                sha256: entry.sha256.clone(),
            })
            .collect();
        (source, hits)
    };

    if !hits.is_empty() {
        print_hits(&hits, &source);
        return ExitCode::SUCCESS;
    }
    println!(
        "No recipes found for {query:?} in the {source}{}.",
        filters.describe()
    );
    if filters.framework.is_none() {
        let targets = filters.ferry_targets();
        if !targets.is_empty() {
            println!(
                "Searching Ferry for {} packages (third-party directory; not Porto recipes)...",
                targets_label(&targets)
            );
            match ferry_search_and_print(query, &targets) {
                Ok(true) => {}
                Ok(false) => {
                    println!(
                        "No Ferry packages found for {query:?} in {}.",
                        targets_label(&targets)
                    );
                }
                Err(error) => {
                    eprintln!("Ferry lookup unavailable: {error}");
                }
            }
        }
    }
    ExitCode::SUCCESS
}

fn build_filters(args: &Args) -> Result<Filters, String> {
    let ecosystem = EcosystemFilter::from_flags(args.php, args.js, args.rust, args.go);
    let framework = args
        .framework
        .as_deref()
        .map(normalize_framework)
        .transpose()?;
    if let (Some(ecosystem), Some(framework)) = (ecosystem, framework) {
        if framework_ecosystem(framework) != Some(ecosystem) {
            return Err(format!(
                "--framework {framework} does not belong to the {} ecosystem filter.",
                ecosystem.label()
            ));
        }
    }
    Ok(Filters {
        ecosystem,
        framework,
    })
}

fn print_hits(hits: &[RecipeHit], source: &str) {
    for entry in hits {
        println!("{}@{} — package {}", entry.id, entry.version, entry.package);
        if !entry.aliases.is_empty() {
            println!("  aliases: {}", entry.aliases.join(", "));
        }
        println!("  framework: {}", entry.framework);
        println!("  recipe: {}", entry.path);
        println!("  sha256: {}", entry.sha256);
        println!("  source: {source}");
    }
}

fn run_ferry_direct(query: &str, filters: &Filters) -> ExitCode {
    if filters.framework.is_some() {
        eprintln!("--framework filters Porto recipe catalogs; use --go or --rust with --ferry.");
        return ExitCode::FAILURE;
    }
    if matches!(
        filters.ecosystem,
        Some(EcosystemFilter::JavaScript | EcosystemFilter::Php)
    ) {
        eprintln!(
            "Ferry covers Laravel Go and Laravel Rust packages; use --go or --rust with --ferry."
        );
        return ExitCode::FAILURE;
    }
    let targets = filters.ferry_targets();
    println!(
        "Ferry lookup for {query:?} ({}) — Porto recipes skipped.",
        targets_label(&targets)
    );
    match ferry_search_and_print(query, &targets) {
        Ok(true) => ExitCode::SUCCESS,
        Ok(false) => {
            println!(
                "No Ferry packages found for {query:?} in {}.",
                targets_label(&targets)
            );
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("Cannot search Ferry: {error}");
            ExitCode::FAILURE
        }
    }
}

fn ferry_search_and_print(query: &str, targets: &[FerryTarget]) -> Result<bool, String> {
    println!("Ferry results for {query:?} ({}):", targets_label(targets));
    println!(
        "  Source: Ferry third-party directory (https://ferrypkg.xyz) — not Porto recipes and never installed automatically."
    );
    if looks_like_composer_package(query) {
        let ports = ferry::lookup_composer(query, targets)?;
        if let Some(description) = ports.original_description.as_deref() {
            println!(
                "  Original PHP package: {}",
                clean_limited(description, 240)
            );
        }
        if let Some(status) = ports.status.as_deref() {
            println!(
                "  Port status: {} · port requests: {}",
                clean_limited(status, 80),
                ports.port_requests
            );
        }
        for (language, feature) in &ports.built_in {
            println!(
                "  Framework feature replacing it [{language}]: {}",
                clean_limited(feature, 240)
            );
        }
        for (language, suggestion) in &ports.instead {
            println!(
                "  Suggested alternative [{language}]: {}",
                clean_limited(suggestion, 240)
            );
        }
        if !ports.packages.is_empty() {
            for package in &ports.packages {
                print_ferry_package(package);
            }
            return Ok(true);
        }
        println!(
            "  No official or community Ferry ports listed for {}.",
            clean_limited(query, 160)
        );
        let keyword = query.split_once('/').map_or(query, |(_, name)| name);
        let alternatives = ferry::search_packages(keyword, targets)?;
        if alternatives.is_empty() {
            return Ok(false);
        }
        println!(
            "  Alternatives built for {} (not ports of {}):",
            targets_label(targets),
            clean_limited(query, 160)
        );
        for package in &alternatives {
            print_ferry_package(package);
        }
        Ok(true)
    } else {
        let packages = ferry::search_packages(query, targets)?;
        if packages.is_empty() {
            return Ok(false);
        }
        for package in &packages {
            print_ferry_package(package);
        }
        Ok(true)
    }
}

fn print_ferry_package(package: &FerryPackage) {
    let kind = if package.is_official_port() {
        "Official port".to_owned()
    } else if package.is_port() {
        match package.ported_from.as_deref() {
            Some(original) => format!("Community port of {}", clean_limited(original, 120)),
            None => "Community port".to_owned(),
        }
    } else {
        "Similar/alternative (not a port)".to_owned()
    };
    println!(
        "  {} — {} [{}]",
        clean_limited(&package.display_name(), 160),
        kind,
        clean_limited(&package.language, 24)
    );
    if let Some(description) = package.description.as_deref() {
        println!("    description: {}", clean_limited(description, 240));
    }
    if let Some(module) = package.package_id() {
        println!("    package: {}", clean_limited(module, 200));
    }
    if let Some(install) = package.install.as_deref() {
        println!("    install: {}", clean_limited(install, 200));
    }
    if let Some(version) = package.latest_version.as_deref() {
        match package.released_at.as_deref() {
            Some(released) => println!(
                "    latest: {} (released {})",
                clean_limited(version, 80),
                clean_limited(released, 80)
            ),
            None => println!("    latest: {}", clean_limited(version, 80)),
        }
    }
    if let Some(maintenance) = package.maintenance_label().or(package.maintenance_status()) {
        match package.last_activity() {
            Some(activity) => println!(
                "    maintenance: {} (last activity {})",
                clean_limited(maintenance, 40),
                clean_limited(activity, 80)
            ),
            None => println!("    maintenance: {}", clean_limited(maintenance, 40)),
        }
    }
    let mut metadata = Vec::new();
    if let Some(stars) = package.stars {
        metadata.push(format!("stars {stars}"));
    }
    if let Some(license) = package.license.as_deref() {
        metadata.push(format!("license {}", clean_limited(license, 40)));
    }
    if package.archived {
        metadata.push("archived".to_owned());
    }
    if !metadata.is_empty() {
        println!("    {}", metadata.join(" · "));
    }
    if let Some(repository) = package.repository.as_deref() {
        println!("    repository: {}", clean_limited(repository, 200));
    }
    if let Some(url) = package.url.as_deref() {
        println!("    ferry: {}", clean_limited(url, 200));
    }
}

fn targets_label(targets: &[FerryTarget]) -> String {
    targets
        .iter()
        .map(|target| target.framework())
        .collect::<Vec<_>>()
        .join(" and ")
}

fn looks_like_composer_package(query: &str) -> bool {
    let mut parts = query.split('/');
    let Some(vendor) = parts.next() else {
        return false;
    };
    let Some(name) = parts.next() else {
        return false;
    };
    if parts.next().is_some()
        || vendor.is_empty()
        || name.is_empty()
        || vendor.contains('.')
        || vendor.starts_with('@')
        || name.contains('.')
    {
        return false;
    }
    let valid = |part: &str| {
        part.bytes().all(|byte| {
            byte.is_ascii_lowercase() || byte.is_ascii_digit() || matches!(byte, b'-' | b'_')
        })
    };
    valid(vendor) && valid(name)
}

fn clean_limited(value: &str, limit: usize) -> String {
    let mut output = String::new();
    for character in value.chars() {
        if output.chars().count() >= limit {
            output.push('…');
            break;
        }
        output.push(if character.is_control() {
            ' '
        } else {
            character
        });
    }
    output
}
