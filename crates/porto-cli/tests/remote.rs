use std::{
    fs,
    io::{Read, Write},
    net::{TcpListener, TcpStream},
    path::{Path, PathBuf},
    process::{Command, Output},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    thread::{self, JoinHandle},
    time::Duration,
};

struct TempDir(PathBuf);

impl TempDir {
    fn new(prefix: &str) -> Self {
        static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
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

struct Server {
    url: String,
    stop: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
}

impl Server {
    fn start(directory: PathBuf) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        listener.set_nonblocking(true).unwrap();
        let address = listener.local_addr().unwrap();
        let stop = Arc::new(AtomicBool::new(false));
        let stop_thread = Arc::clone(&stop);
        let thread = thread::spawn(move || {
            while !stop_thread.load(Ordering::Relaxed) {
                match listener.accept() {
                    Ok((stream, _)) => respond(stream, &directory),
                    Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {
                        thread::sleep(Duration::from_millis(5));
                    }
                    Err(_) => break,
                }
            }
        });
        Self {
            url: format!("http://{address}/bundle.json"),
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

fn respond(mut stream: TcpStream, directory: &Path) {
    let _ = stream.set_read_timeout(Some(Duration::from_secs(2)));
    let mut request = Vec::new();
    let mut buffer = [0_u8; 2048];
    loop {
        match stream.read(&mut buffer) {
            Ok(0) => break,
            Ok(count) => {
                request.extend_from_slice(&buffer[..count]);
                if request.windows(4).any(|window| window == b"\r\n\r\n")
                    || request.len() >= 16 * 1024
                {
                    break;
                }
            }
            Err(_) => return,
        }
    }
    let text = String::from_utf8_lossy(&request);
    let name = text
        .lines()
        .next()
        .and_then(|line| line.split_whitespace().nth(1))
        .and_then(|path| path.strip_prefix('/'))
        .unwrap_or("");
    if !matches!(name, "bundle.json" | "bundle.json.sig") {
        let _ = stream
            .write_all(b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n");
        return;
    }
    let body = fs::read(directory.join(name)).unwrap_or_default();
    let status = if directory.join(name).is_file() {
        "200 OK"
    } else {
        "404 Not Found"
    };
    let header = format!(
        "HTTP/1.1 {status}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
        body.len()
    );
    let _ = stream.write_all(header.as_bytes());
    let _ = stream.write_all(&body);
}

fn workspace() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn porto(args: &[&str], cache: Option<&Path>, path: Option<&Path>) -> Output {
    let mut command = Command::new(env!("CARGO_BIN_EXE_porto"));
    if let Some(path) = path {
        command.arg("--path").arg(path);
    }
    command.args(args).env("PATH", "").env(
        "PORTO_CACHE_DIR",
        cache.unwrap_or_else(|| Path::new("/nonexistent")),
    );
    command.output().unwrap()
}

#[test]
fn verifies_signed_remote_bundle_caches_and_rejects_tampering() {
    let fixture = TempDir::new("remote");
    let cache = fixture.0.join("cache");
    let bundle = fixture.0.join("bundle.json");
    let signature = fixture.0.join("bundle.json.sig");
    let key = fixture.0.join("signing-key");
    let recipes = workspace().join("recipes");

    let generated = porto(
        &[
            "recipe",
            "bundle",
            "--recipes-dir",
            recipes.to_str().unwrap(),
            "--output",
            bundle.to_str().unwrap(),
        ],
        Some(&cache),
        None,
    );
    assert!(generated.status.success(), "{generated:?}");
    let keygen = porto(
        &["recipe", "keygen", "--output", key.to_str().unwrap()],
        Some(&cache),
        None,
    );
    assert!(keygen.status.success(), "{keygen:?}");
    let keygen_stdout = String::from_utf8_lossy(&keygen.stdout);
    let public_key = keygen_stdout
        .lines()
        .find_map(|line| line.strip_prefix("Public key (hex): "))
        .unwrap()
        .trim()
        .to_owned();
    assert_eq!(public_key.len(), 64);
    let other_key_file = fixture.0.join("other-key");
    let other_keygen = porto(
        &[
            "recipe",
            "keygen",
            "--output",
            other_key_file.to_str().unwrap(),
        ],
        Some(&cache),
        None,
    );
    assert!(other_keygen.status.success(), "{other_keygen:?}");
    let other_public_key = String::from_utf8_lossy(&other_keygen.stdout)
        .lines()
        .find_map(|line| line.strip_prefix("Public key (hex): "))
        .unwrap()
        .trim()
        .to_owned();
    let signed = porto(
        &[
            "recipe",
            "sign",
            "--input",
            bundle.to_str().unwrap(),
            "--output",
            signature.to_str().unwrap(),
            "--key-file",
            key.to_str().unwrap(),
        ],
        Some(&cache),
        None,
    );
    assert!(signed.status.success(), "{signed:?}");
    assert!(!String::from_utf8_lossy(&signed.stdout).contains("Public key"));

    let original_bundle = fs::read(&bundle).unwrap();
    let original_signature = fs::read(&signature).unwrap();
    let server = Server::start(fixture.0.clone());
    let url = server.url.clone();

    let search = porto(
        &[
            "search",
            "tailwind",
            "--remote",
            &url,
            "--public-key",
            &public_key,
        ],
        Some(&cache),
        None,
    );
    assert!(search.status.success(), "{search:?}");
    let text = String::from_utf8_lossy(&search.stdout);
    assert!(text.contains("tailwindcss/astro@0.2.0"));
    assert!(text.contains("source: verified remote"));
    assert!(fs::read_dir(cache.join("porto/recipes")).unwrap().count() >= 2);

    let astro = fixture.0.join("astro");
    fs::create_dir_all(astro.join("src/pages")).unwrap();
    fs::write(
        astro.join("package.json"),
        r#"{"packageManager":"pnpm@10","dependencies":{"astro":"^7.5.2"}}"#,
    )
    .unwrap();
    fs::write(
        astro.join("astro.config.mjs"),
        "import { defineConfig } from 'astro/config';\n\nexport default defineConfig({});\n",
    )
    .unwrap();
    fs::write(astro.join("src/pages/index.astro"), "<h1>Hello</h1>\n").unwrap();
    let before = fs::read(astro.join("package.json")).unwrap();
    let integrate = porto(
        &[
            "integrate",
            "tailwindcss",
            "--remote",
            &url,
            "--public-key",
            &public_key,
            "--dry-run",
        ],
        Some(&cache),
        Some(&astro),
    );
    assert!(integrate.status.success(), "{integrate:?}");
    let text = String::from_utf8_lossy(&integrate.stdout);
    assert!(text.contains("verified remote registry"));
    assert!(text.contains("pnpm add tailwindcss@^4"));
    assert_eq!(fs::read(astro.join("package.json")).unwrap(), before);
    assert!(!astro.join("src/styles/global.css").exists());

    // A changed bundle fails signature verification.
    let mut tampered = original_bundle.clone();
    tampered.push(b'\n');
    fs::write(&bundle, &tampered).unwrap();
    let rejected = porto(
        &[
            "search",
            "tailwind",
            "--remote",
            &url,
            "--public-key",
            &public_key,
        ],
        Some(&cache),
        None,
    );
    assert!(!rejected.status.success());
    assert!(String::from_utf8_lossy(&rejected.stderr).contains("signature verification failed"));
    fs::write(&bundle, &original_bundle).unwrap();

    // A corrupted detached signature is rejected.
    fs::write(&signature, "00".repeat(64) + "\n").unwrap();
    let rejected = porto(
        &[
            "search",
            "tailwind",
            "--remote",
            &url,
            "--public-key",
            &public_key,
        ],
        Some(&cache),
        None,
    );
    assert!(!rejected.status.success());
    assert!(String::from_utf8_lossy(&rejected.stderr).contains("signature verification failed"));
    fs::write(&signature, &original_signature).unwrap();

    // A validly signed bundle whose metadata does not match content is rejected.
    let mut bundle_json: serde_json::Value = serde_json::from_slice(&original_bundle).unwrap();
    bundle_json["recipes"][0]["content"] = serde_json::Value::String("not-a-recipe".into());
    fs::write(&bundle, serde_json::to_vec(&bundle_json).unwrap()).unwrap();
    let signed_bad = porto(
        &[
            "recipe",
            "sign",
            "--input",
            bundle.to_str().unwrap(),
            "--output",
            signature.to_str().unwrap(),
            "--key-file",
            key.to_str().unwrap(),
        ],
        Some(&cache),
        None,
    );
    assert!(signed_bad.status.success(), "{signed_bad:?}");
    let rejected = porto(
        &[
            "search",
            "tailwind",
            "--remote",
            &url,
            "--public-key",
            &public_key,
        ],
        Some(&cache),
        None,
    );
    assert!(!rejected.status.success());
    let _ = rejected;
    fs::write(&bundle, &original_bundle).unwrap();
    fs::write(&signature, &original_signature).unwrap();

    // A wrong trusted key fails.
    let rejected = porto(
        &[
            "search",
            "tailwind",
            "--remote",
            &url,
            "--public-key",
            &other_public_key,
        ],
        Some(&cache),
        None,
    );
    assert!(!rejected.status.success());
    assert!(String::from_utf8_lossy(&rejected.stderr).contains("signature verification failed"));

    // Offline uses the previously verified cache without the server.
    drop(server);
    let offline = porto(
        &[
            "search",
            "filament",
            "--remote",
            &url,
            "--public-key",
            &public_key,
            "--offline",
        ],
        Some(&cache),
        None,
    );
    assert!(offline.status.success(), "{offline:?}");
    let text = String::from_utf8_lossy(&offline.stdout);
    assert!(text.contains("filament/laravel-php@0.1.0"));
    assert!(text.contains("source: verified cache"));

    // Corrupting a cached file invalidates it on the next offline load.
    for entry in fs::read_dir(cache.join("porto/recipes")).unwrap() {
        let path = entry.unwrap().path();
        if path
            .extension()
            .is_some_and(|extension| extension == "json")
        {
            let mut bytes = fs::read(&path).unwrap();
            bytes.push(b'x');
            fs::write(path, bytes).unwrap();
        }
    }
    let rejected = porto(
        &[
            "search",
            "filament",
            "--remote",
            &url,
            "--public-key",
            &public_key,
            "--offline",
        ],
        Some(&cache),
        None,
    );
    assert!(!rejected.status.success());
    assert!(String::from_utf8_lossy(&rejected.stderr).contains("signature verification failed"));

    // A custom remote URL without a key fails before any request.
    let missing_key = porto(
        &["search", "tailwind", "--remote", &url],
        Some(&cache),
        None,
    );
    assert!(!missing_key.status.success());
    assert!(
        String::from_utf8_lossy(&missing_key.stderr)
            .contains("custom --remote URL requires an explicit --public-key")
    );

    // Unsupported URL schemes fail before any request.
    let bad_url = porto(
        &[
            "search",
            "tailwind",
            "--remote",
            "file:///tmp/bundle.json",
            "--public-key",
            &public_key,
        ],
        Some(&cache),
        None,
    );
    assert!(!bad_url.status.success());
    assert!(String::from_utf8_lossy(&bad_url.stderr).contains("must use http:// or https://"));
}
