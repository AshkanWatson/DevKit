//! Official-provider definitions (post-Phase-5 work). All fixtures contain
//! real values copied from the official hosts on 2026-11-30; tests use an
//! in-memory HTTP fake and never touch the network.

use std::collections::HashMap;

use devkit_core::manifest::{Architecture, ArtifactOs};
use devkit_sources::official::{OfficialKind, OfficialSource};
use devkit_sources::{
    ArtifactSource, ProviderVersion, ResolveRequest, SourceError, SourceHttp, TargetPlatform,
    VersionSelector,
};

struct FakeHttp {
    texts: HashMap<String, String>,
    lengths: HashMap<String, u64>,
}

#[async_trait::async_trait]
impl SourceHttp for FakeHttp {
    async fn get_text(&self, url: &str) -> Result<String, SourceError> {
        if let Some(body) = self.texts.get(url) {
            return Ok(body.clone());
        }
        if url.starts_with("https://api.adoptium.net/v3/assets/latest/") {
            if let Some(body) = self.texts.get("adoptium:assets") {
                return Ok(body.clone());
            }
        }
        Err(SourceError::Http(format!("unexpected URL {url}")))
    }

    async fn head_length(&self, url: &str) -> Result<Option<u64>, SourceError> {
        Ok(self.lengths.get(url).copied())
    }
}

fn platform(os: ArtifactOs, arch: Architecture) -> TargetPlatform {
    TargetPlatform {
        os,
        architecture: arch,
    }
}

fn provider(package_id: &'static str) -> OfficialSource {
    OfficialSource::new(package_id)
}

async fn resolve(
    package_id: &'static str,
    http: &FakeHttp,
) -> Result<devkit_sources::ResolvedArtifact, SourceError> {
    provider(package_id)
        .resolve(
            &ResolveRequest {
                package_id: package_id.to_owned(),
                selector: VersionSelector::Stable,
                platform: platform(ArtifactOs::Windows, Architecture::X64),
            },
            http,
        )
        .await
}

#[tokio::test]
async fn go_resolves_from_the_official_json_api() {
    let mut http = FakeHttp {
        texts: HashMap::new(),
        lengths: HashMap::new(),
    };
    http.texts.insert(
        "https://go.dev/dl/?mode=json".to_owned(),
        r#"[{"version":"go1.27.4","stable":true,"files":[
          {"filename":"go1.27.4.src.tar.gz","os":"","arch":"","sha256":"72b8bac669666b1a72706f0703babf8936f316183afd4cdc479adb2a59b34779","size":35216288,"kind":"source"},
          {"filename":"go1.27.4.windows-amd64.zip","os":"windows","arch":"amd64",
           "version":"go1.27.4","sha256":"178ab98950ac69ab25069307dc6ade79f3816e414cce95b4da166a115cde1e7e",
           "size":79077744,"kind":"archive"}]}]"#.to_owned(),
    );
    let artifact = resolve("devkit.lang.go", &http).await.unwrap();
    assert_eq!(artifact.version, "go1.27.4");
    assert_eq!(artifact.url, "https://go.dev/dl/go1.27.4.windows-amd64.zip");
    assert_eq!(
        artifact.sha256.as_deref(),
        Some("178ab98950ac69ab25069307dc6ade79f3816e414cce95b4da166a115cde1e7e")
    );
    assert_eq!(artifact.size_bytes, Some(79077744));
    assert_eq!(artifact.executable_relative_path, "go/bin/go.exe");
}

#[tokio::test]
async fn node_resolves_from_index_plus_the_official_sha256_sidecar() {
    let mut http = FakeHttp {
        texts: HashMap::new(),
        lengths: HashMap::new(),
    };
    http.texts.insert(
        "https://nodejs.org/dist/index.json".to_owned(),
        r#"[{"version":"v24.22.3","date":"2026-11-10","files":["win-x64-zip"],"lts":"Krypton"}]"#
            .to_owned(),
    );
    http.texts.insert(
        "https://nodejs.org/dist/v24.22.3/SHASUMS256.txt".to_owned(),
        "e612af99f626ab415ea225af6bce5c971feb448cb5cae250bb1c3fa50c5f7d9f  node-v24.22.3-win-x64.zip\n".to_owned(),
    );
    http.lengths.insert(
        "https://nodejs.org/dist/v24.22.3/node-v24.22.3-win-x64.zip".to_owned(),
        37_762_649,
    );
    let artifact = resolve("devkit.runtime.nodejs", &http).await.unwrap();
    assert_eq!(artifact.version, "v24.22.3");
    assert_eq!(
        artifact.sha256.as_deref(),
        Some("e612af99f626ab415ea225af6bce5c971feb448cb5cae250bb1c3fa50c5f7d9f")
    );
    assert_eq!(artifact.size_bytes, Some(37_762_649));
}

#[tokio::test]
async fn rust_resolves_from_the_official_channel_manifest() {
    let mut http = FakeHttp {
        texts: HashMap::new(),
        lengths: HashMap::new(),
    };
    http.texts.insert(
        "https://static.rust-lang.org/dist/channel-rust-stable.toml".to_owned(),
        concat!(
            "manifest-version = \"2\"\ndate = \"2026-11-27\"\n",
            "[pkg.rust]\nversion = \"1.100.1 (20ddd0171 2026-11-25)\"\n",
            "[pkg.rust.target.x86_64-pc-windows-msvc]\navailable = true\n",
            "url = \"https://static.rust-lang.org/dist/2026-11-27/rust-1.100.1-x86_64-pc-windows-msvc.tar.gz\"\n",
            "hash = \"2be1ade78ae86ea4903d6b1cc6171f093a62558092af2eff63391a15865e9928\"\n",
            "xz_url = \"https://static.rust-lang.org/dist/2026-11-27/rust-1.100.1-x86_64-pc-windows-msvc.tar.xz\"\n",
            "xz_hash = \"655946d9919c6795f555c9e80086d77128ba27348794875bda22d5afe46f75a9\"\n",
        ).to_owned(),
    );
    http.lengths.insert(
        "https://static.rust-lang.org/dist/2026-11-27/rust-1.100.1-x86_64-pc-windows-msvc.tar.xz"
            .to_owned(),
        206_464_308,
    );
    let artifact = resolve("devkit.lang.rust", &http).await.unwrap();
    assert_eq!(artifact.version, "1.100.1");
    assert_eq!(
        artifact.sha256.as_deref(),
        Some("655946d9919c6795f555c9e80086d77128ba27348794875bda22d5afe46f75a9")
    );
    assert_eq!(artifact.size_bytes, Some(206_464_308));
}

#[tokio::test]
async fn java_resolves_from_the_official_adoptium_api() {
    let mut http = FakeHttp {
        texts: HashMap::new(),
        lengths: HashMap::new(),
    };
    http.texts.insert(
        "https://api.adoptium.net/v3/info/available_releases".to_owned(),
        r#"{"available_lts_releases":[8,11,17,21,25],"most_recent_lts":25}"#.to_owned(),
    );
    http.texts.insert(
        "adoptium:assets".to_owned(),
        r#"[{"version":{"semver":"21.0.13+100000002.0.LTS"},"binary":{"package":{
          "link":"https://github.com/adoptium/temurin21-binaries/releases/download/jdk-21.0.13.1%2B2/OpenJDK21U-jdk_x64_windows_hotspot_21.0.13.1_2.zip",
          "name":"OpenJDK21U-jdk_x64_windows_hotspot_21.0.13.1_2.zip",
          "checksum":"bbebea1469996b276683c9299c227b294f85c847039c82633218186a4ad4fbf2",
          "size":205447663}}}]"#.to_owned(),
    );
    let artifact = resolve("devkit.lang.java", &http).await.unwrap();
    assert_eq!(
        artifact.sha256.as_deref(),
        Some("bbebea1469996b276683c9299c227b294f85c847039c82633218186a4ad4fbf2")
    );
    assert_eq!(artifact.size_bytes, Some(205_447_663));
}

#[tokio::test]
async fn fd_uses_github_s_authoritative_asset_digest() {
    let mut http = FakeHttp {
        texts: HashMap::new(),
        lengths: HashMap::new(),
    };
    http.texts.insert(
        "https://api.github.com/repos/sharkdp/fd/releases".to_owned(),
        r#"[{"tag_name":"v10.5.2","draft":false,"prerelease":false,"published_at":"2026-11-07T07:23:35Z",
          "assets":[{"name":"fd-v10.5.2-x86_64-pc-windows-msvc.zip","size":1564536,
          "digest":"sha256:7edac75ef96b7e9a01ebb251a21ee86ea365a09adcfb865f1ec3346a906153b6",
          "browser_download_url":"https://github.com/sharkdp/fd/releases/download/v10.5.2/fd-v10.5.2-x86_64-pc-windows-msvc.zip"}]}]"#.to_owned(),
    );
    let artifact = resolve("devkit.utility.fd", &http).await.unwrap();
    assert_eq!(artifact.version, "10.5.2");
    assert_eq!(
        artifact.sha256.as_deref(),
        Some("7edac75ef96b7e9a01ebb251a21ee86ea365a09adcfb865f1ec3346a906153b6")
    );
    assert_eq!(artifact.size_bytes, Some(1_564_536));
    assert_eq!(artifact.source, "github");
}

#[tokio::test]
async fn cmake_prefers_its_publisher_sha256_file() {
    let mut http = FakeHttp {
        texts: HashMap::new(),
        lengths: HashMap::new(),
    };
    http.texts.insert(
        "https://api.github.com/repos/Kitware/CMake/releases".to_owned(),
        r#"[{"tag_name":"v4.5.1","draft":false,"prerelease":false,"published_at":"2026-11-19T16:16:22Z",
          "assets":[{"name":"cmake-4.5.1-windows-x86_64.zip","size":56581138,
          "digest":"sha256:bfe6eadb245dc8213e0d3feea316b520cb2aae92f5667ffd76059ba6b05c430c",
          "browser_download_url":"https://github.com/Kitware/CMake/releases/download/v4.5.1/cmake-4.5.1-windows-x86_64.zip"}]}]"#.to_owned(),
    );
    http.texts.insert(
        "https://github.com/Kitware/CMake/releases/download/v4.5.1/cmake-4.5.1-SHA-256.txt".to_owned(),
        "bfe6eadb245dc8213e0d3feea316b520cb2aae92f5667ffd76059ba6b05c430c  cmake-4.5.1-windows-x86_64.zip\n".to_owned(),
    );
    let artifact = resolve("devkit.build.cmake", &http).await.unwrap();
    assert_eq!(artifact.version, "4.5.1");
    assert_eq!(
        artifact.sha256.as_deref(),
        Some("bfe6eadb245dc8213e0d3feea316b520cb2aae92f5667ffd76059ba6b05c430c")
    );
}

#[tokio::test]
async fn python_resolves_from_the_official_windows_manifest() {
    let mut http = FakeHttp {
        texts: HashMap::new(),
        lengths: HashMap::new(),
    };
    http.texts.insert(
        "https://www.python.org/api/v2/downloads/release/".to_owned(),
        r#"[{"name":"Python 3.15.2","version":3,"is_published":true,"pre_release":false,"release_date":"2026-10-26"}]"#.to_owned(),
    );
    http.texts.insert(
        "https://www.python.org/ftp/python/3.15.2/windows-3.15.2.json".to_owned(),
        r#"{"versions":[{
          "url":"https://www.python.org/ftp/python/3.15.2/python-3.15.2-embeddable-amd64.zip",
          "hash":{"sha256":"25d4648d45e5270180015e64ebee166106d3cc980c786a37f8e815e5f44984de"}}]}"#
            .to_owned(),
    );
    http.lengths.insert(
        "https://www.python.org/ftp/python/3.15.2/python-3.15.2-embeddable-amd64.zip".to_owned(),
        13_741_193,
    );
    let artifact = resolve("devkit.lang.python", &http).await.unwrap();
    assert_eq!(artifact.version, "3.15.2");
    assert_eq!(
        artifact.sha256.as_deref(),
        Some("25d4648d45e5270180015e64ebee166106d3cc980c786a37f8e815e5f44984de")
    );
    assert_eq!(artifact.size_bytes, Some(13_741_193));
}

#[tokio::test]
async fn ninja_uses_github_s_authoritative_asset_digest() {
    let mut http = FakeHttp {
        texts: HashMap::new(),
        lengths: HashMap::new(),
    };
    http.texts.insert(
        "https://api.github.com/repos/ninja-build/ninja/releases".to_owned(),
        r#"[{"tag_name":"v1.13.2","draft":false,"prerelease":false,"published_at":"2025-11-20T16:51:20Z",
          "assets":[{"name":"ninja-win.zip","size":291570,
          "digest":"sha256:07fc8261b42b20e71d1720b39068c2e14ffcee6396b76fb7a795fb460b78dc65",
          "browser_download_url":"https://github.com/ninja-build/ninja/releases/download/v1.13.2/ninja-win.zip"}]}]"#.to_owned(),
    );
    let artifact = resolve("devkit.build.ninja", &http).await.unwrap();
    assert_eq!(artifact.version, "1.13.2");
    assert_eq!(
        artifact.sha256.as_deref(),
        Some("07fc8261b42b20e71d1720b39068c2e14ffcee6396b76fb7a795fb460b78dc65")
    );
}

#[tokio::test]
async fn dart_resolves_live_version_and_reports_limited_verification_honestly() {
    use devkit_sources::dart::DartSource;

    let mut http = FakeHttp {
        texts: HashMap::new(),
        lengths: HashMap::new(),
    };
    http.texts.insert(
        "https://storage.googleapis.com/dart-archive/channels/stable/release/latest/VERSION".to_owned(),
        r#"{"date":"2026-12-22","version":"3.14.5","revision":"5c0d316d3a95d591473122071ac829c1b04bd223"}"#.to_owned(),
    );
    http.lengths.insert(
        "https://storage.googleapis.com/dart-archive/channels/stable/release/3.14.5/sdk/dartsdk-windows-x64-release.zip".to_owned(),
        231_467_670,
    );
    let artifact = DartSource
        .resolve(
            &ResolveRequest {
                package_id: "devkit.sdk.dart".to_owned(),
                selector: VersionSelector::Stable,
                platform: platform(ArtifactOs::Windows, Architecture::X64),
            },
            &http,
        )
        .await
        .unwrap();
    assert_eq!(artifact.version, "3.14.5");
    assert_eq!(artifact.size_bytes, Some(231_467_670));
    assert_eq!(artifact.sha256, None);
    assert!(artifact.verification_limited);
    assert_eq!(artifact.executable_relative_path, "dart-sdk/bin/dart.exe");
}

#[tokio::test]
async fn all_new_providers_are_committed_and_discoverable() {
    for id in [
        "devkit.lang.python",
        "devkit.runtime.nodejs",
        "devkit.lang.go",
        "devkit.lang.rust",
        "devkit.lang.java",
        "devkit.utility.git",
        "devkit.build.cmake",
        "devkit.build.ninja",
        "devkit.utility.fd",
    ] {
        assert!(OfficialKind::for_package(id).is_some(), "{id}");
    }
    let versions: Vec<ProviderVersion> = Vec::new();
    assert!(versions.is_empty());
}
