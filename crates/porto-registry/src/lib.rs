//! Remote static recipe registry loading, signing, and verification.

use std::{
    collections::BTreeMap,
    env, fs,
    io::Read,
    path::{Component, Path, PathBuf},
    time::Duration,
};

use ed25519_dalek::{Signature, Signer, SigningKey, Verifier, VerifyingKey};
pub mod ferry;

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

const BUNDLE_SCHEMA: u32 = 1;
/// Official static catalog asset hosted on GitHub Releases until getporto.dev exists.
pub const OFFICIAL_REGISTRY_URL: &str =
    "https://github.com/getporto/porto/releases/latest/download/porto-recipes-registry.json";
/// Ed25519 public key configured for the official `getporto/porto` recipes-publish environment.
pub const OFFICIAL_REGISTRY_PUBLIC_KEY: &str =
    "666cddbd0adf7f0f4231205ec5983286e4800b7355b8613a9a98165ab37726b5";
const MAX_BUNDLE_BYTES: u64 = 4 * 1024 * 1024;
const MAX_SIGNATURE_BYTES: u64 = 256;
const MAX_KEY_BYTES: u64 = 256;
const MAX_ENTRIES: usize = 1024;

#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct SignedBundle {
    schema: u32,
    recipes: Vec<BundleEntry>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BundleEntry {
    pub id: String,
    pub version: String,
    pub package: String,
    pub aliases: Vec<String>,
    pub framework: String,
    pub path: String,
    pub sha256: String,
    content: String,
}

#[derive(Debug)]
pub struct RemoteBundle {
    recipes: Vec<BundleEntry>,
}

impl RemoteBundle {
    pub fn entries(&self) -> &[BundleEntry] {
        &self.recipes
    }

    pub fn search(&self, query: &str) -> Vec<&BundleEntry> {
        let query = query.to_lowercase();
        self.recipes
            .iter()
            .filter(|entry| {
                entry.id.to_lowercase().contains(&query)
                    || entry.package.to_lowercase().contains(&query)
                    || entry.framework.contains(&query)
                    || entry.aliases.iter().any(|alias| alias.contains(&query))
            })
            .collect()
    }

    pub fn recipe_for(&self, package: &str, preferred_frameworks: &[&str]) -> Result<&str, String> {
        let matches: Vec<_> = self
            .recipes
            .iter()
            .filter(|entry| {
                entry.package == package || entry.aliases.iter().any(|alias| alias == package)
            })
            .collect();
        let Some(first) = matches.first() else {
            return Err(format!(
                "No remote recipe targets {package:?}. Run porto search against the same registry."
            ));
        };
        if matches.len() == 1 {
            return Ok(&first.content);
        }
        if !preferred_frameworks.is_empty() {
            let filtered: Vec<_> = matches
                .into_iter()
                .filter(|entry| preferred_frameworks.contains(&entry.framework.as_str()))
                .collect();
            if filtered.len() == 1 {
                return Ok(&filtered[0].content);
            }
        }
        Err(format!(
            "Multiple remote recipes match {package:?}. Select a framework with a matching project or use a local recipe."
        ))
    }

    fn parse(input: &str) -> Result<Self, String> {
        let bundle: SignedBundle = serde_json::from_str(input)
            .map_err(|error| format!("Invalid signed recipe registry JSON: {error}"))?;
        validate_bundle(bundle).map(|recipes| Self { recipes })
    }
}

impl SignedBundle {
    fn from_catalog(recipes_dir: &Path) -> Result<Self, String> {
        let mut recipes: Vec<_> = porto_recipes::registry::catalog(recipes_dir)?
            .into_iter()
            .map(|recipe| {
                let summary = recipe.summary;
                BundleEntry {
                    id: summary.id,
                    version: summary.version,
                    package: summary.package,
                    aliases: summary.aliases,
                    framework: summary.framework,
                    path: recipe.path,
                    sha256: porto_recipes::registry::hex_digest(recipe.content.as_bytes()),
                    content: recipe.content,
                }
            })
            .collect();
        recipes.sort_by(|left, right| left.id.cmp(&right.id));
        let bundle = Self {
            schema: BUNDLE_SCHEMA,
            recipes,
        };
        let recipes = validate_bundle(bundle)?;
        Ok(Self {
            schema: BUNDLE_SCHEMA,
            recipes,
        })
    }
}

fn validate_bundle(bundle: SignedBundle) -> Result<Vec<BundleEntry>, String> {
    if bundle.schema != BUNDLE_SCHEMA {
        return Err("Unsupported signed recipe registry schema; expected 1.".into());
    }
    if bundle.recipes.len() > MAX_ENTRIES {
        return Err(format!(
            "Signed recipe registry exceeds {MAX_ENTRIES} entries."
        ));
    }
    let mut ids = BTreeMap::new();
    for entry in &bundle.recipes {
        let summary = porto_recipes::inspect_recipe_content(&entry.content)?;
        if entry.id != summary.id
            || entry.version != summary.version
            || entry.package != summary.package
            || entry.aliases != summary.aliases
            || entry.framework != summary.framework
            || !safe_relative_path(&entry.path)
            || entry.sha256 != porto_recipes::registry::hex_digest(entry.content.as_bytes())
        {
            return Err(format!(
                "Recipe metadata or digest does not match embedded content: {:?}.",
                entry.id
            ));
        }
        if ids.insert(entry.id.as_str(), ()).is_some() {
            return Err(format!("Duplicate recipe ID in registry: {}.", entry.id));
        }
    }
    Ok(bundle.recipes)
}

fn safe_relative_path(path: &str) -> bool {
    !path.is_empty()
        && !path.contains('\\')
        && Path::new(path)
            .components()
            .all(|component| matches!(component, Component::Normal(_)))
}

/// Build an unsigned bundle ready to sign. The caller signs the exact returned bytes.
pub fn generate_bundle(recipes_dir: &Path) -> Result<String, String> {
    let bundle = SignedBundle::from_catalog(recipes_dir)?;
    let mut output = serde_json::to_string_pretty(&bundle)
        .map_err(|error| format!("Cannot serialize signed recipe registry: {error}"))?;
    output.push('\n');
    Ok(output)
}

pub fn generate_keypair() -> Result<(String, String), String> {
    let mut seed = [0_u8; 32];
    getrandom::getrandom(&mut seed)
        .map_err(|error| format!("Cannot read operating-system randomness: {error}"))?;
    let signing = SigningKey::from_bytes(&seed);
    Ok((
        encode_hex(&signing.verifying_key().to_bytes()),
        encode_hex(&seed),
    ))
}

pub fn public_key_from_seed(seed_hex: &str) -> Result<String, String> {
    let seed = decode_hex::<32>(seed_hex.trim())
        .map_err(|_| "Private signing key must be 32 bytes encoded as hex.".to_owned())?;
    Ok(encode_hex(
        &SigningKey::from_bytes(&seed).verifying_key().to_bytes(),
    ))
}

pub fn sign_bytes(bytes: &[u8], seed_hex: &str) -> Result<String, String> {
    let seed = decode_hex::<32>(seed_hex.trim())
        .map_err(|_| "Private signing key must be 32 bytes encoded as hex.".to_owned())?;
    let signing = SigningKey::from_bytes(&seed);
    let signature: Signature = signing.sign(bytes);
    let encoded = encode_hex(&signature.to_bytes());
    verify_bytes(
        bytes,
        &encoded,
        &encode_hex(&signing.verifying_key().to_bytes()),
    )?;
    Ok(encoded)
}

pub fn verify_bytes(bytes: &[u8], signature_hex: &str, public_key_hex: &str) -> Result<(), String> {
    let signature = decode_hex::<64>(signature_hex.trim())
        .map_err(|_| "Registry signature must be 64 bytes encoded as hex.".to_owned())?;
    let public_key = decode_hex::<32>(public_key_hex.trim())
        .map_err(|_| "Trusted public key must be 32 bytes encoded as hex.".to_owned())?;
    let verifier = VerifyingKey::from_bytes(&public_key)
        .map_err(|_| "Trusted public key is not a valid Ed25519 key.".to_owned())?;
    let signature = Signature::from_slice(&signature)
        .map_err(|_| "Registry signature is invalid.".to_owned())?;
    verifier
        .verify(bytes, &signature)
        .map_err(|_| "Registry signature verification failed.".to_owned())
}

pub fn read_key_file(path: &Path) -> Result<String, String> {
    let metadata = path
        .metadata()
        .map_err(|error| format!("Cannot inspect signing key file: {error}"))?;
    if !metadata.is_file() || metadata.len() > MAX_KEY_BYTES {
        return Err(format!(
            "Signing key file must be a regular file of at most {MAX_KEY_BYTES} bytes."
        ));
    }
    let mut key = String::new();
    fs::File::open(path)
        .and_then(|file| file.take(MAX_KEY_BYTES + 1).read_to_string(&mut key))
        .map_err(|error| format!("Cannot read signing key file: {error}"))?;
    let key = key.trim();
    decode_hex::<32>(key)
        .map_err(|_| "Private signing key must be 32 bytes encoded as hex.".to_owned())?;
    Ok(key.to_owned())
}

/// Use an explicit key for custom URLs; official getporto/porto release URLs
/// can default to the official key, and signature verification still enforces trust.
pub fn resolve_public_key(url: &str, provided: Option<&str>) -> Result<String, String> {
    if let Some(key) = provided {
        return Ok(key.trim().to_owned());
    }
    let normalized = url.to_ascii_lowercase();
    if normalized == OFFICIAL_REGISTRY_URL.to_ascii_lowercase()
        || normalized.starts_with("https://github.com/getporto/porto/releases/")
    {
        return Ok(OFFICIAL_REGISTRY_PUBLIC_KEY.to_owned());
    }
    Err("A custom --remote URL requires an explicit --public-key.".into())
}

pub fn load_remote(url: &str, public_key_hex: &str, offline: bool) -> Result<RemoteBundle, String> {
    validate_url(url)?;
    decode_hex::<32>(public_key_hex.trim())
        .map_err(|_| "Trusted public key must be 32 bytes encoded as hex.".to_owned())?;
    if offline {
        let (bundle, signature) = read_cache(url)?;
        verify_bytes(&bundle, &signature, public_key_hex)?;
        let text = String::from_utf8(bundle)
            .map_err(|_| "Cached recipe registry is not valid UTF-8.".to_owned())?;
        return RemoteBundle::parse(&text);
    }

    let bundle = fetch(url, MAX_BUNDLE_BYTES, "recipe registry")?;
    let signature_bytes = fetch(
        &format!("{url}.sig"),
        MAX_SIGNATURE_BYTES,
        "registry signature",
    )?;
    let signature = std::str::from_utf8(&signature_bytes)
        .map_err(|_| "Registry signature is not valid UTF-8.".to_owned())?
        .trim()
        .to_owned();
    verify_bytes(&bundle, &signature, public_key_hex)?;
    let text = String::from_utf8(bundle.clone())
        .map_err(|_| "Recipe registry is not valid UTF-8.".to_owned())?;
    let parsed = RemoteBundle::parse(&text)?;
    let _ = write_cache(url, &bundle, signature.as_bytes());
    Ok(parsed)
}

fn validate_url(url: &str) -> Result<(), String> {
    if url.len() > 2048
        || !(url.starts_with("http://") || url.starts_with("https://"))
        || url
            .chars()
            .any(|character| character.is_whitespace() || character.is_control())
    {
        return Err("Recipe registry URL must use http:// or https:// without whitespace or control characters.".into());
    }
    Ok(())
}

fn fetch(url: &str, limit: u64, description: &str) -> Result<Vec<u8>, String> {
    fetch_with_accept(url, limit, description, "application/vnd.github+json")
}

fn fetch_with_accept(
    url: &str,
    limit: u64,
    description: &str,
    accept: &str,
) -> Result<Vec<u8>, String> {
    let agent = ureq::AgentBuilder::new()
        .user_agent(concat!("porto/", env!("CARGO_PKG_VERSION")))
        .timeout_connect(Duration::from_secs(10))
        .timeout_read(Duration::from_secs(20))
        .timeout_write(Duration::from_secs(20))
        .build();
    let response = agent
        .get(url)
        .set("Accept", accept)
        .call()
        .map_err(|error| match error {
            ureq::Error::Status(code, _) => {
                format!("Cannot download {description} ({url}): HTTP {code}.")
            }
            other => format!("Cannot download {description} ({url}): {other}."),
        })?;
    let mut bytes = Vec::new();
    response
        .into_reader()
        .take(limit + 1)
        .read_to_end(&mut bytes)
        .map_err(|error| format!("Cannot read {description} ({url}): {error}."))?;
    if bytes.len() as u64 > limit {
        return Err(format!("Downloaded {description} exceeds {limit} bytes."));
    }
    Ok(bytes)
}

const LATEST_RELEASE_API_URL: &str = "https://api.github.com/repos/getporto/porto/releases/latest";
const RELEASE_DOWNLOAD_BASE_URL: &str = "https://github.com/getporto/porto/releases/download";
const RELEASE_TARGETS: [&str; 5] = [
    "x86_64-unknown-linux-gnu",
    "aarch64-unknown-linux-gnu",
    "aarch64-apple-darwin",
    "x86_64-apple-darwin",
    "x86_64-pc-windows-msvc",
];
const MAX_CHECKSUM_BYTES: u64 = 256 * 1024;
const MAX_RELEASE_BINARY_BYTES: u64 = 64 * 1024 * 1024;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Release {
    pub tag: String,
}

#[derive(Debug, Deserialize)]
struct GithubRelease {
    tag_name: String,
    #[serde(default)]
    draft: bool,
    #[serde(default)]
    prerelease: bool,
}

/// Resolve the latest stable Porto release tag.
pub fn latest_porto_release() -> Result<Release, String> {
    let url = latest_release_api_url()?;
    let bytes = fetch(&url, 256 * 1024, "Porto release metadata")?;
    let release: GithubRelease = serde_json::from_slice(&bytes)
        .map_err(|error| format!("Invalid Porto release metadata: {error}"))?;
    if release.draft || release.prerelease {
        return Err("Latest Porto release is not a stable published release.".into());
    }
    release_version(&release.tag_name)
        .ok_or_else(|| format!("Invalid Porto release tag: {:?}.", release.tag_name))?;
    Ok(Release {
        tag: release.tag_name,
    })
}

fn latest_release_api_url() -> Result<String, String> {
    if cfg!(debug_assertions) {
        if let Ok(value) = env::var("PORTO_RELEASE_API_URL") {
            validate_url(&value)?;
            return Ok(value);
        }
    }
    Ok(LATEST_RELEASE_API_URL.to_owned())
}

fn release_download_base_url() -> Result<String, String> {
    let raw = if cfg!(debug_assertions) {
        env::var("PORTO_RELEASE_BASE_URL").unwrap_or_else(|_| RELEASE_DOWNLOAD_BASE_URL.to_owned())
    } else {
        RELEASE_DOWNLOAD_BASE_URL.to_owned()
    };
    let base = raw.trim().trim_end_matches('/').to_owned();
    validate_url(&base)?;
    Ok(base)
}

/// Name of the raw executable asset attached to official Porto releases.
pub fn release_asset_name(target: &str) -> Result<String, String> {
    if !RELEASE_TARGETS.contains(&target) {
        return Err(format!(
            "Unsupported Porto release target: {target:?}. Supported targets: {}.",
            RELEASE_TARGETS.join(", ")
        ));
    }
    if target.contains("windows") {
        Ok(format!("porto-{target}.exe"))
    } else {
        Ok(format!("porto-{target}"))
    }
}

/// Download URL for a raw release binary asset.
pub fn release_asset_url(tag: &str, target: &str) -> Result<String, String> {
    validate_release_tag(tag)?;
    let asset = release_asset_name(target)?;
    Ok(format!("{}/{tag}/{asset}", release_download_base_url()?))
}

/// Fetch and checksum-verify the raw Porto executable for the given release target.
pub fn fetch_porto_release_binary(tag: &str, target: &str) -> Result<Vec<u8>, String> {
    validate_release_tag(tag)?;
    let base = release_download_base_url()?;
    fetch_porto_release_binary_from(&base, tag, target)
}

fn validate_release_tag(tag: &str) -> Result<(), String> {
    release_version(tag)
        .map(|_| ())
        .ok_or_else(|| format!("Invalid Porto release tag: {tag:?}."))
}

fn fetch_porto_release_binary_from(
    base_url: &str,
    tag: &str,
    target: &str,
) -> Result<Vec<u8>, String> {
    validate_url(base_url)?;
    validate_release_tag(tag)?;
    let asset = release_asset_name(target)?;
    let base = base_url.trim_end_matches('/');
    let checksum_url = format!("{base}/{tag}/SHA256SUMS");
    let checksum_bytes = fetch_with_accept(
        &checksum_url,
        MAX_CHECKSUM_BYTES,
        "Porto release checksums",
        "*/*",
    )?;
    let checksum_text = std::str::from_utf8(&checksum_bytes)
        .map_err(|_| "Porto release checksums are not valid UTF-8.".to_owned())?;
    let expected = expected_sha256(checksum_text, &asset)
        .ok_or_else(|| format!("No SHA-256 checksum found for {asset} in SHA256SUMS."))?;
    let binary_url = format!("{base}/{tag}/{asset}");
    let bytes = fetch_with_accept(
        &binary_url,
        MAX_RELEASE_BINARY_BYTES,
        "Porto release binary",
        "application/octet-stream",
    )?;
    let actual = encode_hex(&Sha256::digest(&bytes));
    if actual != expected {
        return Err(format!("SHA-256 checksum verification failed for {asset}."));
    }
    Ok(bytes)
}

fn expected_sha256(checksums: &str, asset: &str) -> Option<String> {
    for line in checksums.lines() {
        let mut parts = line.split_whitespace();
        let Some(hash) = parts.next() else {
            continue;
        };
        let Some(name) = parts.next() else {
            continue;
        };
        let name = name.strip_prefix('*').unwrap_or(name);
        if name == asset && hash.len() == 64 && hash.bytes().all(|byte| byte.is_ascii_hexdigit()) {
            return Some(hash.to_ascii_lowercase());
        }
    }
    None
}

/// Parse a stable release tag such as `v0.1.0` into numeric components.
pub fn release_version(tag: &str) -> Option<(u64, u64, u64)> {
    let version = tag.strip_prefix('v')?;
    let mut parts = version.split('.');
    let mut parsed = [0_u64; 3];
    for part in &mut parsed {
        *part = parts.next()?.parse().ok()?;
    }
    parts
        .next()
        .is_none()
        .then_some((parsed[0], parsed[1], parsed[2]))
}

fn cache_paths(url: &str) -> Result<(PathBuf, PathBuf), String> {
    let base = if let Some(directory) = env::var_os("PORTO_CACHE_DIR") {
        PathBuf::from(directory)
    } else if let Some(directory) = env::var_os("XDG_CACHE_HOME") {
        PathBuf::from(directory)
    } else if let Some(directory) = env::var_os("HOME") {
        PathBuf::from(directory).join(".cache")
    } else if cfg!(windows) {
        env::var_os("LOCALAPPDATA")
            .map(PathBuf::from)
            .ok_or("Cannot determine cache directory; set PORTO_CACHE_DIR.")?
    } else {
        return Err("Cannot determine cache directory; set PORTO_CACHE_DIR.".into());
    };
    let directory = base.join("porto").join("recipes");
    let key = encode_hex(&Sha256::digest(url.as_bytes()));
    Ok((
        directory.join(format!("{key}.json")),
        directory.join(format!("{key}.sig")),
    ))
}

fn write_cache(url: &str, bundle: &[u8], signature: &[u8]) -> Result<(), String> {
    let (bundle_path, signature_path) = cache_paths(url)?;
    let directory = bundle_path
        .parent()
        .ok_or("Cache path has no parent directory.")?;
    fs::create_dir_all(directory)
        .map_err(|error| format!("Cannot create recipe cache directory: {error}"))?;
    fs::write(&bundle_path, bundle)
        .map_err(|error| format!("Cannot write recipe cache: {error}"))?;
    fs::write(&signature_path, signature)
        .map_err(|error| format!("Cannot write recipe cache signature: {error}"))?;
    Ok(())
}

fn read_cache(url: &str) -> Result<(Vec<u8>, String), String> {
    let (bundle_path, signature_path) = cache_paths(url)?;
    let bundle = read_limited(&bundle_path, MAX_BUNDLE_BYTES).map_err(|_| {
        format!(
            "No cached verified registry for {url}. Run without --offline once to populate the cache."
        )
    })?;
    let signature = read_limited(&signature_path, MAX_SIGNATURE_BYTES).map_err(|_| {
        format!("No cached signature for {url}. Run without --offline once to populate the cache.")
    })?;
    let signature = String::from_utf8(signature)
        .map_err(|_| "Cached registry signature is not valid UTF-8.".to_owned())?;
    Ok((bundle, signature.trim().to_owned()))
}

fn read_limited(path: &Path, limit: u64) -> Result<Vec<u8>, String> {
    let metadata = fs::metadata(path).map_err(|error| error.to_string())?;
    if !metadata.is_file() || metadata.len() > limit {
        return Err("Cached file has an invalid type or size.".into());
    }
    let mut bytes = Vec::new();
    fs::File::open(path)
        .and_then(|file| file.take(limit + 1).read_to_end(&mut bytes))
        .map_err(|error| error.to_string())?;
    if bytes.len() as u64 > limit {
        return Err("Cached file exceeds the size limit.".into());
    }
    Ok(bytes)
}

fn encode_hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

fn decode_hex<const N: usize>(value: &str) -> Result<[u8; N], String> {
    if value.len() != N * 2 {
        return Err("Invalid hex length.".into());
    }
    let mut output = [0_u8; N];
    for (index, slot) in output.iter_mut().enumerate() {
        *slot = u8::from_str_radix(&value[index * 2..index * 2 + 2], 16)
            .map_err(|_| "Invalid hex character.".to_owned())?;
    }
    Ok(output)
}

#[cfg(test)]
mod tests {
    use super::{
        OFFICIAL_REGISTRY_PUBLIC_KEY, OFFICIAL_REGISTRY_URL, encode_hex, expected_sha256,
        fetch_porto_release_binary_from, release_asset_name, release_version, resolve_public_key,
    };
    use sha2::{Digest, Sha256};
    use std::{
        io::{Read, Write},
        net::TcpListener,
        thread,
    };

    #[test]
    fn resolves_official_key_only_for_official_github_release_urls() {
        assert_eq!(
            resolve_public_key(OFFICIAL_REGISTRY_URL, None).unwrap(),
            OFFICIAL_REGISTRY_PUBLIC_KEY
        );
        assert_eq!(
            resolve_public_key(
                "https://github.com/getporto/porto/releases/download/v0.1.0/porto-recipes-registry.json",
                None,
            )
            .unwrap(),
            OFFICIAL_REGISTRY_PUBLIC_KEY
        );
        assert!(
            resolve_public_key("https://example.test/bundle.json", None)
                .unwrap_err()
                .contains("custom --remote URL requires an explicit --public-key")
        );
        assert_eq!(
            resolve_public_key("https://example.test/bundle.json", Some(" custom-key ")).unwrap(),
            "custom-key"
        );
    }

    #[test]
    fn parses_only_stable_three_component_release_tags() {
        assert_eq!(release_version("v0.1.0"), Some((0, 1, 0)));
        assert_eq!(release_version("v12.34.56"), Some((12, 34, 56)));
        assert_eq!(release_version("0.1.0"), None);
        assert_eq!(release_version("v1.2"), None);
        assert_eq!(release_version("v1.2.3-rc.1"), None);
        assert_eq!(release_version("main"), None);
    }
    fn serve_release(
        tag: &str,
        asset: &str,
        binary: &[u8],
        checksum_override: Option<&str>,
    ) -> (String, thread::JoinHandle<()>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        let checksum = checksum_override
            .map(str::to_owned)
            .unwrap_or_else(|| format!("{}  {asset}\n", encode_hex(&Sha256::digest(binary))));
        let tag = tag.to_owned();
        let asset = asset.to_owned();
        let binary = binary.to_vec();
        let handle = thread::spawn(move || {
            for _ in 0..2 {
                let (mut stream, _) = listener.accept().unwrap();
                let mut request = [0_u8; 4096];
                let count = stream.read(&mut request).unwrap();
                let text = String::from_utf8_lossy(&request[..count]);
                let path = text
                    .lines()
                    .next()
                    .and_then(|line| line.split_whitespace().nth(1))
                    .unwrap_or("");
                let body: &[u8] = if path == format!("/{tag}/SHA256SUMS") {
                    checksum.as_bytes()
                } else if path == format!("/{tag}/{asset}") {
                    &binary
                } else {
                    b"not found"
                };
                let header = format!(
                    "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                    body.len()
                );
                let _ = stream.write_all(header.as_bytes());
                let _ = stream.write_all(body);
            }
        });
        (format!("http://{address}"), handle)
    }

    #[test]
    fn downloads_and_verifies_raw_release_binary() {
        let bytes = b"verified-porto-binary";
        let (base, handle) = serve_release("v9.9.9", "porto-x86_64-unknown-linux-gnu", bytes, None);
        let fetched =
            fetch_porto_release_binary_from(&base, "v9.9.9", "x86_64-unknown-linux-gnu").unwrap();
        assert_eq!(fetched, bytes);
        handle.join().unwrap();
    }

    #[test]
    fn rejects_checksum_mismatch_and_invalid_targets() {
        let bytes = b"tampered-binary";
        let other = format!("{}  porto-x86_64-unknown-linux-gnu\n", "0".repeat(64));
        let (base, handle) = serve_release(
            "v9.9.9",
            "porto-x86_64-unknown-linux-gnu",
            bytes,
            Some(&other),
        );
        let error = fetch_porto_release_binary_from(&base, "v9.9.9", "x86_64-unknown-linux-gnu")
            .unwrap_err();
        assert!(error.contains("checksum verification failed"), "{error}");
        handle.join().unwrap();
        assert_eq!(
            release_asset_name("aarch64-unknown-linux-gnu").unwrap(),
            "porto-aarch64-unknown-linux-gnu"
        );
        assert_eq!(
            release_asset_name("x86_64-pc-windows-msvc").unwrap(),
            "porto-x86_64-pc-windows-msvc.exe"
        );
        assert_eq!(
            release_asset_name("aarch64-apple-darwin").unwrap(),
            "porto-aarch64-apple-darwin"
        );
        assert!(release_asset_name("x86_64-unknown-freebsd").is_err());
        assert_eq!(
            expected_sha256(
                "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa *porto-test\n",
                "porto-test"
            )
            .as_deref(),
            Some("aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa")
        );
    }
}
