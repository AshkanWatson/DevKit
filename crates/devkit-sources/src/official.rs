//! Official-provider definitions for Python, Node.js, Go, Rust, Java (Temurin),
//! Git, CMake, Ninja and fd (post-Phase-5 product work).
//!
//! Every value is copied from the provider's own HTTPS metadata (ADR 0009/0013):
//! inline checksum/size fields, publisher SHA-256 files, GitHub's authoritative
//! asset `digest`, or the host's HEAD `Content-Length`. Nothing is invented.

use devkit_core::manifest::{Architecture, ArtifactOs, InstallerKind};
use serde_json::Value;

use crate::{
    ArtifactSource, ProviderVersion, ResolveRequest, ResolvedArtifact, SourceError, SourceHttp,
    TargetPlatform, VersionSelector,
};

/// Committed official provider definition.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OfficialKind {
    Python,
    Node,
    Go,
    Rust,
    Java,
    Git,
    Cmake,
    Ninja,
    Fd,
}

fn parse_checksum_file(text: &str, filename: &str) -> Option<String> {
    for line in text.lines() {
        let mut parts = line.split_whitespace();
        if let (Some(hash), Some(name)) = (parts.next(), parts.next()) {
            if name == filename {
                return hex_digest(hash);
            }
        }
    }
    None
}

impl OfficialKind {
    pub fn for_package(package_id: &str) -> Option<Self> {
        Some(match package_id {
            "devkit.lang.python" => Self::Python,
            "devkit.runtime.nodejs" => Self::Node,
            "devkit.lang.go" => Self::Go,
            "devkit.lang.rust" => Self::Rust,
            "devkit.lang.java" => Self::Java,
            "devkit.utility.git" => Self::Git,
            "devkit.build.cmake" => Self::Cmake,
            "devkit.build.ninja" => Self::Ninja,
            "devkit.utility.fd" => Self::Fd,
            _ => return None,
        })
    }

    fn source_label(self) -> &'static str {
        match self {
            Self::Python => "python.org",
            Self::Node => "nodejs.org",
            Self::Go => "go.dev",
            Self::Rust => "static.rust-lang.org",
            Self::Java => "adoptium.net",
            Self::Git | Self::Cmake | Self::Ninja | Self::Fd => "github",
        }
    }
}

/// A provider instance for one committed package ID.
pub struct OfficialSource {
    kind: OfficialKind,
    package_id: &'static str,
}

impl OfficialSource {
    pub fn new(package_id: &'static str) -> Self {
        let kind = OfficialKind::for_package(package_id)
            .expect("OfficialSource must be built from a committed package ID");
        Self { kind, package_id }
    }
}

#[async_trait::async_trait]
impl ArtifactSource for OfficialSource {
    fn package_ids(&self) -> &[&str] {
        std::slice::from_ref(&self.package_id)
    }

    async fn resolve(
        &self,
        request: &ResolveRequest,
        http: &dyn SourceHttp,
    ) -> Result<ResolvedArtifact, SourceError> {
        let releases = fetch_releases(self.kind, http).await?;
        let index = select_release(&releases, &request.selector).ok_or_else(|| {
            match &request.selector {
                VersionSelector::Exact(version) => SourceError::VersionNotFound(version.clone()),
                _ => SourceError::ArtifactNotFound,
            }
        })?;
        let release = &releases[index];
        let asset = release
            .assets
            .iter()
            .find(|asset| {
                asset.os == request.platform.os && asset.arch == request.platform.architecture
            })
            .ok_or(SourceError::ArtifactNotFound)?;
        let size_bytes = match asset.size_bytes {
            Some(size) if size > 0 => Some(size),
            _ => http
                .head_length(&asset.url)
                .await?
                .filter(|value| *value > 0),
        };
        Ok(ResolvedArtifact {
            package_id: request.package_id.clone(),
            version: release.version.clone(),
            url: asset.url.clone(),
            sha256: Some(asset.sha256.clone()),
            size_bytes,
            installer: InstallerKind::Archive,
            executable_relative_path: asset.executable.clone(),
            archive_root: String::new(),
            source: self.kind.source_label().to_owned(),
            verification_limited: false,
        })
    }

    async fn versions(
        &self,
        _package_id: &str,
        platform: &TargetPlatform,
        http: &dyn SourceHttp,
    ) -> Result<Vec<ProviderVersion>, SourceError> {
        let releases = fetch_releases(self.kind, http).await?;
        Ok(releases
            .into_iter()
            .map(|release| ProviderVersion {
                available_on_platform: release
                    .assets
                    .iter()
                    .any(|asset| asset.os == platform.os && asset.arch == platform.architecture),
                version: release.version,
                channel: release.channel,
                release_date: release.release_date,
            })
            .collect())
    }
}

struct OfficialAsset {
    os: ArtifactOs,
    arch: Architecture,
    url: String,
    sha256: String,
    size_bytes: Option<u64>,
    executable: String,
}

struct OfficialRelease {
    version: String,
    channel: String,
    release_date: Option<String>,
    prerelease: bool,
    assets: Vec<OfficialAsset>,
}

fn select_release(releases: &[OfficialRelease], selector: &VersionSelector) -> Option<usize> {
    match selector {
        VersionSelector::Exact(version) => releases.iter().position(|release| {
            release.version == *version || release.version.trim_start_matches('v') == version
        }),
        VersionSelector::Stable => releases.iter().position(|release| !release.prerelease),
        VersionSelector::Latest => {
            if releases.is_empty() {
                None
            } else {
                Some(0)
            }
        }
        VersionSelector::Channel(channel) => releases
            .iter()
            .position(|release| release.channel == *channel),
    }
}

fn hex_digest(value: &str) -> Option<String> {
    let token = value
        .strip_prefix("sha256:")
        .unwrap_or(value)
        .split_whitespace()
        .next()?;
    if token.len() == 64 && token.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        Some(token.to_ascii_lowercase())
    } else {
        None
    }
}

fn json_array(body: &str) -> Result<Vec<Value>, SourceError> {
    serde_json::from_str(body).map_err(|error| SourceError::InvalidMetadata(error.to_string()))
}

fn platform_target(os: &str, arch: &str) -> Option<(ArtifactOs, Architecture)> {
    let os = match os {
        "windows" | "win" => ArtifactOs::Windows,
        "darwin" | "mac" | "osx" => ArtifactOs::Macos,
        "linux" => ArtifactOs::Linux,
        _ => return None,
    };
    let arch = match arch {
        "x64" | "x86_64" | "amd64" => Architecture::X64,
        "arm64" | "aarch64" => Architecture::Arm64,
        _ => return None,
    };
    Some((os, arch))
}

fn exe_for(kind: OfficialKind, platform: (ArtifactOs, Architecture), root: &str) -> String {
    let (os, _) = platform;
    let windows = os == ArtifactOs::Windows;
    let binary = match kind {
        OfficialKind::Python => return if windows { "python.exe" } else { "python" }.to_owned(),
        OfficialKind::Go => {
            return if windows {
                "go/bin/go.exe"
            } else {
                "go/bin/go"
            }
            .to_owned()
        }
        OfficialKind::Java => return if windows { "bin/java.exe" } else { "bin/java" }.to_owned(),
        OfficialKind::Git => if windows { "cmd/git.exe" } else { "bin/git" }.to_owned(),
        OfficialKind::Ninja => if windows { "ninja.exe" } else { "ninja" }.to_owned(),
        OfficialKind::Rust => return if windows { "install.bat" } else { "install.sh" }.to_owned(),
        OfficialKind::Node => {
            let bin = if root.ends_with(".zip") {
                "node.exe"
            } else {
                "bin/node"
            };
            return format!("{root}/{bin}");
        }
        OfficialKind::Cmake => {
            let name = root.trim_end_matches(".zip").trim_end_matches(".tar.gz");
            return if windows {
                format!("{name}/bin/cmake.exe")
            } else {
                format!("{name}/bin/cmake")
            };
        }
        OfficialKind::Fd => {
            let name = root.trim_end_matches(".zip").trim_end_matches(".tar.gz");
            return if windows {
                format!("{name}/fd.exe")
            } else {
                format!("{name}/fd")
            };
        }
    };
    format!("{root}/{binary}")
}

async fn fetch_releases(
    kind: OfficialKind,
    http: &dyn SourceHttp,
) -> Result<Vec<OfficialRelease>, SourceError> {
    match kind {
        OfficialKind::Go => fetch_go(http).await,
        OfficialKind::Node => fetch_node(http).await,
        OfficialKind::Python => fetch_python(http).await,
        OfficialKind::Rust => fetch_rust(http).await,
        OfficialKind::Java => fetch_java(http).await,
        OfficialKind::Git => fetch_git(http).await,
        OfficialKind::Cmake => fetch_cmake(http).await,
        OfficialKind::Ninja => fetch_ninja(http).await,
        OfficialKind::Fd => fetch_fd(http).await,
    }
}

fn make_asset(
    kind: OfficialKind,
    platform: (ArtifactOs, Architecture),
    url: String,
    sha256: String,
    size: Option<u64>,
    root: &str,
) -> OfficialAsset {
    OfficialAsset {
        os: platform.0,
        arch: platform.1,
        url,
        sha256,
        size_bytes: size,
        executable: exe_for(kind, platform, root),
    }
}

async fn fetch_go(http: &dyn SourceHttp) -> Result<Vec<OfficialRelease>, SourceError> {
    let body = http.get_text("https://go.dev/dl/?mode=json").await?;
    let releases = json_array(&body)?;
    Ok(releases
        .iter()
        .filter_map(|release| {
            let version = release.get("version")?.as_str()?.to_owned();
            let stable = release.get("stable")?.as_bool().unwrap_or(false);
            let files = release.get("files")?.as_array()?;
            let mut assets = Vec::new();
            for file in files {
                let Some(filename) = file.get("filename").and_then(Value::as_str) else {
                    continue;
                };
                let Some(platform) = platform_target(
                    file.get("os").and_then(Value::as_str).unwrap_or(""),
                    file.get("arch").and_then(Value::as_str).unwrap_or(""),
                ) else {
                    continue; // source and unrelated platforms carry no target
                };
                let Some(sha256) = file
                    .get("sha256")
                    .and_then(Value::as_str)
                    .and_then(hex_digest)
                else {
                    continue;
                };
                let size = file.get("size").and_then(Value::as_u64);
                assets.push(make_asset(
                    OfficialKind::Go,
                    platform,
                    format!("https://go.dev/dl/{filename}"),
                    sha256,
                    size,
                    filename,
                ));
            }
            if assets.is_empty() {
                return None;
            }
            Some(OfficialRelease {
                version,
                channel: if stable { "stable" } else { "beta" }.to_owned(),
                release_date: None,
                prerelease: !stable,
                assets,
            })
        })
        .collect())
}

/// nodejs.org `index.json` has no checksums: read the official
/// `SHASUMS256.txt` sidecar once per release and match filenames.
async fn fetch_node(http: &dyn SourceHttp) -> Result<Vec<OfficialRelease>, SourceError> {
    let body = http.get_text("https://nodejs.org/dist/index.json").await?;
    let releases = json_array(&body)?;
    let mut result = Vec::new();
    for release in releases {
        let Some(version) = release.get("version").and_then(Value::as_str) else {
            continue;
        };
        let files: Vec<String> = release
            .get("files")
            .and_then(Value::as_array)
            .map(|values| {
                values
                    .iter()
                    .filter_map(|value| value.as_str().map(str::to_owned))
                    .collect()
            })
            .unwrap_or_default();
        let mappings = [
            ("win-x64-zip", "windows", "x64", "win-x64.zip"),
            ("osx-x64-tar", "darwin", "x64", "darwin-x64.tar.gz"),
            ("osx-arm64-tar", "darwin", "arm64", "darwin-arm64.tar.gz"),
            ("linux-x64", "linux", "x64", "linux-x64.tar.gz"),
            ("linux-arm64", "linux", "arm64", "linux-arm64.tar.gz"),
        ];
        let wanted: Vec<_> = mappings
            .iter()
            .filter(|(key, _, _, _)| files.iter().any(|file| file == key))
            .collect();
        if wanted.is_empty() {
            continue;
        }
        let sidecar_url = format!("https://nodejs.org/dist/{version}/SHASUMS256.txt");
        let sidecar = http.get_text(&sidecar_url).await?;
        let mut digests = std::collections::HashMap::new();
        for line in sidecar.lines() {
            let mut parts = line.split_whitespace();
            if let (Some(hash), Some(name)) = (parts.next(), parts.next()) {
                if let Some(digest) = hex_digest(hash) {
                    digests.insert(name.to_owned(), digest);
                }
            }
        }
        let mut assets = Vec::new();
        for (_, os, arch, suffix) in wanted {
            let filename = format!("node-{version}-{suffix}");
            let Some(sha256) = digests.get(&filename) else {
                continue;
            };
            let Some(platform) = platform_target(os, arch) else {
                continue;
            };
            assets.push(make_asset(
                OfficialKind::Node,
                platform,
                format!("https://nodejs.org/dist/{version}/{filename}"),
                sha256.clone(),
                None,
                &filename,
            ));
        }
        let prerelease = version.contains('-');
        let lts = release.get("lts").and_then(Value::as_str).unwrap_or("");
        result.push(OfficialRelease {
            version: version.to_owned(),
            channel: if lts.is_empty() { "current" } else { "lts" }.to_owned(),
            release_date: release
                .get("date")
                .and_then(Value::as_str)
                .map(str::to_owned),
            prerelease,
            assets,
        });
    }
    Ok(result)
}

/// python.org publishes Windows installers with SHA-256 in an official JSON
/// file; macOS/Linux have no binary artifacts, so we do not invent them.
async fn fetch_python(http: &dyn SourceHttp) -> Result<Vec<OfficialRelease>, SourceError> {
    let body = http
        .get_text("https://www.python.org/api/v2/downloads/release/")
        .await?;
    let releases = json_array(&body)?;
    let mut result = Vec::new();
    for release in releases {
        // The v2 API's `version` is the major series (integer 3); the
        // human-readable `name` carries the full `Python X.Y.Z` version.
        let Some(raw) = release.get("name").and_then(Value::as_str) else {
            continue;
        };
        let version = raw.strip_prefix("Python ").unwrap_or(raw).trim().to_owned();
        if !version.starts_with("3.")
            || version.contains("a")
            || version.contains("b")
            || version.contains("rc")
        {
            continue;
        }
        if !release
            .get("is_published")
            .and_then(Value::as_bool)
            .unwrap_or(false)
        {
            continue;
        }
        let manifest_url =
            format!("https://www.python.org/ftp/python/{version}/windows-{version}.json");
        let Ok(manifest_body) = http.get_text(&manifest_url).await else {
            continue;
        };
        let Ok(manifest) = serde_json::from_str::<Value>(&manifest_body) else {
            continue;
        };
        let Some(entries) = manifest.get("versions").and_then(Value::as_array) else {
            continue;
        };
        let mut assets = Vec::new();
        for entry in entries {
            let Some(url) = entry.get("url").and_then(Value::as_str) else {
                continue;
            };
            let name = url.rsplit('/').next().unwrap_or(url);
            // Prefer the embeddable zip: a clean managed install without a
            // system-wide installer or registry side effects.
            if !name.contains("embeddable") || !name.ends_with(".zip") {
                continue;
            }
            let (os, arch) = if name.contains("amd64") {
                (ArtifactOs::Windows, Architecture::X64)
            } else if name.contains("arm64") {
                (ArtifactOs::Windows, Architecture::Arm64)
            } else {
                continue;
            };
            let Some(sha256) = entry
                .get("hash")
                .and_then(|hash| hash.get("sha256"))
                .and_then(Value::as_str)
                .and_then(hex_digest)
            else {
                continue;
            };
            assets.push(make_asset(
                OfficialKind::Python,
                (os, arch),
                url.to_owned(),
                sha256,
                None,
                name,
            ));
        }
        if assets.is_empty() {
            continue;
        }
        result.push(OfficialRelease {
            version,
            channel: "stable".to_owned(),
            release_date: release
                .get("release_date")
                .and_then(Value::as_str)
                .map(str::to_owned),
            prerelease: release
                .get("pre_release")
                .and_then(Value::as_bool)
                .unwrap_or(false),
            assets,
        });
    }
    // python.org's v2 release list is oldest-first; expose newest first.
    result.sort_by(|left, right| {
        fn parts(version: &str) -> (u64, u64, u64) {
            let mut values = version.split('.').map(|p| p.parse::<u64>().unwrap_or(0));
            (
                values.next().unwrap_or(0),
                values.next().unwrap_or(0),
                values.next().unwrap_or(0),
            )
        }
        parts(&right.version).cmp(&parts(&left.version))
    });
    Ok(result)
}

async fn fetch_rust(http: &dyn SourceHttp) -> Result<Vec<OfficialRelease>, SourceError> {
    let body = http
        .get_text("https://static.rust-lang.org/dist/channel-rust-stable.toml")
        .await?;
    let manifest: toml::Value =
        toml::from_str(&body).map_err(|error| SourceError::InvalidMetadata(error.to_string()))?;
    let rust = manifest
        .get("pkg")
        .and_then(|value| value.get("rust"))
        .ok_or_else(|| SourceError::InvalidMetadata("missing [pkg.rust]".to_owned()))?;
    let version = rust
        .get("version")
        .and_then(toml::Value::as_str)
        .and_then(|value| value.split_whitespace().next())
        .ok_or_else(|| SourceError::InvalidMetadata("missing rust version".to_owned()))?
        .to_owned();
    let triples = [
        (
            "x86_64-pc-windows-msvc",
            ArtifactOs::Windows,
            Architecture::X64,
        ),
        ("x86_64-apple-darwin", ArtifactOs::Macos, Architecture::X64),
        (
            "aarch64-apple-darwin",
            ArtifactOs::Macos,
            Architecture::Arm64,
        ),
        (
            "x86_64-unknown-linux-gnu",
            ArtifactOs::Linux,
            Architecture::X64,
        ),
        (
            "aarch64-unknown-linux-gnu",
            ArtifactOs::Linux,
            Architecture::Arm64,
        ),
    ];
    let mut assets = Vec::new();
    for (triple, os, arch) in triples {
        let Some(target) = rust.get("target").and_then(|value| value.get(triple)) else {
            continue;
        };
        let Some(url) = target.get("xz_url").and_then(toml::Value::as_str) else {
            continue;
        };
        let Some(sha256) = target
            .get("xz_hash")
            .and_then(toml::Value::as_str)
            .and_then(hex_digest)
        else {
            continue;
        };
        assets.push(make_asset(
            OfficialKind::Rust,
            (os, arch),
            url.to_owned(),
            sha256,
            None,
            url.rsplit('/').next().unwrap_or(url),
        ));
    }
    Ok(vec![OfficialRelease {
        version,
        channel: "stable".to_owned(),
        release_date: manifest
            .get("date")
            .and_then(toml::Value::as_str)
            .map(str::to_owned),
        prerelease: false,
        assets,
    }])
}

async fn fetch_java(http: &dyn SourceHttp) -> Result<Vec<OfficialRelease>, SourceError> {
    let info = http
        .get_text("https://api.adoptium.net/v3/info/available_releases")
        .await?;
    let info: Value = serde_json::from_str(&info)
        .map_err(|error| SourceError::InvalidMetadata(error.to_string()))?;
    let feature = info
        .get("most_recent_lts")
        .and_then(Value::as_i64)
        .ok_or_else(|| SourceError::InvalidMetadata("no most_recent_lts".to_owned()))?;
    let mappings = [
        ("windows", "x64", ArtifactOs::Windows, Architecture::X64),
        ("mac", "x64", ArtifactOs::Macos, Architecture::X64),
        ("mac", "aarch64", ArtifactOs::Macos, Architecture::Arm64),
        ("linux", "x64", ArtifactOs::Linux, Architecture::X64),
        ("linux", "aarch64", ArtifactOs::Linux, Architecture::Arm64),
    ];
    let mut assets = Vec::new();
    let mut version = String::new();
    let mut release_date = None;
    for (os_param, arch_param, os, arch) in mappings {
        let url = format!(
            "https://api.adoptium.net/v3/assets/latest/{feature}/hotspot?architecture={arch_param}&image_type=jdk&os={os_param}&vendor=eclipse"
        );
        let body = http.get_text(&url).await?;
        let entries = json_array(&body)?;
        let Some(entry) = entries.first() else {
            continue;
        };
        let package = entry
            .get("binary")
            .and_then(|value| value.get("package"))
            .ok_or_else(|| SourceError::InvalidMetadata("missing binary.package".to_owned()))?;
        let link = package
            .get("link")
            .and_then(Value::as_str)
            .ok_or_else(|| SourceError::InvalidMetadata("missing package link".to_owned()))?;
        let name = package
            .get("name")
            .and_then(Value::as_str)
            .unwrap_or(link.rsplit('/').next().unwrap_or(link));
        let sha256 = package
            .get("checksum")
            .and_then(Value::as_str)
            .and_then(hex_digest)
            .ok_or_else(|| SourceError::InvalidMetadata("missing official checksum".to_owned()))?;
        let size = package.get("size").and_then(Value::as_u64);
        if version.is_empty() {
            version = entry
                .get("version")
                .and_then(|value| value.get("semver"))
                .and_then(Value::as_str)
                .or_else(|| {
                    entry
                        .get("version")
                        .and_then(|value| value.get("openjdk_version"))
                        .and_then(Value::as_str)
                })
                .unwrap_or(name)
                .to_owned();
            release_date = entry
                .get("binary")
                .and_then(|value| value.get("package"))
                .and_then(|value| value.get("created_at"))
                .and_then(Value::as_str)
                .map(|value| value[..10.min(value.len())].to_owned());
        }
        assets.push(make_asset(
            OfficialKind::Java,
            (os, arch),
            link.to_owned(),
            sha256,
            size,
            name,
        ));
    }
    Ok(vec![OfficialRelease {
        version,
        channel: "lts".to_owned(),
        release_date,
        prerelease: false,
        assets,
    }])
}

struct GhAsset {
    name: String,
    size: u64,
    url: String,
    digest: Option<String>,
}

struct GhRelease {
    tag: String,
    draft: bool,
    prerelease: bool,
    published_at: String,
    assets: Vec<GhAsset>,
}

async fn fetch_github(
    owner: &str,
    repo: &str,
    http: &dyn SourceHttp,
) -> Result<Vec<GhRelease>, SourceError> {
    let url = format!("https://api.github.com/repos/{owner}/{repo}/releases");
    let body = http.get_text(&url).await?;
    let releases = json_array(&body)?;
    Ok(releases
        .iter()
        .filter_map(|release| {
            let assets = release
                .get("assets")?
                .as_array()?
                .iter()
                .filter_map(|asset| {
                    Some(GhAsset {
                        name: asset.get("name")?.as_str()?.to_owned(),
                        size: asset.get("size")?.as_u64()?,
                        url: asset.get("browser_download_url")?.as_str()?.to_owned(),
                        digest: asset
                            .get("digest")
                            .and_then(Value::as_str)
                            .and_then(hex_digest),
                    })
                })
                .collect();
            Some(GhRelease {
                tag: release.get("tag_name")?.as_str()?.to_owned(),
                draft: release.get("draft")?.as_bool().unwrap_or(false),
                prerelease: release.get("prerelease")?.as_bool().unwrap_or(false),
                published_at: release
                    .get("published_at")
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .to_owned(),
                assets,
            })
        })
        .collect())
}

fn matches_asset(
    kind: OfficialKind,
    name: &str,
    version: &str,
) -> Option<(ArtifactOs, Architecture)> {
    match kind {
        OfficialKind::Git => {
            if name.starts_with("MinGit-") && name.contains("-64-bit.zip") {
                Some((ArtifactOs::Windows, Architecture::X64))
            } else if name.starts_with("MinGit-") && name.contains("-arm64.zip") {
                Some((ArtifactOs::Windows, Architecture::Arm64))
            } else {
                None
            }
        }
        OfficialKind::Cmake => {
            if name.ends_with("-windows-x86_64.zip") {
                Some((ArtifactOs::Windows, Architecture::X64))
            } else if name.ends_with("-macos-universal.tar.gz") {
                Some((ArtifactOs::Macos, Architecture::X64))
            } else if name.ends_with("-linux-x86_64.tar.gz") {
                Some((ArtifactOs::Linux, Architecture::X64))
            } else if name.ends_with("-linux-aarch64.tar.gz") {
                Some((ArtifactOs::Linux, Architecture::Arm64))
            } else {
                None
            }
        }
        OfficialKind::Ninja => match name {
            "ninja-win.zip" => Some((ArtifactOs::Windows, Architecture::X64)),
            "ninja-mac.zip" => Some((ArtifactOs::Macos, Architecture::X64)),
            "ninja-linux.zip" => Some((ArtifactOs::Linux, Architecture::X64)),
            "ninja-linux-aarch64.zip" => Some((ArtifactOs::Linux, Architecture::Arm64)),
            _ => None,
        },
        OfficialKind::Fd => {
            let prefix = format!("fd-v{version}-");
            if !name.starts_with(&prefix) {
                return None;
            }
            if name.ends_with("x86_64-pc-windows-msvc.zip") {
                Some((ArtifactOs::Windows, Architecture::X64))
            } else if name.ends_with("x86_64-apple-darwin.tar.gz") {
                Some((ArtifactOs::Macos, Architecture::X64))
            } else if name.ends_with("aarch64-apple-darwin.tar.gz") {
                Some((ArtifactOs::Macos, Architecture::Arm64))
            } else if name.ends_with("x86_64-unknown-linux-gnu.tar.gz") {
                Some((ArtifactOs::Linux, Architecture::X64))
            } else if name.ends_with("aarch64-unknown-linux-gnu.tar.gz") {
                Some((ArtifactOs::Linux, Architecture::Arm64))
            } else {
                None
            }
        }
        _ => None,
    }
}

async fn fetch_github_provider(
    kind: OfficialKind,
    owner: &str,
    repo: &str,
    http: &dyn SourceHttp,
) -> Result<Vec<OfficialRelease>, SourceError> {
    let releases = fetch_github(owner, repo, http).await?;
    let mut result = Vec::new();
    for release in releases {
        if release.draft {
            continue;
        }
        let version = if kind == OfficialKind::Git {
            // Git for Windows tags v<version>.windows.<n>; the asset names
            // carry the clean <version> we render in the UI.
            release
                .assets
                .iter()
                .find(|asset| asset.name.starts_with("MinGit-"))
                .and_then(|asset| asset.name.strip_prefix("MinGit-"))
                .and_then(|name| {
                    name.split_once("-64-bit")
                        .or_else(|| name.split_once("-arm64"))
                })
                .map(|(version, _)| version.to_owned())
                .unwrap_or_else(|| release.tag.trim_start_matches('v').to_owned())
        } else {
            release.tag.trim_start_matches('v').to_owned()
        };
        let sidecar = if kind == OfficialKind::Cmake {
            let url = format!(
                "https://github.com/{owner}/{repo}/releases/download/{}/cmake-{}-SHA-256.txt",
                release.tag, version
            );
            http.get_text(&url).await.ok()
        } else {
            None
        };
        let mut assets = Vec::new();
        for asset in &release.assets {
            let Some(platform) = matches_asset(kind, &asset.name, &version) else {
                continue;
            };
            let sha256 = if let Some(text) = &sidecar {
                parse_checksum_file(text, &asset.name)
            } else {
                asset.digest.clone()
            };
            let Some(sha256) = sha256 else {
                continue; // no trusted checksum -> never invent one
            };
            assets.push(make_asset(
                kind,
                platform,
                asset.url.clone(),
                sha256,
                Some(asset.size),
                &asset.name,
            ));
        }
        if assets.is_empty() {
            continue;
        }
        let channel = if release.prerelease { "beta" } else { "stable" };
        result.push(OfficialRelease {
            version,
            channel: channel.to_owned(),
            release_date: Some(
                release.published_at[..10.min(release.published_at.len())].to_owned(),
            ),
            prerelease: release.prerelease,
            assets,
        });
    }
    Ok(result)
}

async fn fetch_git(http: &dyn SourceHttp) -> Result<Vec<OfficialRelease>, SourceError> {
    fetch_github_provider(OfficialKind::Git, "git-for-windows", "git", http).await
}

async fn fetch_cmake(http: &dyn SourceHttp) -> Result<Vec<OfficialRelease>, SourceError> {
    fetch_github_provider(OfficialKind::Cmake, "Kitware", "CMake", http).await
}

async fn fetch_ninja(http: &dyn SourceHttp) -> Result<Vec<OfficialRelease>, SourceError> {
    fetch_github_provider(OfficialKind::Ninja, "ninja-build", "ninja", http).await
}

async fn fetch_fd(http: &dyn SourceHttp) -> Result<Vec<OfficialRelease>, SourceError> {
    fetch_github_provider(OfficialKind::Fd, "sharkdp", "fd", http).await
}
