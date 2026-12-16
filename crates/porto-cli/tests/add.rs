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
                "porto-add-test-{}-{}",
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
            .arg("add")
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
    assert!(output.status.success(), "{:?}", output);
    assert!(
        String::from_utf8_lossy(&output.stdout)
            .trim_end()
            .ends_with(command),
        "{:?}",
        output,
    );
}

#[test]
fn previews_native_commands_for_each_manager() {
    for (manifest, evidence, package, command) in [
        (
            "composer.json",
            None,
            "filament/filament",
            "composer require filament/filament",
        ),
        ("Cargo.toml", None, "serde", "cargo add serde"),
        ("go.mod", None, "example.com/lib", "go get example.com/lib"),
        (
            "package.json",
            Some("package-lock.json"),
            "stripe",
            "npm install stripe",
        ),
        (
            "package.json",
            Some("pnpm-lock.yaml"),
            "@scope/pkg",
            "pnpm add @scope/pkg",
        ),
        (
            "package.json",
            Some("yarn.lock"),
            "stripe",
            "yarn add stripe",
        ),
        ("package.json", Some("bun.lock"), "stripe", "bun add stripe"),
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
fn explicit_ecosystem_resolves_stripe_without_guessing() {
    let fixture = Fixture::new();
    fixture.write("composer.json", "{}");
    fixture.write("package.json", r#"{"packageManager":"pnpm@10.0.0"}"#);
    let output = fixture.command(&["stripe"]).output().unwrap();
    assert!(!output.status.success());
    let error = String::from_utf8_lossy(&output.stderr);
    assert!(error.contains("Select an ecosystem"));
    assert!(error.contains("--php") && error.contains("--js"));

    for (flag, command) in [
        ("--php", "composer require stripe/stripe-php"),
        ("--js", "pnpm add stripe"),
    ] {
        reports_command(
            fixture
                .command(&["stripe", flag, "--dry-run"])
                .output()
                .unwrap(),
            command,
        );
    }
}

#[test]
fn delegates_versions_and_tags_using_native_syntax() {
    let fixture = Fixture::new();
    fixture.write("package.json", r#"{"packageManager":"npm@10"}"#);
    fixture.write("composer.json", "{}");
    fixture.write("Cargo.toml", "");
    fixture.write("go.mod", "");
    for (flag, package, command) in [
        ("--js", "tailwind@3.3.2", "npm install tailwindcss@3.3.2"),
        (
            "--js",
            "tailwindcss@latest",
            "npm install tailwindcss@latest",
        ),
        ("--js", "@scope/pkg", "npm install @scope/pkg"),
        ("--js", "@scope/pkg@next", "npm install @scope/pkg@next"),
        (
            "--php",
            "stripe@dev-main",
            "composer require stripe/stripe-php:dev-main",
        ),
        (
            "--go",
            "example.com/lib@v1.2.3",
            "go get example.com/lib@v1.2.3",
        ),
        ("--rust", "serde@1.0.0", "cargo add serde@1.0.0"),
    ] {
        reports_command(
            fixture
                .command(&[package, flag, "--dry-run"])
                .output()
                .unwrap(),
            command,
        );
    }
}

#[test]
fn rejects_empty_version_and_non_registry_selectors() {
    let fixture = Fixture::new();
    fixture.write("package.json", r#"{"packageManager":"npm@10"}"#);
    for package in [
        "tailwindcss@",
        "tailwindcss@file:./local",
        "tailwindcss@https://example.com/archive",
        "tailwindcss@npm:other",
        "tailwindcss@next.tgz",
        "@scope/pkg@@tag",
    ] {
        let output = fixture.command(&[package, "--dry-run"]).output().unwrap();
        assert!(!output.status.success(), "{package}: {output:?}");
    }
}

#[test]
fn manager_conflicts_require_a_valid_explicit_choice() {
    let fixture = Fixture::new();
    fixture.write("package.json", "{}");
    let preview = |args: &[&str]| fixture.command(args).output().unwrap();
    reports_command(
        preview(&["stripe", "--manager", "npm", "--dry-run"]),
        "npm install stripe",
    );

    fixture.write("package-lock.json", "");
    fixture.write("pnpm-lock.yaml", "");
    let ambiguous = preview(&["stripe", "--js", "--dry-run"]);
    assert!(!ambiguous.status.success());
    let error = String::from_utf8_lossy(&ambiguous.stderr);
    assert!(error.contains("--manager npm") && error.contains("--manager pnpm"));

    let unsupported = preview(&["stripe", "--js", "--manager", "yarn", "--dry-run"]);
    assert!(!unsupported.status.success());
    let mismatched = preview(&["stripe", "--php", "--manager", "npm", "--dry-run"]);
    assert!(!mismatched.status.success());
    let conflicting_flags = preview(&["stripe", "--php", "--js", "--dry-run"]);
    assert!(!conflicting_flags.status.success());
    reports_command(
        preview(&["stripe", "--js", "--manager", "pnpm", "--dry-run"]),
        "pnpm add stripe",
    );
}

#[test]
fn rejects_unknown_php_aliases_and_non_registry_js_specs() {
    let fixture = Fixture::new();
    fixture.write("composer.json", "{}");
    fixture.write("package.json", r#"{"packageManager":"npm@10"}"#);
    for (selector, package) in [
        ("--php", "unknown"),
        ("--js", "./local-package"),
        ("--js", "package.tgz"),
        ("--js", "file:package"),
        ("--js", "name;another-command"),
    ] {
        let output = fixture
            .command(&[selector, "--dry-run", "--", package])
            .output()
            .unwrap();
        assert!(!output.status.success());
        assert!(String::from_utf8_lossy(&output.stderr).contains("Invalid package name"));
    }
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
        .command(&["stripe", "--php"])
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
    assert_eq!(lines.collect::<Vec<_>>(), ["require", "stripe/stripe-php"]);
}
