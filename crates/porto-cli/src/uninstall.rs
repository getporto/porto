use std::{
    env, fs,
    io::{self, IsTerminal, Write},
    path::{Path, PathBuf},
    process::ExitCode,
};

#[derive(clap::Args)]
pub struct Args {
    /// Preview what would be removed without deleting anything
    #[arg(long, conflicts_with = "yes")]
    dry_run: bool,
    /// Approve uninstall without an interactive prompt
    #[arg(long, conflicts_with = "dry_run")]
    yes: bool,
    /// Also remove Porto's local recipe cache
    #[arg(long)]
    purge: bool,
}

pub fn run(args: Args) -> ExitCode {
    match execute(&args) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("{error}");
            ExitCode::FAILURE
        }
    }
}

fn execute(args: &Args) -> Result<(), String> {
    let binary = env::current_exe()
        .map_err(|error| format!("Cannot determine the running Porto binary: {error}"))?;
    let binary = binary.canonicalize().unwrap_or(binary);
    let metadata = fs::symlink_metadata(&binary)
        .map_err(|error| format!("Cannot inspect Porto binary {}: {error}", binary.display()))?;
    if !metadata.is_file() {
        return Err(format!(
            "Porto executable {} is not a regular file.",
            binary.display()
        ));
    }
    let cache = cache_root()?;
    let cache_path = cache.path.as_deref();
    if args.purge {
        if let Some(path) = cache_path {
            if binary.starts_with(path) {
                return Err(format!(
                    "Refusing to purge {} because it contains the running binary {}.",
                    path.display(),
                    binary.display()
                ));
            }
        }
    } else if cache.exists {
        println!(
            "Cache kept at {} (use --purge to remove it).",
            cache_path
                .expect("cache path exists when present")
                .display()
        );
    }

    print_plan(&binary, cache_path, args.purge, cache.exists);
    if args.dry_run {
        println!("\nNo files were removed.");
        return Ok(());
    }
    if !args.yes && !confirm()? {
        println!("Uninstall cancelled. No files were removed.");
        return Ok(());
    }

    fs::remove_file(&binary).map_err(|error| {
        if cfg!(windows) {
            format!(
                "Could not remove the running binary {} ({error}). Close all Porto processes and delete it manually.",
                binary.display()
            )
        } else {
            format!("Could not remove {}: {error}", binary.display())
        }
    })?;
    println!("Removed binary: {}", binary.display());

    if args.purge {
        match cache_path {
            Some(path) if cache.exists => remove_cache(path)?,
            _ => println!("No Porto cache found; nothing to purge."),
        }
    }
    println!(
        "Porto uninstalled. Restart your terminal if the old binary still appears in your shell hash."
    );
    if cfg!(windows) {
        println!(
            "If the installer added the Porto directory to your user PATH, remove that entry manually."
        );
    }
    Ok(())
}

struct CacheInfo {
    path: Option<PathBuf>,
    exists: bool,
}

fn print_plan(binary: &Path, cache: Option<&Path>, purge: bool, cache_exists: bool) {
    println!("Porto uninstall plan");
    println!("Binary: {}", binary.display());
    match (cache, purge, cache_exists) {
        (Some(cache), true, true) => println!("Cache to remove: {}", cache.display()),
        (Some(cache), true, false) => println!("Cache: {} (not present)", cache.display()),
        (Some(cache), false, true) => println!("Cache to keep: {}", cache.display()),
        (Some(cache), false, false) => println!("Cache: {} (not present)", cache.display()),
        (None, _, _) => println!("Cache: unavailable"),
    }
}

fn confirm() -> Result<bool, String> {
    if !io::stdin().is_terminal() || !io::stderr().is_terminal() {
        return Err(
            "Uninstall requires an interactive terminal or --yes. Use --dry-run to preview without removing files."
                .into(),
        );
    }
    io::stdout().flush().map_err(|error| error.to_string())?;
    eprint!("Remove this Porto installation? [y/N] ");
    io::stderr().flush().map_err(|error| error.to_string())?;
    let mut answer = String::new();
    if io::stdin()
        .read_line(&mut answer)
        .map_err(|error| error.to_string())?
        == 0
    {
        return Ok(false);
    }
    Ok(matches!(answer.trim(), "yes" | "y" | "Y" | "YES"))
}

fn cache_root() -> Result<CacheInfo, String> {
    let base = if let Some(directory) = env::var_os("PORTO_CACHE_DIR") {
        PathBuf::from(directory)
    } else if let Some(directory) = env::var_os("XDG_CACHE_HOME") {
        PathBuf::from(directory)
    } else if let Some(directory) = env::var_os("HOME") {
        PathBuf::from(directory).join(".cache")
    } else if cfg!(windows) {
        match env::var_os("LOCALAPPDATA") {
            Some(directory) => PathBuf::from(directory),
            None => {
                return Ok(CacheInfo {
                    path: None,
                    exists: false,
                });
            }
        }
    } else {
        return Err("Cannot determine the Porto cache directory; set PORTO_CACHE_DIR.".into());
    };
    let path = base.join("porto");
    let exists = path_exists(&path);
    Ok(CacheInfo {
        path: Some(path),
        exists,
    })
}

fn path_exists(path: &Path) -> bool {
    fs::symlink_metadata(path).is_ok()
}

fn remove_cache(path: &Path) -> Result<(), String> {
    let metadata = fs::symlink_metadata(path)
        .map_err(|error| format!("Cannot inspect Porto cache {}: {error}", path.display()))?;
    if metadata.file_type().is_symlink() {
        return Err(format!(
            "Refusing to purge symlinked cache path {}. Remove it manually.",
            path.display()
        ));
    }
    if metadata.is_dir() {
        fs::remove_dir_all(path)
            .map_err(|error| format!("Cannot remove Porto cache {}: {error}", path.display()))?;
    } else {
        fs::remove_file(path)
            .map_err(|error| format!("Cannot remove Porto cache {}: {error}", path.display()))?;
    }
    println!("Removed cache: {}", path.display());
    Ok(())
}
