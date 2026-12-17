use std::{path::PathBuf, process::ExitCode};

use porto_recipes::registry;

#[derive(clap::Args)]
pub struct Args {
    /// Recipe ID, package name, alias, or framework fragment
    query: String,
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

pub fn run(args: Args) -> ExitCode {
    let query = args.query.trim();
    if query.is_empty() {
        eprintln!("Search query cannot be empty.");
        return ExitCode::FAILURE;
    }
    if let Some(url) = args.remote.as_deref() {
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
        let results = bundle.search(query);
        if results.is_empty() {
            println!("No recipes found for {query:?} in the {source}.");
            return ExitCode::SUCCESS;
        }
        for entry in results {
            println!("{}@{} — package {}", entry.id, entry.version, entry.package);
            if !entry.aliases.is_empty() {
                println!("  aliases: {}", entry.aliases.join(", "));
            }
            println!("  framework: {}", entry.framework);
            println!("  recipe: {}", entry.path);
            println!("  sha256: {}", entry.sha256);
            println!("  source: {source}");
        }
        return ExitCode::SUCCESS;
    }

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
        "local index"
    } else {
        "bundled index"
    };
    let results = registry::search(&index, query);
    if results.is_empty() {
        println!("No recipes found for {query:?} in the {source}.");
        return ExitCode::SUCCESS;
    }
    for entry in results {
        println!("{}@{} — package {}", entry.id, entry.version, entry.package);
        if !entry.aliases.is_empty() {
            println!("  aliases: {}", entry.aliases.join(", "));
        }
        println!("  framework: {}", entry.framework);
        println!("  recipe: {}", entry.path);
        println!("  sha256: {}", entry.sha256);
        println!("  source: {source}");
    }
    ExitCode::SUCCESS
}
