use std::{
    fs,
    path::PathBuf,
    process::{Command, Output, Stdio},
    sync::atomic::{AtomicU64, Ordering},
};

struct TempDir(PathBuf);

impl TempDir {
    fn new(prefix: &str) -> Self {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        loop {
            let path = std::env::temp_dir().join(format!(
                "porto-{prefix}-{}-{}",
                std::process::id(),
                NEXT.fetch_add(1, Ordering::Relaxed)
            ));
            match fs::create_dir(&path) {
                Ok(()) => return Self(path),
                Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => continue,
                Err(error) => panic!("could not create fixture: {error}"),
            }
        }
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn porto(binary: &PathBuf, args: &[&str], cache: &TempDir) -> Output {
    Command::new(binary)
        .args(args)
        .env("PORTO_CACHE_DIR", &cache.0)
        .stdin(Stdio::null())
        .output()
        .unwrap()
}

#[test]
fn dry_run_previews_binary_and_cache_without_removing_anything() {
    let temp = TempDir::new("uninstall-dry");
    let cache = TempDir::new("uninstall-cache");
    let recipe_file = cache.0.join("porto/recipes/example.json");
    fs::create_dir_all(recipe_file.parent().unwrap()).unwrap();
    fs::write(&recipe_file, "{}").unwrap();

    let binary = PathBuf::from(env!("CARGO_BIN_EXE_porto"));
    let output = porto(&binary, &["uninstall", "--dry-run", "--purge"], &cache);
    assert!(output.status.success(), "{output:?}");
    let text = String::from_utf8_lossy(&output.stdout);
    assert!(text.contains("Porto uninstall plan"), "{text}");
    assert!(text.contains("Binary:"), "{text}");
    assert!(text.contains("Cache to remove:"), "{text}");
    assert!(text.contains("No files were removed."), "{text}");
    assert!(binary.is_file());
    assert!(recipe_file.is_file());
    assert!(temp.0.exists());
}

#[test]
fn noninteractive_uninstall_requires_yes() {
    let cache = TempDir::new("uninstall-cache");
    let binary = PathBuf::from(env!("CARGO_BIN_EXE_porto"));
    let output = porto(&binary, &["uninstall"], &cache);
    assert!(!output.status.success(), "{output:?}");
    assert!(
        String::from_utf8_lossy(&output.stderr).contains("interactive terminal or --yes"),
        "{output:?}"
    );
    assert!(binary.is_file());
}

#[cfg(unix)]
#[test]
fn removes_copied_binary_and_purges_cache() {
    use std::os::unix::fs::PermissionsExt;

    let temp = TempDir::new("uninstall-real");
    let cache = TempDir::new("uninstall-cache");
    let binary = temp.0.join("porto");
    fs::copy(env!("CARGO_BIN_EXE_porto"), &binary).unwrap();
    fs::set_permissions(&binary, fs::Permissions::from_mode(0o755)).unwrap();
    let recipe_file = cache.0.join("porto/recipes/example.json");
    fs::create_dir_all(recipe_file.parent().unwrap()).unwrap();
    fs::write(&recipe_file, "{}").unwrap();

    let output = porto(&binary, &["uninstall", "--yes", "--purge"], &cache);
    assert!(output.status.success(), "{output:?}");
    let text = String::from_utf8_lossy(&output.stdout);
    assert!(text.contains("Removed binary:"), "{text}");
    assert!(text.contains("Removed cache:"), "{text}");
    assert!(!binary.exists());
    assert!(!cache.0.join("porto").exists());
}

#[cfg(windows)]
#[test]
fn removes_copied_binary_and_purges_cache_on_windows() {
    use std::{
        thread,
        time::{Duration, Instant},
    };

    let temp = TempDir::new("uninstall-windows");
    let cache = TempDir::new("uninstall-cache");
    let binary = temp.0.join("porto.exe");
    fs::copy(env!("CARGO_BIN_EXE_porto"), &binary).unwrap();
    let recipe_file = cache.0.join("porto/recipes/example.json");
    fs::create_dir_all(recipe_file.parent().unwrap()).unwrap();
    fs::write(&recipe_file, "{}").unwrap();

    let output = porto(&binary, &["uninstall", "--yes", "--purge"], &cache);
    assert!(output.status.success(), "{output:?}");
    let text = String::from_utf8_lossy(&output.stdout);
    assert!(text.contains("Binary removal scheduled:"), "{text}");
    assert!(text.contains("Porto uninstalled."), "{text}");
    assert!(!cache.0.join("porto").exists());

    let deadline = Instant::now() + Duration::from_secs(20);
    loop {
        let pending = fs::read_dir(&temp.0)
            .unwrap()
            .filter_map(Result::ok)
            .any(|entry| {
                entry
                    .file_name()
                    .to_string_lossy()
                    .starts_with(".porto-uninstall-")
            });
        if !binary.exists() && !pending {
            break;
        }
        assert!(
            Instant::now() < deadline,
            "timed out waiting for Windows cleanup of {}",
            binary.display()
        );
        thread::sleep(Duration::from_millis(100));
    }
}

#[cfg(unix)]
#[test]
fn keeps_cache_without_purge() {
    use std::os::unix::fs::PermissionsExt;

    let temp = TempDir::new("uninstall-real");
    let cache = TempDir::new("uninstall-cache");
    let binary = temp.0.join("porto");
    fs::copy(env!("CARGO_BIN_EXE_porto"), &binary).unwrap();
    fs::set_permissions(&binary, fs::Permissions::from_mode(0o755)).unwrap();
    let recipe_file = cache.0.join("porto/recipes/example.json");
    fs::create_dir_all(recipe_file.parent().unwrap()).unwrap();
    fs::write(&recipe_file, "{}").unwrap();

    let output = porto(&binary, &["uninstall", "--yes"], &cache);
    assert!(output.status.success(), "{output:?}");
    let text = String::from_utf8_lossy(&output.stdout);
    assert!(text.contains("Cache kept at"), "{text}");
    assert!(!binary.exists());
    assert!(recipe_file.is_file());
}
