use std::{
    fs,
    path::PathBuf,
    process::{Command, Output, Stdio},
    sync::atomic::{AtomicU64, Ordering},
};

struct Fixture(PathBuf);

impl Fixture {
    fn new() -> Self {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        loop {
            let path = std::env::temp_dir().join(format!(
                "porto-remove-test-{}-{}",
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

    fn write(&self, file: &str, content: &str) {
        fs::write(self.0.join(file), content).unwrap();
    }

    fn command(&self, args: &[&str]) -> Command {
        let mut command = Command::new(env!("CARGO_BIN_EXE_porto"));
        command
            .arg("--path")
            .arg(&self.0)
            .arg("remove")
            .args(args)
            .stdin(Stdio::null());
        command
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn reports_command(output: Output, command: &str) {
    assert!(output.status.success(), "{output:?}");
    assert!(
        String::from_utf8_lossy(&output.stdout)
            .trim_end()
            .ends_with(command),
        "{output:?}",
    );
}

#[test]
fn previews_native_remove_commands_for_each_manager() {
    for (manifest, evidence, package, command) in [
        (
            "composer.json",
            None,
            "filament/filament",
            "composer remove filament/filament",
        ),
        ("Cargo.toml", None, "serde", "cargo remove serde"),
        (
            "package.json",
            Some("package-lock.json"),
            "stripe",
            "npm uninstall stripe",
        ),
        (
            "package.json",
            Some("pnpm-lock.yaml"),
            "stripe",
            "pnpm remove stripe",
        ),
        (
            "package.json",
            Some("yarn.lock"),
            "stripe",
            "yarn remove stripe",
        ),
        (
            "package.json",
            Some("bun.lock"),
            "stripe",
            "bun remove stripe",
        ),
    ] {
        let fixture = Fixture::new();
        fixture.write(manifest, "{}");
        if let Some(evidence) = evidence {
            fixture.write(evidence, "");
        }
        reports_command(
            fixture
                .command(&[package, "--dry-run"])
                .env("PATH", "")
                .output()
                .unwrap(),
            command,
        );
        assert_eq!(fs::read_to_string(fixture.0.join(manifest)).unwrap(), "{}");
    }
}

#[test]
fn resolves_aliases_and_scoped_names_but_rejects_version_selectors() {
    let fixture = Fixture::new();
    fixture.write("package.json", r#"{"packageManager":"pnpm@10"}"#);
    fixture.write("composer.json", "{}");
    reports_command(
        fixture
            .command(&["tailwind", "--js", "--dry-run"])
            .output()
            .unwrap(),
        "pnpm remove tailwindcss",
    );
    reports_command(
        fixture
            .command(&["stripe", "--php", "--dry-run"])
            .output()
            .unwrap(),
        "composer remove stripe/stripe-php",
    );
    reports_command(
        fixture
            .command(&["@scope/pkg", "--js", "--dry-run"])
            .output()
            .unwrap(),
        "pnpm remove @scope/pkg",
    );
    for (flag, package) in [
        ("--js", "tailwind@3.3.2"),
        ("--js", "@scope/pkg@next"),
        ("--php", "stripe@dev-main"),
    ] {
        let rejected = fixture
            .command(&[flag, "--dry-run", "--", package])
            .output()
            .unwrap();
        assert!(!rejected.status.success(), "{package}: {rejected:?}");
        assert!(
            String::from_utf8_lossy(&rejected.stderr)
                .contains("does not accept a version or tag selector")
        );
    }
    let invalid = fixture
        .command(&["--php", "--dry-run", "--", "unknown"])
        .output()
        .unwrap();
    assert!(!invalid.status.success());
    assert!(String::from_utf8_lossy(&invalid.stderr).contains("Invalid package name"));
}

#[test]
fn rejects_go_removal_and_requires_explicit_mixed_selection() {
    let fixture = Fixture::new();
    fixture.write("go.mod", "");
    let go = fixture
        .command(&["example.com/lib", "--go", "--dry-run"])
        .output()
        .unwrap();
    assert!(!go.status.success());
    assert!(
        String::from_utf8_lossy(&go.stderr).contains("does not provide a generic remove command")
    );

    let mixed = Fixture::new();
    mixed.write("composer.json", "{}");
    mixed.write("package.json", r#"{"packageManager":"pnpm@10"}"#);
    let ambiguous = mixed.command(&["stripe", "--dry-run"]).output().unwrap();
    assert!(!ambiguous.status.success());
    let error = String::from_utf8_lossy(&ambiguous.stderr);
    assert!(error.contains("Select an ecosystem"));
    assert!(error.contains("--php") && error.contains("--js"));
    reports_command(
        mixed
            .command(&["stripe", "--js", "--dry-run"])
            .output()
            .unwrap(),
        "pnpm remove stripe",
    );
    reports_command(
        mixed
            .command(&["stripe", "--php", "--dry-run"])
            .output()
            .unwrap(),
        "composer remove stripe/stripe-php",
    );

    mixed.write("package-lock.json", "");
    let manager_ambiguous = mixed
        .command(&["stripe", "--js", "--dry-run"])
        .output()
        .unwrap();
    assert!(!manager_ambiguous.status.success());
    let error = String::from_utf8_lossy(&manager_ambiguous.stderr);
    assert!(error.contains("--manager npm") && error.contains("--manager pnpm"));
    let mismatched = mixed
        .command(&["stripe", "--php", "--manager", "pnpm", "--dry-run"])
        .output()
        .unwrap();
    assert!(!mismatched.status.success());
    let conflicting_flags = mixed
        .command(&["stripe", "--php", "--js", "--dry-run"])
        .output()
        .unwrap();
    assert!(!conflicting_flags.status.success());
}

#[cfg(unix)]
#[test]
fn delegates_argv_and_working_directory_and_propagates_exit_status() {
    use std::{os::unix::fs::PermissionsExt, path::Path};

    let fixture = Fixture::new();
    fixture.write("composer.json", "{}");
    fixture.write(
        "composer",
        "#!/bin/sh\nprintf '%s\\n' \"$PWD\" \"$@\" > invocation\nexit 37\n",
    );
    fs::set_permissions(
        fixture.0.join("composer"),
        fs::Permissions::from_mode(0o700),
    )
    .unwrap();
    let output = fixture
        .command(&["filament/filament", "--php"])
        .env("PATH", &fixture.0)
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(37));
    let invocation = fs::read_to_string(fixture.0.join("invocation")).unwrap();
    let mut lines = invocation.lines();
    assert_eq!(
        Path::new(lines.next().unwrap()).canonicalize().unwrap(),
        fixture.0.canonicalize().unwrap()
    );
    assert_eq!(lines.collect::<Vec<_>>(), ["remove", "filament/filament"]);
}
