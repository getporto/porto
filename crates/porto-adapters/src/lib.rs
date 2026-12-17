use porto_core::Project;
use std::{
    fs,
    path::Path,
    process::{Command, Stdio},
};

pub mod add;
pub mod audit;
mod framework;
pub mod install;
pub mod list;
pub mod outdated;
pub mod remove;
pub mod update;

const JS_MANAGER_ORDER: [&str; 4] = ["npm", "pnpm", "yarn", "bun"];
pub const JS_LOCKFILES: [(&str, &str); 6] = [
    ("package-lock.json", "npm"),
    ("npm-shrinkwrap.json", "npm"),
    ("pnpm-lock.yaml", "pnpm"),
    ("yarn.lock", "yarn"),
    ("bun.lock", "bun"),
    ("bun.lockb", "bun"),
];

fn js_manager_from_name(name: &str) -> Option<&'static str> {
    match name {
        "npm" => Some("npm"),
        "pnpm" => Some("pnpm"),
        "yarn" => Some("yarn"),
        "bun" => Some("bun"),
        _ => None,
    }
}

fn ordered_managers(managers: &[&'static str]) -> Vec<&'static str> {
    JS_MANAGER_ORDER
        .into_iter()
        .filter(|manager| managers.contains(manager))
        .collect()
}

/// Inspect only the selected directory; never execute project code.
pub fn detect(root: &Path) -> Vec<Project> {
    let mut found = Vec::new();
    if root.join("composer.json").is_file() {
        found.push(Project {
            root: root.into(),
            ecosystem: "PHP",
            managers: vec!["composer"],
            warning: None,
            frameworks: Vec::new(),
        });
    }
    if root.join("Cargo.toml").is_file() {
        found.push(Project {
            root: root.into(),
            ecosystem: "Rust",
            managers: vec!["cargo"],
            warning: None,
            frameworks: framework::detect_rust(root),
        });
    }
    if root.join("go.mod").is_file() {
        found.push(Project {
            root: root.into(),
            ecosystem: "Go",
            managers: vec!["go"],
            warning: None,
            frameworks: framework::detect_go(root),
        });
    }
    if root.join("package.json").is_file() {
        found.push(detect_javascript(root));
    }
    found
}

fn detect_javascript(root: &Path) -> Project {
    let mut lock_managers = Vec::new();
    for (file, manager) in JS_LOCKFILES {
        if root.join(file).is_file() && !lock_managers.contains(&manager) {
            lock_managers.push(manager);
        }
    }

    let mut warnings = Vec::new();
    let mut declared = None;
    let mut frameworks = Vec::new();
    if lock_managers.len() > 1 {
        warnings.push("Conflicting JavaScript package managers".to_string());
    }

    match fs::read_to_string(root.join("package.json")) {
        Ok(contents) => match serde_json::from_str::<serde_json::Value>(&contents) {
            Ok(serde_json::Value::Object(manifest)) => {
                if let Some(value) = manifest.get("packageManager") {
                    match value.as_str() {
                        Some(raw) => match raw.rsplit_once('@') {
                            Some((name, version)) if !name.is_empty() && !version.is_empty() => {
                                match js_manager_from_name(name) {
                                    Some(manager) => declared = Some(manager),
                                    None => warnings
                                        .push("Unsupported packageManager field".to_string()),
                                }
                            }
                            _ => warnings.push("Invalid packageManager field".to_string()),
                        },
                        None => warnings.push("Invalid packageManager field".to_string()),
                    }
                }
                frameworks = framework::detect(root, &manifest);
            }
            Ok(_) => warnings.push("Invalid package.json: expected an object".to_string()),
            Err(_) => warnings.push("Cannot parse package.json".to_string()),
        },
        Err(_) => warnings.push("Cannot read package.json".to_string()),
    }

    let mut managers = lock_managers;
    if let Some(manager) = declared {
        if !managers.is_empty() && !managers.contains(&manager) {
            warnings.push("packageManager conflicts with lockfiles".to_string());
        }
        if !managers.contains(&manager) {
            managers.push(manager);
        }
    }
    let managers = ordered_managers(&managers);
    if managers.is_empty() && warnings.is_empty() {
        warnings.push("No JavaScript manager selected".to_string());
    }

    Project {
        root: root.into(),
        ecosystem: "JavaScript",
        managers,
        warning: if warnings.is_empty() {
            None
        } else {
            Some(warnings.join("; "))
        },
        frameworks,
    }
}

/// Check a tool by executing its version command, without a shell.
pub fn available(tool: &str) -> bool {
    let arg = if tool == "go" { "version" } else { "--version" };
    Command::new(tool)
        .arg(arg)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .is_ok_and(|s| s.success())
}
#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        path::PathBuf,
        sync::atomic::{AtomicU64, Ordering},
        time::{SystemTime, UNIX_EPOCH},
    };

    struct TempDir {
        path: PathBuf,
    }

    impl TempDir {
        fn new() -> Self {
            static NEXT: AtomicU64 = AtomicU64::new(0);
            let nanos = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos();
            let path = std::env::temp_dir().join(format!(
                "porto-test-{}-{}-{}",
                std::process::id(),
                nanos,
                NEXT.fetch_add(1, Ordering::Relaxed)
            ));
            fs::create_dir_all(&path).unwrap();
            Self { path }
        }

        fn write(&self, name: &str, contents: &str) {
            fs::write(self.path.join(name), contents).unwrap();
        }
    }

    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.path);
        }
    }

    fn detect_js(root: &Path) -> Project {
        detect(root)
            .into_iter()
            .find(|project| project.ecosystem == "JavaScript")
            .unwrap()
    }

    #[test]
    fn empty_directory_detects_nothing() {
        let dir = TempDir::new();
        assert!(detect(&dir.path).is_empty());
    }

    #[test]
    fn detects_php_rust_and_go() {
        let php = TempDir::new();
        php.write("composer.json", "{}");
        let found = detect(&php.path);
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].ecosystem, "PHP");
        assert_eq!(found[0].managers, vec!["composer"]);
        assert!(found[0].warning.is_none());

        let rust = TempDir::new();
        rust.write("Cargo.toml", "[package]\nname = \"fixture\"\n");
        let found = detect(&rust.path);
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].ecosystem, "Rust");
        assert_eq!(found[0].managers, vec!["cargo"]);

        let go = TempDir::new();
        go.write("go.mod", "module example.test/fixture\n");
        let found = detect(&go.path);
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].ecosystem, "Go");
        assert_eq!(found[0].managers, vec!["go"]);
    }

    #[test]
    fn detects_polyglot_projects() {
        let dir = TempDir::new();
        dir.write("composer.json", "{}");
        dir.write("Cargo.toml", "[package]\nname = \"fixture\"\n");
        dir.write("go.mod", "module example.test/fixture\n");
        dir.write("package.json", r#"{"packageManager":"pnpm@10.0.0"}"#);
        let found = detect(&dir.path);
        let ecosystems: Vec<_> = found.iter().map(|project| project.ecosystem).collect();
        assert_eq!(ecosystems, vec!["PHP", "Rust", "Go", "JavaScript"]);
        assert_eq!(found[3].managers, vec!["pnpm"]);
        assert!(found[3].warning.is_none());
    }

    #[test]
    fn detects_managers_from_lockfiles() {
        for (lockfile, expected) in [
            ("package-lock.json", "npm"),
            ("npm-shrinkwrap.json", "npm"),
            ("pnpm-lock.yaml", "pnpm"),
            ("yarn.lock", "yarn"),
            ("bun.lock", "bun"),
            ("bun.lockb", "bun"),
        ] {
            let dir = TempDir::new();
            dir.write("package.json", "{}");
            dir.write(lockfile, "");
            let project = detect_js(&dir.path);
            assert_eq!(project.managers, vec![expected], "lockfile: {lockfile}");
            assert!(project.warning.is_none(), "lockfile: {lockfile}");
        }
    }

    #[test]
    fn detects_managers_from_package_manager_field() {
        for (declared, expected) in [
            ("npm@10.9.0", "npm"),
            ("pnpm@10.0.0", "pnpm"),
            ("yarn@4.9.0", "yarn"),
            ("bun@1.1.0", "bun"),
            ("pnpm@10.0.0+sha512.abcdef", "pnpm"),
        ] {
            let dir = TempDir::new();
            dir.write(
                "package.json",
                &format!(r#"{{"packageManager":"{declared}"}}"#),
            );
            let project = detect_js(&dir.path);
            assert_eq!(project.managers, vec![expected], "declared: {declared}");
            assert!(project.warning.is_none(), "declared: {declared}");
        }
    }

    #[test]
    fn accepts_matching_package_manager_and_lockfile() {
        let dir = TempDir::new();
        dir.write("package.json", r#"{"packageManager":"yarn@4.9.0"}"#);
        dir.write("yarn.lock", "");
        let project = detect_js(&dir.path);
        assert_eq!(project.managers, vec!["yarn"]);
        assert!(project.warning.is_none());
    }

    #[test]
    fn reports_ambiguous_lockfiles() {
        let dir = TempDir::new();
        dir.write("package.json", "{}");
        dir.write("yarn.lock", "");
        dir.write("pnpm-lock.yaml", "");
        let project = detect_js(&dir.path);
        assert_eq!(project.managers, vec!["pnpm", "yarn"]);
        let warning = project.warning.unwrap();
        assert!(warning.contains("Conflicting JavaScript package managers"));
    }

    #[test]
    fn reports_package_manager_and_lockfile_conflict() {
        let dir = TempDir::new();
        dir.write("package.json", r#"{"packageManager":"pnpm@10.0.0"}"#);
        dir.write("yarn.lock", "");
        let project = detect_js(&dir.path);
        assert_eq!(project.managers, vec!["pnpm", "yarn"]);
        let warning = project.warning.unwrap();
        assert!(warning.contains("packageManager conflicts with lockfiles"));
    }

    #[test]
    fn reports_missing_manager_for_package_json_without_locks() {
        let dir = TempDir::new();
        dir.write("package.json", "{}");
        let project = detect_js(&dir.path);
        assert!(project.managers.is_empty());
        let warning = project.warning.unwrap();
        assert!(warning.contains("No JavaScript manager selected"));
    }

    #[test]
    fn reports_invalid_or_unsupported_package_manager() {
        for contents in [
            r#"{"packageManager":"deno@2.0.0"}"#,
            r#"{"packageManager":"pnpm"}"#,
            r#"{"packageManager":"pnpm@"}"#,
            r#"{"packageManager":"@scope/pnpm@1.0.0"}"#,
            r#"{"packageManager":123}"#,
        ] {
            let dir = TempDir::new();
            dir.write("package.json", contents);
            let project = detect_js(&dir.path);
            assert!(project.managers.is_empty(), "contents: {contents}");
            assert!(project.warning.is_some(), "contents: {contents}");
        }
    }

    #[test]
    fn reports_malformed_or_non_object_package_json_and_still_reads_locks() {
        let malformed = TempDir::new();
        malformed.write("package.json", "not json");
        malformed.write("pnpm-lock.yaml", "");
        let project = detect_js(&malformed.path);
        assert_eq!(project.managers, vec!["pnpm"]);
        assert!(
            project
                .warning
                .unwrap()
                .contains("Cannot parse package.json")
        );

        let non_object = TempDir::new();
        non_object.write("package.json", "[]");
        let project = detect_js(&non_object.path);
        assert!(project.managers.is_empty());
        assert!(
            project
                .warning
                .unwrap()
                .contains("Invalid package.json: expected an object")
        );
    }

    #[test]
    fn detects_nextjs_app_router_and_pages_router_distinctly() {
        let app = TempDir::new();
        app.write(
            "package.json",
            r#"{"packageManager":"pnpm@10","dependencies":{"next":"^16.4.6"}}"#,
        );
        fs::create_dir_all(app.path.join("src/app")).unwrap();
        app.write(
            "src/app/layout.tsx",
            "export default function Layout() {}\n",
        );
        let project = detect_js(&app.path);
        assert_eq!(project.frameworks.len(), 1);
        let framework = &project.frameworks[0];
        assert_eq!(framework.id, "nextjs");
        assert_eq!(framework.router, Some("app"));
        assert_eq!(framework.version.as_deref(), Some("^16.4.6"));
        assert!(framework.warning.is_none());
        assert!(
            framework
                .evidence
                .iter()
                .any(|entry| entry == "app:src/app")
        );

        let pages = TempDir::new();
        pages.write(
            "package.json",
            r#"{"packageManager":"pnpm@10","dependencies":{"next":"^15.0.0"}}"#,
        );
        fs::create_dir_all(pages.path.join("pages")).unwrap();
        pages.write("pages/index.tsx", "export default function Home() {}\n");
        let project = detect_js(&pages.path);
        let framework = &project.frameworks[0];
        assert_eq!(framework.router, Some("pages"));
        assert!(framework.warning.as_deref().unwrap().contains("App Router"));

        let missing = TempDir::new();
        missing.write(
            "package.json",
            r#"{"packageManager":"pnpm@10","dependencies":{"next":"^16.0.0"}}"#,
        );
        let project = detect_js(&missing.path);
        let framework = &project.frameworks[0];
        assert_eq!(framework.router, None);
        assert!(
            framework
                .warning
                .as_deref()
                .unwrap()
                .contains("no App Router directory")
        );

        let not_next = TempDir::new();
        not_next.write(
            "package.json",
            r#"{"packageManager":"pnpm@10","dependencies":{"zod":"^4.0.0"}}"#,
        );
        let project = detect_js(&not_next.path);
        assert!(project.frameworks.is_empty());
    }

    #[test]
    fn detects_javascript_rust_and_go_frameworks_without_execution() {
        let express = TempDir::new();
        express.write(
            "package.json",
            r#"{"packageManager":"pnpm@10","dependencies":{"express":"^5.3.0","astro":"^7.5.2"},"devDependencies":{"fastify":"^5.0.0"}}"#,
        );
        let project = detect_js(&express.path);
        let ids: Vec<_> = project
            .frameworks
            .iter()
            .map(|framework| framework.id)
            .collect();
        assert!(ids.contains(&"express"));
        assert!(ids.contains(&"astro"));
        assert!(ids.contains(&"fastify"));

        let rust = TempDir::new();
        rust.write(
            "Cargo.toml",
            "[package]\nname = \"fixture\"\nversion = \"0.1.0\"\n\n[dependencies]\naxum = \"0.8\"\n",
        );
        let project = detect(&rust.path)
            .into_iter()
            .find(|project| project.ecosystem == "Rust")
            .unwrap();
        assert_eq!(project.frameworks.len(), 1);
        assert_eq!(project.frameworks[0].id, "axum");
        assert_eq!(project.frameworks[0].version.as_deref(), Some("0.8"));

        let go = TempDir::new();
        go.write(
            "go.mod",
            "module example.test/app\n\ngo 1.27\n\nrequire github.com/gin-gonic/gin v1.12.0\n",
        );
        let project = detect(&go.path)
            .into_iter()
            .find(|project| project.ecosystem == "Go")
            .unwrap();
        assert_eq!(project.frameworks.len(), 1);
        assert_eq!(project.frameworks[0].id, "gin");
        assert_eq!(project.frameworks[0].version.as_deref(), Some("1.12.0"));
    }

    #[test]
    fn unavailable_tool_reports_false() {
        assert!(!available("porto-test-missing-executable"));
    }
}
