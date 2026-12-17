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
                "porto-outdated-test-{}-{}",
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
            .arg("outdated")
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
fn previews_native_outdated_commands_and_explicit_capability_gaps() {
    for (manifest, evidence, command) in [
        (
            "composer.json",
            None,
            "composer outdated --direct --no-interaction",
        ),
        ("package.json", Some("package-lock.json"), "npm outdated"),
        ("package.json", Some("pnpm-lock.yaml"), "pnpm outdated"),
        ("package.json", Some("yarn.lock"), "yarn outdated"),
        ("package.json", Some("bun.lock"), "bun outdated"),
        ("go.mod", None, "go list -u -m all"),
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
    }

    let cargo = Fixture::new();
    cargo.write("Cargo.toml", "");
    let unsupported = cargo.command(&["--rust", "--dry-run"]).output().unwrap();
    assert!(!unsupported.status.success());
    assert!(String::from_utf8_lossy(&unsupported.stderr).contains("no built-in outdated command"));

    let berry = Fixture::new();
    berry.write("package.json", r#"{"packageManager":"yarn@4.9.0"}"#);
    berry.write("yarn.lock", "");
    let unsupported = berry.command(&["--js", "--dry-run"]).output().unwrap();
    assert!(!unsupported.status.success());
    assert!(
        String::from_utf8_lossy(&unsupported.stderr)
            .contains("no non-interactive outdated command")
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
        "composer outdated --direct --no-interaction",
    );
    reports_command(
        fixture.command(&["--js", "--dry-run"]).output().unwrap(),
        "pnpm outdated",
    );
}

#[cfg(unix)]
#[test]
fn normalizes_status_one_with_output_but_fails_without_report_output() {
    use std::os::unix::fs::PermissionsExt;

    let fixture = Fixture::new();
    fixture.write("package.json", r#"{"packageManager":"npm@10"}"#);
    fixture.write(
        "npm",
        "#!/bin/sh\nprintf '%s\\n' \"$PWD\" \"$@\" > invocation\nprintf 'Package Current Wanted Latest\\n'\nexit 1\n",
    );
    fs::set_permissions(fixture.0.join("npm"), fs::Permissions::from_mode(0o700)).unwrap();
    let output = fixture
        .command(&["--js"])
        .env("PATH", &fixture.0)
        .output()
        .unwrap();
    assert!(output.status.success(), "{output:?}");
    assert!(String::from_utf8_lossy(&output.stdout).contains("Package Current Wanted Latest"));
    let invocation = fs::read_to_string(fixture.0.join("invocation")).unwrap();
    assert!(invocation.contains("outdated"));

    fs::write(
        fixture.0.join("npm"),
        "#!/bin/sh\necho 'network unavailable' >&2\nexit 1\n",
    )
    .unwrap();
    fs::set_permissions(fixture.0.join("npm"), fs::Permissions::from_mode(0o700)).unwrap();
    let failed = fixture
        .command(&["--js"])
        .env("PATH", &fixture.0)
        .output()
        .unwrap();
    assert!(!failed.status.success());
    assert!(String::from_utf8_lossy(&failed.stderr).contains("network unavailable"));
}
