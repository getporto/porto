use std::{
    io::{Read, Write},
    net::{TcpListener, TcpStream},
    process::{Command, Output},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    thread::{self, JoinHandle},
    time::Duration,
};

struct Server {
    url: String,
    stop: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
}

impl Server {
    fn start() -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        listener.set_nonblocking(true).unwrap();
        let address = listener.local_addr().unwrap();
        let stop = Arc::new(AtomicBool::new(false));
        let stop_thread = Arc::clone(&stop);
        let thread = thread::spawn(move || {
            while !stop_thread.load(Ordering::Relaxed) {
                match listener.accept() {
                    Ok((stream, _)) => respond(stream),
                    Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {
                        thread::sleep(Duration::from_millis(5));
                    }
                    Err(_) => break,
                }
            }
        });
        Self {
            url: format!("http://{address}"),
            stop,
            thread: Some(thread),
        }
    }
}

impl Drop for Server {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

fn respond(mut stream: TcpStream) {
    let _ = stream.set_read_timeout(Some(Duration::from_secs(2)));
    let mut request = [0_u8; 4096];
    let Ok(count) = stream.read(&mut request) else {
        return;
    };
    let text = String::from_utf8_lossy(&request[..count]);
    let target = text
        .lines()
        .next()
        .and_then(|line| line.split_whitespace().nth(1))
        .unwrap_or("");
    let body = if target.starts_with("/api/packages") {
        r#"{
  "data": [
    {
      "name": "asaka",
      "owner": "qalainau",
      "kind": "package",
      "language": "go",
      "framework": "Laravel Go",
      "module": "github.com/qalainau/asaka",
      "description": "Admin panel framework for Laravel Go with Inertia React.",
      "install": "go get github.com/qalainau/asaka",
      "ported_from": null,
      "ports": [],
      "origin": "new",
      "official": false,
      "maintenance": {"status": "active", "label": "Active", "last_activity_at": "2026-12-17T14:28:38Z"},
      "stars": 28,
      "latest_version": "v0.63.0",
      "released_at": "2026-12-17T14:23:12Z",
      "license": "MIT",
      "archived": false,
      "repository": "https://github.com/qalainau/asaka",
      "url": "https://ferrypkg.xyz/packages/go/qalainau/asaka"
    },
    {
      "name": "tungsten",
      "owner": "florinp",
      "kind": "package",
      "language": "go",
      "framework": "Laravel Go",
      "module": "github.com/florinp/tungsten",
      "description": "Admin panel framework modelled on Filament.",
      "install": "go get github.com/florinp/tungsten",
      "origin": "new",
      "official": false,
      "maintenance": {"status": "active", "label": "Active"},
      "stars": 0,
      "latest_version": "v0.3.0",
      "license": "MIT",
      "repository": "https://github.com/florinp/tungsten",
      "url": "https://ferrypkg.xyz/packages/go/florinp/tungsten"
    }
  ]
}"#
    } else if target.contains("php_package=spatie%2Flaravel-permission") {
        r#"{
  "data": {
    "php_package": "spatie/laravel-permission",
    "original": {"description": "Permission handling for Laravel"},
    "go": [{
      "name": "laravel-permission-go",
      "owner": "spatie",
      "kind": "package",
      "language": "go",
      "framework": "Laravel Go",
      "module": "github.com/spatie/laravel-permission-go",
      "description": "Associate users with roles and permissions.",
      "install": "go get github.com/spatie/laravel-permission-go",
      "ported_from": "spatie/laravel-permission",
      "origin": "official_port",
      "official": true,
      "maintenance": {"status": "active", "label": "Active"},
      "stars": 11,
      "latest_version": "v0.1.5",
      "license": "MIT",
      "repository": "https://github.com/spatie/laravel-permission-go",
      "url": "https://ferrypkg.xyz/packages/go/spatie/laravel-permission-go"
    }],
    "rust": [],
    "built_in": {"go": null, "rust": null},
    "instead": {"go": null, "rust": null},
    "status": "go_only",
    "port_requests": 0
  }
}"#
    } else {
        r#"{
  "data": {
    "php_package": "filament/filament",
    "original": {"description": "Admin panel framework for Laravel."},
    "go": [],
    "rust": [],
    "built_in": {"go": null, "rust": null},
    "instead": {"go": null, "rust": null},
    "status": "not_ported",
    "port_requests": 0
  }
}"#
    };
    let header = format!(
        "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
        body.len()
    );
    let _ = stream.write_all(header.as_bytes());
    let _ = stream.write_all(body.as_bytes());
}

fn porto(args: &[&str], ferry_url: Option<&str>) -> Output {
    let mut command = Command::new(env!("CARGO_BIN_EXE_porto"));
    command
        .args(args)
        .env("PORTO_FERRY_URL", ferry_url.unwrap_or("http://127.0.0.1:1"));
    command.output().unwrap()
}

#[test]
fn filters_bundled_recipes_by_ecosystem_and_framework() {
    let php = porto(&["search", "filament", "--php"], None);
    assert!(php.status.success(), "{php:?}");
    let php_text = String::from_utf8_lossy(&php.stdout);
    assert!(
        php_text.contains("filament/laravel-php@0.1.0"),
        "{php_text}"
    );
    assert!(
        !php_text.contains("dashild/nextjs-app-router"),
        "{php_text}"
    );

    let next = porto(&["search", "tailwind", "--js", "--framework", "next"], None);
    assert!(next.status.success(), "{next:?}");
    let next_text = String::from_utf8_lossy(&next.stdout);
    assert!(
        next_text.contains("tailwindcss/nextjs-app-router@0.1.0"),
        "{next_text}"
    );
    assert!(!next_text.contains("tailwindcss/astro"), "{next_text}");

    let rust = porto(&["search", "serde", "--rust", "--framework", "axum"], None);
    assert!(rust.status.success(), "{rust:?}");
    let rust_text = String::from_utf8_lossy(&rust.stdout);
    assert!(rust_text.contains("serde/axum@0.1.0"), "{rust_text}");
    assert_eq!(rust_text.matches("— package").count(), 1, "{rust_text}");

    let go = porto(&["search", "uuid", "--go", "--framework", "gin"], None);
    assert!(go.status.success(), "{go:?}");
    let go_text = String::from_utf8_lossy(&go.stdout);
    assert!(go_text.contains("uuid/gin@0.1.0"), "{go_text}");
    assert_eq!(go_text.matches("— package").count(), 1, "{go_text}");

    let conflict = porto(&["search", "serde", "--go", "--framework", "axum"], None);
    assert!(!conflict.status.success());
    assert!(
        String::from_utf8_lossy(&conflict.stderr)
            .contains("does not belong to the go ecosystem filter")
    );

    let unknown = porto(&["search", "serde", "--framework", "unknown"], None);
    assert!(!unknown.status.success());
    assert!(String::from_utf8_lossy(&unknown.stderr).contains("Unknown framework"));
}

#[test]
fn falls_back_to_ferry_alternatives_and_formats_ports() {
    let server = Server::start();

    // No Go recipe for filament: automatic Ferry fallback lists alternatives.
    let fallback = porto(&["search", "filament", "--go"], Some(&server.url));
    assert!(fallback.status.success(), "{fallback:?}");
    let text = String::from_utf8_lossy(&fallback.stdout);
    for expected in [
        "No recipes found for \"filament\" in the bundled index with filters: go.",
        "Searching Ferry for Laravel Go packages",
        "qalainau/asaka — Similar/alternative (not a port) [go]",
        "florinp/tungsten — Similar/alternative (not a port) [go]",
        "go get github.com/qalainau/asaka",
        "not Porto recipes and never installed automatically",
    ] {
        assert!(text.contains(expected), "missing {expected:?} in {text}");
    }

    // --ferry skips recipes even when a local recipe matches the query.
    let direct = porto(
        &["search", "filament", "--php", "--ferry"],
        Some(&server.url),
    );
    assert!(!direct.status.success());
    assert!(String::from_utf8_lossy(&direct.stderr).contains("Ferry covers Laravel Go"));
    let direct = porto(
        &["search", "filament", "--go", "--ferry"],
        Some(&server.url),
    );
    assert!(direct.status.success(), "{direct:?}");
    let text = String::from_utf8_lossy(&direct.stdout);
    assert!(text.contains("Porto recipes skipped."), "{text}");
    assert!(text.contains("qalainau/asaka"), "{text}");
    assert!(!text.contains("filament/laravel-php@"), "{text}");

    // Composer query checks ports first, then alternatives when no port exists.
    let composer = porto(
        &["search", "filament/filament", "--go", "--ferry"],
        Some(&server.url),
    );
    assert!(composer.status.success(), "{composer:?}");
    let text = String::from_utf8_lossy(&composer.stdout);
    assert!(text.contains("Port status: not_ported"), "{text}");
    assert!(
        text.contains("No official or community Ferry ports listed"),
        "{text}"
    );
    assert!(text.contains("Alternatives built for Laravel Go"), "{text}");
    assert!(text.contains("qalainau/asaka"), "{text}");

    let official = porto(
        &["search", "spatie/laravel-permission", "--go", "--ferry"],
        Some(&server.url),
    );
    assert!(official.status.success(), "{official:?}");
    let text = String::from_utf8_lossy(&official.stdout);
    assert!(text.contains("Official port"), "{text}");
    assert!(text.contains("spatie/laravel-permission-go"), "{text}");
    assert!(
        text.contains("go get github.com/spatie/laravel-permission-go"),
        "{text}"
    );

    let bad = porto(
        &[
            "search",
            "filament",
            "--go",
            "--framework",
            "gin",
            "--ferry",
        ],
        Some(&server.url),
    );
    assert!(!bad.status.success());
    assert!(String::from_utf8_lossy(&bad.stderr).contains("--framework filters"));
}

#[test]
fn explicit_ferry_network_failure_is_an_error_but_fallback_is_a_warning() {
    let direct = porto(&["search", "filament", "--go", "--ferry"], None);
    assert!(!direct.status.success());
    assert!(String::from_utf8_lossy(&direct.stderr).contains("Cannot search Ferry"));

    let fallback = porto(&["search", "not-a-recipe-anywhere", "--go"], None);
    assert!(fallback.status.success(), "{fallback:?}");
    assert!(String::from_utf8_lossy(&fallback.stdout).contains("No recipes found"));
    assert!(String::from_utf8_lossy(&fallback.stderr).contains("Ferry lookup unavailable"));
}
