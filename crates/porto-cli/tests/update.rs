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
                "porto-update-test-{}-{}",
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
            .arg("update")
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
fn previews_native_update_commands_for_each_manager() {
    for (manifest, evidence, command) in [
        ("composer.json", None, "composer update"),
        ("package.json", Some("package-lock.json"), "npm update"),
        ("package.json", Some("pnpm-lock.yaml"), "pnpm update"),
        ("package.json", Some("yarn.lock"), "yarn upgrade"),
        ("package.json", Some("bun.lock"), "bun update"),
        ("Cargo.toml", None, "cargo update"),
        ("go.mod", None, "go get -u ./..."),
    ] {
        let fixture = Fixture::new();
        fixture.write(manifest, "{}");
        if let Some(evidence) = evidence {
            fixture.write(evidence, "");
        }
        reports_command(
            fixture
                .command(&["--dry-run"])
                .env("PATH", "")
                .output()
                .unwrap(),
            command,
        );
        assert_eq!(fs::read_to_string(fixture.0.join(manifest)).unwrap(), "{}");
    }

    let yarn_berry = Fixture::new();
    yarn_berry.write("package.json", r#"{"packageManager":"yarn@4.9.0"}"#);
    yarn_berry.write("yarn.lock", "");
    reports_command(
        yarn_berry.command(&["--dry-run"]).output().unwrap(),
        "yarn up",
    );
}

#[test]
fn mixed_projects_require_explicit_selection() {
    let fixture = Fixture::new();
    fixture.write("composer.json", "{}");
    fixture.write("package.json", r#"{"packageManager":"pnpm@10"}"#);
    let ambiguous = fixture.command(&["--dry-run"]).output().unwrap();
    assert!(!ambiguous.status.success());
    let error = String::from_utf8_lossy(&ambiguous.stderr);
    assert!(error.contains("Select an ecosystem"));
    assert!(error.contains("--php") && error.contains("--js"));
    reports_command(
        fixture.command(&["--php", "--dry-run"]).output().unwrap(),
        "composer update",
    );
    reports_command(
        fixture.command(&["--js", "--dry-run"]).output().unwrap(),
        "pnpm update",
    );

    fixture.write("package-lock.json", "");
    let manager_ambiguous = fixture.command(&["--js", "--dry-run"]).output().unwrap();
    assert!(!manager_ambiguous.status.success());
    let error = String::from_utf8_lossy(&manager_ambiguous.stderr);
    assert!(error.contains("--manager npm") && error.contains("--manager pnpm"));
    reports_command(
        fixture
            .command(&["--js", "--manager", "pnpm", "--dry-run"])
            .output()
            .unwrap(),
        "pnpm update",
    );
    let mismatched = fixture
        .command(&["--php", "--manager", "pnpm", "--dry-run"])
        .output()
        .unwrap();
    assert!(!mismatched.status.success());
    let conflicting_flags = fixture
        .command(&["--php", "--js", "--dry-run"])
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
        .command(&["--php"])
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
    assert_eq!(lines.collect::<Vec<_>>(), ["update"]);
}
