use std::{
    io::{Read, Write},
    net::{TcpListener, TcpStream},
    path::PathBuf,
    process::{Command, Output},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    thread::{self, JoinHandle},
    time::Duration,
};

use sha2::{Digest, Sha256};

const FAKE_BINARY: &[u8] = b"verified-porto-release-binary";

fn current_asset() -> String {
    let target = match (std::env::consts::OS, std::env::consts::ARCH) {
        ("linux", "x86_64") => "x86_64-unknown-linux-gnu",
        ("linux", "aarch64") => "aarch64-unknown-linux-gnu",
        ("macos", "x86_64") => "x86_64-apple-darwin",
        ("macos", "aarch64") => "aarch64-apple-darwin",
        ("windows", "x86_64") => "x86_64-pc-windows-msvc",
        other => panic!("unsupported test platform: {other:?}"),
    };
    if target.contains("windows") {
        format!("porto-{target}.exe")
    } else {
        format!("porto-{target}")
    }
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

struct Server {
    base: String,
    stop: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
}

impl Server {
    fn start(bad_checksum: bool) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        listener.set_nonblocking(true).unwrap();
        let address = listener.local_addr().unwrap();
        let stop = Arc::new(AtomicBool::new(false));
        let stop_thread = Arc::clone(&stop);
        let asset = current_asset();
        let checksum = if bad_checksum {
            "0".repeat(64)
        } else {
            hex(&Sha256::digest(FAKE_BINARY))
        };
        let thread = thread::spawn(move || {
            while !stop_thread.load(Ordering::Relaxed) {
                match listener.accept() {
                    Ok((stream, _)) => respond(stream, &asset, &checksum),
                    Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {
                        thread::sleep(Duration::from_millis(5));
                    }
                    Err(_) => break,
                }
            }
        });
        Self {
            base: format!("http://{address}"),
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

fn respond(mut stream: TcpStream, asset: &str, checksum: &str) {
    let _ = stream.set_read_timeout(Some(Duration::from_secs(2)));
    let mut request = Vec::new();
    let mut buffer = [0_u8; 4096];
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
    let target = text
        .lines()
        .next()
        .and_then(|line| line.split_whitespace().nth(1))
        .unwrap_or("");
    let (status, body): (&str, Vec<u8>) = if target == "/releases/latest" {
        (
            "200 OK",
            br#"{"tag_name":"v9.9.9","draft":false,"prerelease":false}"#.to_vec(),
        )
    } else if target == "/download/v9.9.9/SHA256SUMS" {
        ("200 OK", format!("{checksum}  {asset}\n").into_bytes())
    } else if target == format!("/download/v9.9.9/{asset}") {
        ("200 OK", FAKE_BINARY.to_vec())
    } else {
        ("404 Not Found", Vec::new())
    };
    let header = format!(
        "HTTP/1.1 {status}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
        body.len()
    );
    let _ = stream.write_all(header.as_bytes());
    let _ = stream.write_all(&body);
}

fn command(binary: &PathBuf, args: &[&str], server: &Server) -> Output {
    Command::new(binary)
        .args(args)
        .env(
            "PORTO_RELEASE_API_URL",
            format!("{}/releases/latest", server.base),
        )
        .env(
            "PORTO_RELEASE_BASE_URL",
            format!("{}/download", server.base),
        )
        .output()
        .unwrap()
}

#[cfg(any(unix, windows))]
fn temp_dir(prefix: &str) -> PathBuf {
    use std::fs;
    static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    loop {
        let path = std::env::temp_dir().join(format!(
            "porto-{prefix}-{}-{}",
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
fn check_and_dry_run_describe_binary_release_update() {
    let server = Server::start(false);
    let binary = PathBuf::from(env!("CARGO_BIN_EXE_porto"));
    let check = command(&binary, &["self-update", "--check"], &server);
    assert!(check.status.success(), "{check:?}");
    let text = String::from_utf8_lossy(&check.stdout);
    assert!(text.contains("Update available: 0.2.2 -> v9.9.9"), "{text}");
    assert!(
        text.contains(&format!("Asset: {}", current_asset())),
        "{text}"
    );

    let dry_run = command(&binary, &["self-update", "--dry-run"], &server);
    assert!(dry_run.status.success(), "{dry_run:?}");
    let text = String::from_utf8_lossy(&dry_run.stdout);
    assert!(
        text.contains(&format!(
            "Would download: {}/download/v9.9.9/{}",
            server.base,
            current_asset()
        )),
        "{text}"
    );
    assert!(text.contains("Would verify SHA-256 from:"), "{text}");
    assert!(text.contains("Would replace:"), "{text}");
}

#[cfg(unix)]
#[test]
fn replaces_copied_binary_with_verified_release_asset() {
    use std::fs;
    use std::os::unix::fs::PermissionsExt;

    let server = Server::start(false);
    let directory = temp_dir("self-update-real");
    let binary = directory.join("porto");
    fs::copy(env!("CARGO_BIN_EXE_porto"), &binary).unwrap();
    fs::set_permissions(&binary, fs::Permissions::from_mode(0o755)).unwrap();
    let output = command(&binary, &["self-update", "--yes"], &server);
    assert!(output.status.success(), "{output:?}");
    let text = String::from_utf8_lossy(&output.stdout);
    assert!(text.contains("Downloading Porto v9.9.9"), "{text}");
    assert!(text.contains("Self-update completed."), "{text}");
    assert_eq!(fs::read(&binary).unwrap(), FAKE_BINARY);
    let _ = fs::remove_dir_all(directory);
}

#[cfg(windows)]
#[test]
fn replaces_copied_binary_with_verified_release_asset_on_windows() {
    use std::{
        fs, thread,
        time::{Duration, Instant},
    };

    let server = Server::start(false);
    let directory = temp_dir("self-update-real");
    let binary = directory.join("porto.exe");
    fs::copy(env!("CARGO_BIN_EXE_porto"), &binary).unwrap();
    let output = command(&binary, &["self-update", "--yes"], &server);
    assert!(output.status.success(), "{output:?}");
    let text = String::from_utf8_lossy(&output.stdout);
    assert!(text.contains("Downloading Porto v9.9.9"), "{text}");
    assert!(text.contains("Self-update completed."), "{text}");
    assert_eq!(fs::read(&binary).unwrap(), FAKE_BINARY);

    let deadline = Instant::now() + Duration::from_secs(20);
    loop {
        let pending = fs::read_dir(&directory)
            .unwrap()
            .filter_map(Result::ok)
            .any(|entry| {
                entry
                    .file_name()
                    .to_string_lossy()
                    .starts_with(".porto-update-")
            });
        if !pending {
            break;
        }
        assert!(
            Instant::now() < deadline,
            "timed out waiting for Windows self-update cleanup in {}",
            directory.display()
        );
        thread::sleep(Duration::from_millis(100));
    }
    let _ = fs::remove_dir_all(directory);
}

#[cfg(unix)]
#[test]
fn checksum_mismatch_leaves_existing_binary_unchanged() {
    use std::fs;
    use std::os::unix::fs::PermissionsExt;

    let server = Server::start(true);
    let directory = temp_dir("self-update-bad");
    let binary = directory.join("porto");
    fs::copy(env!("CARGO_BIN_EXE_porto"), &binary).unwrap();
    fs::set_permissions(&binary, fs::Permissions::from_mode(0o755)).unwrap();
    let original = fs::read(&binary).unwrap();
    let output = command(&binary, &["self-update", "--yes"], &server);
    assert!(!output.status.success(), "{output:?}");
    assert!(
        String::from_utf8_lossy(&output.stderr).contains("checksum verification failed"),
        "{output:?}"
    );
    assert_eq!(fs::read(&binary).unwrap(), original);
    let _ = fs::remove_dir_all(directory);
}
