use std::{
    fs,
    path::{Path, PathBuf},
    process::{Command, Output},
    sync::atomic::{AtomicU64, Ordering},
};

struct Fixture(PathBuf);

impl Fixture {
    fn new() -> Self {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        loop {
            let path = std::env::temp_dir().join(format!(
                "porto-list-test-{}-{}",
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

    fn run(&self, args: &[&str]) -> Output {
        Command::new(env!("CARGO_BIN_EXE_porto"))
            .arg("--path")
            .arg(&self.0)
            .arg("list")
            .args(args)
            .env("PATH", "")
            .output()
            .unwrap()
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn snapshot(root: &Path) -> Vec<(PathBuf, Vec<u8>)> {
    let mut files = Vec::new();
    for entry in fs::read_dir(root).unwrap() {
        let entry = entry.unwrap();
        let path = entry.path();
        if path.is_file() {
            files.push((path.clone(), fs::read(path).unwrap()));
        }
    }
    files.sort();
    files
}

fn polyglot_fixture() -> Fixture {
    let fixture = Fixture::new();
    fixture.write(
        "composer.json",
        r#"{
  "require": {"php": "^8.3", "ext-json": "*", "filament/filament": "^5.0"},
  "require-dev": {"phpunit/phpunit": "^11.0"}
}"#,
    );
    fixture.write(
        "Cargo.toml",
        r#"[package]
name = "fixture"
version = "0.1.0"

[dependencies]
serde = "1.0"
anyhow = { version = "1", features = ["std"] }
local-crate = { path = "../local" }

[dev-dependencies]
tempfile = "3"

[target.'cfg(unix)'.dependencies]
libc = "0.2"
"#,
    );
    fixture.write(
        "package.json",
        r#"{
  "name": "fixture",
  "dependencies": {"stripe": "^18.0.0"},
  "devDependencies": {"@scope/tool": "1.2.3"},
  "peerDependencies": {"react": ">=18"},
  "optionalDependencies": {"optional-pkg": "~1"}
}"#,
    );
    fixture.write(
        "go.mod",
        r#"module example.test/fixture

go 1.23

require (
    example.com/direct v1.2.3
    example.com/indirect v0.1.0 // indirect
)

require single.example/module v2.0.0 // direct dependency
"#,
    );
    fixture
}

#[test]
fn lists_direct_dependencies_grouped_by_ecosystem_without_side_effects() {
    let fixture = polyglot_fixture();
    let before = snapshot(&fixture.0);
    let output = fixture.run(&[]);
    assert!(output.status.success(), "{output:?}");
    let text = String::from_utf8_lossy(&output.stdout);
    for expected in [
        "PHP (composer.json):",
        "require:",
        "filament/filament ^5.0",
        "phpunit/phpunit ^11.0",
        "Rust (Cargo.toml):",
        "serde 1.0",
        "anyhow 1",
        "local-crate path: ../local",
        "tempfile 3",
        "target.cfg(unix).dependencies:",
        "libc 0.2",
        "JavaScript (package.json):",
        "stripe ^18.0.0",
        "@scope/tool 1.2.3",
        "react >=18",
        "optional-pkg ~1",
        "Go (go.mod):",
        "example.com/direct v1.2.3",
        "single.example/module v2.0.0",
    ] {
        assert!(text.contains(expected), "missing {expected:?} in {text}");
    }
    for excluded in ["php ^8.3", "ext-json", "example.com/indirect"] {
        assert!(
            !text.contains(excluded),
            "unexpected {excluded:?} in {text}"
        );
    }
    assert_eq!(snapshot(&fixture.0), before);
}

#[test]
fn filters_ecosystems_and_reports_empty_directories_or_empty_manifests() {
    let fixture = polyglot_fixture();
    let php = fixture.run(&["--php"]);
    assert!(php.status.success());
    let text = String::from_utf8_lossy(&php.stdout);
    assert!(text.contains("PHP (composer.json):"));
    assert!(!text.contains("Rust (Cargo.toml)"));
    assert!(!text.contains("JavaScript (package.json)"));
    assert!(!text.contains("Go (go.mod)"));

    let js = fixture.run(&["--js"]);
    assert!(js.status.success());
    let text = String::from_utf8_lossy(&js.stdout);
    assert!(text.contains("JavaScript (package.json):"));
    assert!(text.contains("stripe"));

    let rust = fixture.run(&["--rust"]);
    assert!(rust.status.success());
    assert!(String::from_utf8_lossy(&rust.stdout).contains("Rust (Cargo.toml):"));

    let go = fixture.run(&["--go"]);
    assert!(go.status.success());
    assert!(String::from_utf8_lossy(&go.stdout).contains("Go (go.mod):"));

    let conflicting = fixture.run(&["--php", "--js"]);
    assert!(!conflicting.status.success());

    let empty = Fixture::new();
    let output = empty.run(&[]);
    assert!(output.status.success());
    assert!(String::from_utf8_lossy(&output.stdout).contains("No supported manifests found."));

    let no_deps = Fixture::new();
    no_deps.write("package.json", "{}");
    let output = no_deps.run(&[]);
    assert!(output.status.success());
    assert!(String::from_utf8_lossy(&output.stdout).contains("no direct dependencies"));
}

#[test]
fn reports_malformed_manifests() {
    let invalid_json = Fixture::new();
    invalid_json.write("package.json", "{ not json");
    let output = invalid_json.run(&[]);
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("Cannot parse package.json"));

    let invalid_toml = Fixture::new();
    invalid_toml.write("Cargo.toml", "[dependencies\n");
    let output = invalid_toml.run(&[]);
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("Cannot parse Cargo.toml"));

    let invalid_go = Fixture::new();
    invalid_go.write("go.mod", "require (\nexample.com/missing\n)\n");
    let output = invalid_go.run(&[]);
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("Cannot parse go.mod"));
}
