use std::{
    fs::{self, OpenOptions},
    io::{self, IsTerminal, Write},
    path::{Path, PathBuf},
    process::ExitCode,
    sync::atomic::{AtomicU64, Ordering},
};

use porto_registry::{
    fetch_porto_release_binary, latest_porto_release, release_asset_name, release_asset_url,
    release_version,
};

#[derive(clap::Args)]
pub struct Args {
    /// Check for a newer release without changing anything
    #[arg(long, conflicts_with_all = ["dry_run", "yes"])]
    check: bool,
    /// Print the download and verification plan without downloading or replacing anything
    #[arg(long, conflicts_with_all = ["check", "yes"])]
    dry_run: bool,
    /// Approve the self-update without an interactive prompt
    #[arg(long, conflicts_with_all = ["check", "dry_run"])]
    yes: bool,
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
    let current = env!("CARGO_PKG_VERSION");
    let release = latest_porto_release()
        .map_err(|error| format!("Cannot check for Porto updates: {error}"))?;
    let latest_version = release_version(&release.tag);
    let current_version = release_version(&format!("v{current}"));
    let (Some(latest_version), Some(current_version)) = (latest_version, current_version) else {
        return Err(format!(
            "Cannot compare Porto versions: current {current:?}, latest {:?}.",
            release.tag
        ));
    };
    if latest_version <= current_version {
        println!(
            "Porto is up to date (current {current}, latest {}).",
            release.tag
        );
        return Ok(());
    }
    let target = release_target()?;
    let asset = release_asset_name(target)?;
    if args.check {
        println!("Update available: {current} -> {}", release.tag);
        println!("Asset: {asset}");
        return Ok(());
    }
    let url = release_asset_url(&release.tag, target)
        .map_err(|error| format!("Cannot plan Porto update: {error}"))?;
    let current_exe = current_binary_path()?;
    let base = url
        .rsplit_once('/')
        .map(|(base, _)| base)
        .ok_or("Invalid Porto release asset URL.")?;
    let checksum_url = format!("{base}/SHA256SUMS");
    if args.dry_run {
        println!("Would download: {url}");
        println!("Would verify SHA-256 from: {checksum_url}");
        println!("Would replace: {}", current_exe.display());
        return Ok(());
    }
    if !args.yes && !confirm(&release.tag, &asset)? {
        return Err("Self-update cancelled.".into());
    }
    println!("Downloading Porto {} ({asset})...", release.tag);
    let bytes = fetch_porto_release_binary(&release.tag, target)
        .map_err(|error| format!("Cannot download Porto update: {error}"))?;
    replace_binary_at(&current_exe, &bytes)?;
    println!("Self-update completed. Restart your terminal and verify with porto --version.");
    Ok(())
}

fn release_target() -> Result<&'static str, String> {
    release_target_for(std::env::consts::OS, std::env::consts::ARCH)
}

fn release_target_for(os: &str, arch: &str) -> Result<&'static str, String> {
    match (os, arch) {
        ("linux", "x86_64") => Ok("x86_64-unknown-linux-gnu"),
        ("linux", "aarch64") => Ok("aarch64-unknown-linux-gnu"),
        ("macos", "x86_64") => Ok("x86_64-apple-darwin"),
        ("macos", "aarch64") => Ok("aarch64-apple-darwin"),
        ("windows", "x86_64") => Ok("x86_64-pc-windows-msvc"),
        _ => Err(format!(
            "Unsupported platform for self-update: {os}/{arch}. Supported: Linux x86_64/arm64, macOS x86_64/arm64, Windows x64."
        )),
    }
}

fn current_binary_path() -> Result<PathBuf, String> {
    let path = std::env::current_exe()
        .map_err(|error| format!("Cannot determine the running Porto binary: {error}"))?;
    Ok(path.canonicalize().unwrap_or(path))
}

fn confirm(tag: &str, asset: &str) -> Result<bool, String> {
    if !io::stdin().is_terminal() || !io::stderr().is_terminal() {
        return Err(
            "Self-update requires an interactive terminal or --yes. It downloads the SHA-256-verified release binary from the official GitHub release."
                .into(),
        );
    }
    io::stdout().flush().map_err(|error| error.to_string())?;
    eprint!("Update Porto to {tag} using the verified release binary ({asset})? [y/N] ");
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

fn replace_binary_at(path: &Path, bytes: &[u8]) -> Result<(), String> {
    if bytes.is_empty() {
        return Err("Downloaded Porto binary is empty.".into());
    }
    let metadata = fs::metadata(path)
        .map_err(|error| format!("Cannot inspect Porto binary {}: {error}", path.display()))?;
    if !metadata.is_file() {
        return Err(format!(
            "Porto executable {} is not a regular file.",
            path.display()
        ));
    }
    let parent = path
        .parent()
        .ok_or("Porto binary has no parent directory.")?;
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let temporary = parent.join(format!(
        ".porto-update-{}-{}.tmp",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed),
    ));
    let mut options = OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o700);
    }
    let mut file = options
        .open(&temporary)
        .map_err(|error| format!("Cannot stage Porto update: {error}"))?;
    let staged = (|| -> io::Result<()> {
        file.write_all(bytes)?;
        file.sync_all()
    })();
    drop(file);
    if let Err(error) = staged {
        let _ = fs::remove_file(&temporary);
        return Err(format!("Cannot stage Porto update: {error}"));
    }
    #[cfg(unix)]
    if let Err(error) = fs::set_permissions(&temporary, metadata.permissions()) {
        let _ = fs::remove_file(&temporary);
        return Err(format!("Cannot set update permissions: {error}"));
    }
    if let Err(error) = replace_staged(path, &temporary) {
        let _ = fs::remove_file(&temporary);
        return Err(format!(
            "Cannot replace the running Porto binary at {}. {error}",
            path.display()
        ));
    }
    Ok(())
}

#[cfg(not(windows))]
fn replace_staged(path: &Path, temporary: &Path) -> io::Result<()> {
    fs::rename(temporary, path)
}

#[cfg(windows)]
fn replace_staged(path: &Path, temporary: &Path) -> io::Result<()> {
    match fs::rename(temporary, path) {
        Ok(()) => Ok(()),
        Err(first_error) => {
            let parent = path.parent().ok_or_else(|| {
                io::Error::new(
                    io::ErrorKind::InvalidInput,
                    "Porto binary has no parent directory",
                )
            })?;
            static NEXT: AtomicU64 = AtomicU64::new(0);
            let backup_name = format!(
                ".porto-update-old-{}-{}.tmp",
                std::process::id(),
                NEXT.fetch_add(1, Ordering::Relaxed)
            );
            let backup = parent.join(&backup_name);
            fs::rename(path, &backup).map_err(|error| {
                io::Error::new(
                    error.kind(),
                    format!(
                        "cannot replace the running executable ({first_error}); cannot move it aside ({error})"
                    ),
                )
            })?;
            match fs::rename(temporary, path) {
                Ok(()) => {
                    let _ = crate::windows_cleanup::schedule_delete(parent, &backup_name);
                    Ok(())
                }
                Err(error) => {
                    let _ = fs::rename(&backup, path);
                    Err(error)
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{release_target_for, replace_binary_at};
    use std::{
        fs,
        path::PathBuf,
        sync::atomic::{AtomicU64, Ordering},
    };

    fn temp_dir(prefix: &str) -> PathBuf {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        loop {
            let path = std::env::temp_dir().join(format!(
                "porto-self-update-{prefix}-{}-{}",
                std::process::id(),
                NEXT.fetch_add(1, Ordering::Relaxed)
            ));
            match fs::create_dir(&path) {
                Ok(()) => return path,
                Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => continue,
                Err(error) => panic!("could not create fixture: {error}"),
            }
        }
    }

    #[test]
    fn maps_supported_platforms_to_release_targets() {
        assert_eq!(
            release_target_for("linux", "x86_64").unwrap(),
            "x86_64-unknown-linux-gnu"
        );
        assert_eq!(
            release_target_for("linux", "aarch64").unwrap(),
            "aarch64-unknown-linux-gnu"
        );
        assert_eq!(
            release_target_for("macos", "aarch64").unwrap(),
            "aarch64-apple-darwin"
        );
        assert_eq!(
            release_target_for("windows", "x86_64").unwrap(),
            "x86_64-pc-windows-msvc"
        );
        assert!(release_target_for("linux", "riscv64").is_err());
    }

    #[test]
    fn replaces_the_binary_atomically_and_preserves_contents() {
        let directory = temp_dir("replace");
        let binary = directory.join("porto");
        fs::write(&binary, b"old-binary").unwrap();
        replace_binary_at(&binary, b"new-binary").unwrap();
        assert_eq!(fs::read(&binary).unwrap(), b"new-binary");
        assert!(
            fs::read_dir(&directory)
                .unwrap()
                .filter_map(Result::ok)
                .all(|entry| !entry
                    .file_name()
                    .to_string_lossy()
                    .starts_with(".porto-update"))
        );
        let _ = fs::remove_dir_all(directory);
    }

    #[test]
    fn rejects_empty_update_payload() {
        let directory = temp_dir("empty");
        let binary = directory.join("porto");
        fs::write(&binary, b"old-binary").unwrap();
        assert!(replace_binary_at(&binary, b"").is_err());
        assert_eq!(fs::read(&binary).unwrap(), b"old-binary");
        let _ = fs::remove_dir_all(directory);
    }
}
