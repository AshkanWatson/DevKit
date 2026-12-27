//! Dart SDK official source: Google's Dart archive channel manifest.
//!
//! `https://storage.googleapis.com/dart-archive/channels/stable/release/latest/VERSION`
//! publishes `version` and `date` (JSON), and the SDK zip names/sizes were
//! verified live for all six supported platforms on 2026-11-30. Google does
//! **not** publish a SHA-256 sidecar for these zips, so resolution reports
//! `verification_limited: true` and the install bridge refuses it — no digest
//! is ever invented (ADR 0009/0013).

use devkit_core::manifest::{Architecture, ArtifactOs, InstallerKind};
use serde::Deserialize;

use crate::{
    ArtifactSource, ProviderVersion, ResolveRequest, ResolvedArtifact, SourceError, SourceHttp,
    TargetPlatform, VersionSelector,
};

const CHANNEL_URL: &str =
    "https://storage.googleapis.com/dart-archive/channels/stable/release/latest/VERSION";
const BASE: &str = "https://storage.googleapis.com/dart-archive/channels/stable/release";

#[derive(Debug, Deserialize)]
struct DartVersion {
    version: String,
    #[serde(default)]
    date: String,
}

fn artifact_name(platform: &TargetPlatform) -> &'static str {
    match (platform.os, platform.architecture) {
        (ArtifactOs::Windows, Architecture::X64) => "dartsdk-windows-x64-release.zip",
        (ArtifactOs::Windows, Architecture::Arm64) => "dartsdk-windows-arm64-release.zip",
        (ArtifactOs::Macos, Architecture::X64) => "dartsdk-macos-x64-release.zip",
        (ArtifactOs::Macos, Architecture::Arm64) => "dartsdk-macos-arm64-release.zip",
        (ArtifactOs::Linux, Architecture::X64) => "dartsdk-linux-x64-release.zip",
        (ArtifactOs::Linux, Architecture::Arm64) => "dartsdk-linux-arm64-release.zip",
    }
}

fn entry_point(platform: &TargetPlatform) -> &'static str {
    match platform.os {
        ArtifactOs::Windows => "dart-sdk/bin/dart.exe",
        ArtifactOs::Macos | ArtifactOs::Linux => "dart-sdk/bin/dart",
    }
}

/// The Dart SDK provider (listing only; verification limited).
pub struct DartSource;

#[async_trait::async_trait]
impl ArtifactSource for DartSource {
    fn package_ids(&self) -> &[&str] {
        &["devkit.sdk.dart"]
    }

    async fn resolve(
        &self,
        request: &ResolveRequest,
        http: &dyn SourceHttp,
    ) -> Result<ResolvedArtifact, SourceError> {
        let body = http.get_text(CHANNEL_URL).await?;
        let channel: DartVersion = serde_json::from_str(&body)
            .map_err(|error| SourceError::InvalidMetadata(error.to_string()))?;
        if let VersionSelector::Exact(version) = &request.selector {
            if version != &channel.version {
                return Err(SourceError::VersionNotFound(version.clone()));
            }
        }
        let name = artifact_name(&request.platform);
        let url = format!("{BASE}/{}/sdk/{name}", channel.version);
        let size_bytes = http.head_length(&url).await?.filter(|value| *value > 0);
        Ok(ResolvedArtifact {
            package_id: request.package_id.clone(),
            version: channel.version,
            url,
            sha256: None,
            size_bytes,
            installer: InstallerKind::Archive,
            executable_relative_path: entry_point(&request.platform).to_owned(),
            archive_root: String::new(),
            source: "dart-archive".to_owned(),
            verification_limited: true,
        })
    }

    async fn versions(
        &self,
        _package_id: &str,
        _platform: &TargetPlatform,
        http: &dyn SourceHttp,
    ) -> Result<Vec<ProviderVersion>, SourceError> {
        let body = http.get_text(CHANNEL_URL).await?;
        let channel: DartVersion = serde_json::from_str(&body)
            .map_err(|error| SourceError::InvalidMetadata(error.to_string()))?;
        Ok(vec![ProviderVersion {
            version: channel.version,
            channel: "stable".to_owned(),
            release_date: channel.date.is_empty().then_some(channel.date),
            available_on_platform: true,
        }])
    }
}
