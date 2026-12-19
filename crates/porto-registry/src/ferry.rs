//! Optional Ferry provider for Laravel Go and Laravel Rust package discovery.
//!
//! Ferry responses are untrusted third-party metadata. Requests are bounded,
//! parsed as JSON, and never install or execute anything.

use std::{cmp::Ordering, env, io::Read, time::Duration};

use serde::Deserialize;
use serde_json::Value;

const DEFAULT_FERRY_URL: &str = "https://ferrypkg.xyz";
const MAX_RESPONSE_BYTES: u64 = 512 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FerryTarget {
    Go,
    Rust,
}

impl FerryTarget {
    pub fn language(self) -> &'static str {
        match self {
            Self::Go => "go",
            Self::Rust => "rust",
        }
    }

    pub fn framework(self) -> &'static str {
        match self {
            Self::Go => "Laravel Go",
            Self::Rust => "Laravel Rust",
        }
    }
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct FerryMaintenance {
    pub status: Option<String>,
    pub label: Option<String>,
    pub last_activity_at: Option<String>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct FerryPackage {
    pub name: String,
    pub owner: String,
    pub kind: String,
    pub language: String,
    pub framework: String,
    pub module: Option<String>,
    pub description: Option<String>,
    pub install: Option<String>,
    pub ported_from: Option<String>,
    pub ports: Vec<String>,
    pub origin: Option<String>,
    pub official: bool,
    pub parity: Option<Value>,
    pub maintenance: Option<FerryMaintenance>,
    pub stars: Option<u64>,
    pub latest_version: Option<String>,
    pub released_at: Option<String>,
    pub license: Option<String>,
    pub archived: bool,
    pub repository: Option<String>,
    pub docs: Option<String>,
    pub url: Option<String>,
}

impl FerryPackage {
    pub fn display_name(&self) -> String {
        format!("{}/{}", self.owner, self.name)
    }

    pub fn package_id(&self) -> Option<&str> {
        self.module
            .as_deref()
            .filter(|value| !value.is_empty())
            .or_else(|| {
                self.install.as_deref().and_then(|install| {
                    install
                        .strip_prefix("go get ")
                        .or_else(|| install.strip_prefix("cargo add "))
                })
            })
    }

    pub fn is_official_port(&self) -> bool {
        self.official || self.origin.as_deref() == Some("official_port")
    }

    pub fn is_port(&self) -> bool {
        self.ported_from.is_some()
            || matches!(
                self.origin.as_deref(),
                Some("official_port" | "community_port")
            )
    }

    pub fn maintenance_status(&self) -> Option<&str> {
        self.maintenance
            .as_ref()
            .and_then(|maintenance| maintenance.status.as_deref())
    }

    pub fn maintenance_label(&self) -> Option<&str> {
        self.maintenance
            .as_ref()
            .and_then(|maintenance| maintenance.label.as_deref())
    }

    pub fn last_activity(&self) -> Option<&str> {
        self.maintenance
            .as_ref()
            .and_then(|maintenance| maintenance.last_activity_at.as_deref())
    }
}

#[derive(Debug, Clone, Default)]
pub struct FerryPorts {
    pub php_package: String,
    pub status: Option<String>,
    pub port_requests: u64,
    pub original_description: Option<String>,
    pub built_in: Vec<(String, String)>,
    pub instead: Vec<(String, String)>,
    pub packages: Vec<FerryPackage>,
}

#[derive(Deserialize)]
struct PackagesEnvelope {
    #[serde(default)]
    data: Vec<FerryPackage>,
}

#[derive(Deserialize)]
struct PortsEnvelope {
    data: PortsData,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct PortsData {
    php_package: String,
    original: Option<OriginalPackage>,
    go: Vec<FerryPackage>,
    rust: Vec<FerryPackage>,
    built_in: Option<Value>,
    instead: Option<Value>,
    status: Option<String>,
    port_requests: u64,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct OriginalPackage {
    description: Option<String>,
}

/// Search Ferry packages and agent skills are filtered to packages only.
pub fn search_packages(query: &str, targets: &[FerryTarget]) -> Result<Vec<FerryPackage>, String> {
    let mut packages = Vec::new();
    for target in targets {
        let path = format!(
            "/api/packages?q={}&language={}&kind=package&per_page=25&sort=stars",
            encode_component(query),
            target.language(),
        );
        let envelope: PackagesEnvelope = fetch_json(&path)?;
        for package in envelope.data {
            if package.kind.is_empty() || package.kind == "package" {
                packages.push(package);
            }
        }
    }
    deduplicate_and_rank(&mut packages);
    Ok(packages)
}

/// Look up official/community ports for a Composer package.
pub fn lookup_composer(php_package: &str, targets: &[FerryTarget]) -> Result<FerryPorts, String> {
    let path = format!("/api/ports?php_package={}", encode_component(php_package));
    let envelope: PortsEnvelope = fetch_json(&path)?;
    let data = envelope.data;
    let languages: Vec<&str> = targets.iter().map(|target| target.language()).collect();
    let mut packages = Vec::new();
    for package in data.go.into_iter().chain(data.rust) {
        if languages.is_empty() || languages.contains(&package.language.as_str()) {
            packages.push(package);
        }
    }
    deduplicate_and_rank(&mut packages);
    let mut built_in = Vec::new();
    let mut instead = Vec::new();
    collect_replacements(&data.built_in, &languages, &mut built_in);
    collect_replacements(&data.instead, &languages, &mut instead);
    Ok(FerryPorts {
        php_package: data.php_package,
        status: data.status,
        port_requests: data.port_requests,
        original_description: data.original.and_then(|original| original.description),
        built_in,
        instead,
        packages,
    })
}

fn collect_replacements(
    value: &Option<Value>,
    languages: &[&str],
    output: &mut Vec<(String, String)>,
) {
    let Some(Value::Object(map)) = value else {
        return;
    };
    for language in languages {
        let Some(entry) = map.get(*language) else {
            continue;
        };
        if entry.is_null() {
            continue;
        }
        let text = match entry {
            Value::String(text) => text.clone(),
            Value::Object(object) => object
                .get("name")
                .or_else(|| object.get("feature"))
                .and_then(Value::as_str)
                .map(str::to_owned)
                .unwrap_or_else(|| entry.to_string()),
            other => other.to_string(),
        };
        output.push(((*language).to_owned(), text));
    }
}

fn deduplicate_and_rank(packages: &mut Vec<FerryPackage>) {
    packages.sort_by(compare_packages);
    let mut seen = std::collections::BTreeSet::new();
    packages.retain(|package| {
        seen.insert((
            package.language.clone(),
            package.owner.clone(),
            package.name.clone(),
        ))
    });
}

fn compare_packages(left: &FerryPackage, right: &FerryPackage) -> Ordering {
    package_rank(left)
        .cmp(&package_rank(right))
        .then_with(|| right.stars.unwrap_or(0).cmp(&left.stars.unwrap_or(0)))
        .then_with(|| left.owner.cmp(&right.owner))
        .then_with(|| left.name.cmp(&right.name))
}

fn package_rank(package: &FerryPackage) -> (u8, u8, u8) {
    let origin = if package.is_official_port() {
        0
    } else if package.is_port() {
        1
    } else {
        2
    };
    let maintenance = match package.maintenance_status() {
        Some("active") => 0,
        Some("quiet") => 1,
        Some("stale") => 2,
        _ => 3,
    };
    let kind = if package.kind == "package" { 0 } else { 1 };
    (origin, maintenance, kind)
}

fn base_url() -> Result<String, String> {
    let raw = env::var("PORTO_FERRY_URL").unwrap_or_else(|_| DEFAULT_FERRY_URL.to_owned());
    let base = raw.trim().trim_end_matches('/').to_owned();
    if base.is_empty()
        || base.len() > 512
        || !(base.starts_with("http://") || base.starts_with("https://"))
        || base.chars().any(|character| {
            character.is_whitespace()
                || character.is_control()
                || character == '"'
                || character == '\''
        })
    {
        return Err(
            "Ferry URL must use http:// or https:// without whitespace or control characters."
                .into(),
        );
    }
    Ok(base)
}

fn fetch_json<T: for<'de> Deserialize<'de>>(path: &str) -> Result<T, String> {
    let url = format!("{}{path}", base_url()?);
    let agent = ureq::AgentBuilder::new()
        .user_agent(concat!("porto/", env!("CARGO_PKG_VERSION")))
        .timeout_connect(Duration::from_secs(5))
        .timeout_read(Duration::from_secs(15))
        .timeout_write(Duration::from_secs(15))
        .build();
    let response = agent
        .get(&url)
        .set("Accept", "application/json")
        .call()
        .map_err(|error| match error {
            ureq::Error::Status(code, _) => {
                format!("Cannot query Ferry ({url}): HTTP {code}.")
            }
            other => format!("Cannot query Ferry ({url}): {other}."),
        })?;
    let mut bytes = Vec::new();
    response
        .into_reader()
        .take(MAX_RESPONSE_BYTES + 1)
        .read_to_end(&mut bytes)
        .map_err(|error| format!("Cannot read Ferry response ({url}): {error}."))?;
    if bytes.len() as u64 > MAX_RESPONSE_BYTES {
        return Err(format!(
            "Ferry response exceeds {MAX_RESPONSE_BYTES} bytes."
        ));
    }
    serde_json::from_slice(&bytes).map_err(|error| format!("Invalid Ferry response: {error}"))
}

fn encode_component(value: &str) -> String {
    let mut output = String::new();
    for byte in value.bytes() {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.' | b'~') {
            output.push(byte as char);
        } else {
            output.push_str(&format!("%{byte:02X}"));
        }
    }
    output
}

#[cfg(test)]
mod tests {
    use super::{FerryPackage, encode_component, package_rank};

    #[test]
    fn encodes_query_components_and_ranks_official_ports_first() {
        assert_eq!(encode_component("filament/filament"), "filament%2Ffilament");
        assert_eq!(encode_component("laravel go"), "laravel%20go");
        let official: FerryPackage = serde_json::from_str(
            r#"{"name":"permission","owner":"spatie","kind":"package","language":"go","origin":"official_port","official":true,"ported_from":"spatie/laravel-permission","maintenance":{"status":"active"}}"#,
        )
        .unwrap();
        let alternative: FerryPackage = serde_json::from_str(
            r#"{"name":"asaka","owner":"qalainau","kind":"package","language":"go","origin":"new","official":false,"maintenance":{"status":"active"}}"#,
        )
        .unwrap();
        assert!(package_rank(&official) < package_rank(&alternative));
        assert!(official.is_official_port());
        assert!(!alternative.is_port());
    }
}
