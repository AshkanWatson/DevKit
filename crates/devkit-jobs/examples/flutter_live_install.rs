//! Maintainer-only LIVE Flutter verification (P5-09 follow-up): resolves the
//! stable SDK through the official provider, then runs the real pipeline —
//! HTTPS download, official SHA-256, extraction, receipt, validation — and
//! uninstalls it from a temp managed root.
//!
//! NOT a test: tests never touch real vendor hosts (testing-strategy.md).
//!
//! ```text
//! cargo run -p devkit-jobs --example flutter_live_install
//! ```
//!
//! Expect a multi-gigabyte download. Nothing outside a temp directory is
//! touched and no downloaded binary is executed.

use std::path::PathBuf;

use devkit_core::manifest::{
    Architecture, Artifact, ArtifactOs, Category, Channel, PackageManifest, PackageVersion,
    VersionPolicyName, SUPPORTED_SCHEMA_VERSION,
};
use devkit_download::ReqwestDownloadHttp;
use devkit_install::{ArchiveLimits, ProcessExeRunner};
use devkit_jobs::pipeline::{InstallSource, RealInstallConfig, StageFailure};
use devkit_jobs::{current_platform, JobManager, RunOutcome};
use devkit_registry::package_cache::PackageCache;
use devkit_registry::{Database, InstalledRepo};
use devkit_sources::flutter::FlutterSource;
use devkit_sources::{
    ArtifactSource, ReqwestSourceHttp, ResolveRequest, TargetPlatform, VersionSelector,
};
use tempfile::TempDir;

const PACKAGE_ID: &str = "devkit.framework.flutter";

struct ResolvedSource {
    artifact: Artifact,
}

impl InstallSource for ResolvedSource {
    fn resolve(&self, _package_id: &str, _version: &str) -> Result<Artifact, StageFailure> {
        Ok(self.artifact.clone())
    }
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()?;
    let platform = current_platform();
    let target = TargetPlatform::from_platform(platform);
    println!("resolving official Flutter stable for {platform:?}");
    let resolved = runtime.block_on(async {
        FlutterSource
            .resolve(
                &ResolveRequest {
                    package_id: PACKAGE_ID.to_owned(),
                    selector: VersionSelector::Stable,
                    platform: target,
                },
                &ReqwestSourceHttp::new(),
            )
            .await
    })?;
    let version = resolved.version.clone();
    let checksum = resolved
        .sha256
        .clone()
        .ok_or("provider published no official checksum")?;
    let size = resolved
        .size_bytes
        .ok_or("official host published no Content-Length")?;
    println!(
        "resolved {version}: {} ({size} bytes) sha256={checksum}",
        resolved.url
    );

    let artifact = Artifact {
        os: match target.os {
            ArtifactOs::Windows => ArtifactOs::Windows,
            ArtifactOs::Macos => ArtifactOs::Macos,
            ArtifactOs::Linux => ArtifactOs::Linux,
        },
        architecture: match target.architecture {
            Architecture::X64 => Architecture::X64,
            Architecture::Arm64 => Architecture::Arm64,
        },
        installer: resolved.installer,
        url: resolved.url,
        sha256: checksum,
        size_bytes: size,
        signature_url: None,
        publisher_identity: String::new(),
        archive_root: resolved.archive_root,
        executable_relative_path: resolved.executable_relative_path,
    };

    let db_dir = TempDir::new()?;
    let managed_root = TempDir::new()?;
    let db_path = db_dir.path().join("state").join("devkit.sqlite");
    let db = Database::open(&db_path)?;
    PackageCache::new(db.connection()).upsert(&PackageManifest {
        schema_version: SUPPORTED_SCHEMA_VERSION,
        id: PACKAGE_ID.to_owned(),
        name: "Flutter".to_owned(),
        description: "Official Flutter SDK".to_owned(),
        publisher: "Google".to_owned(),
        homepage: "https://flutter.dev/".to_owned(),
        category: Category::Framework,
        supported_platforms: vec![platform],
        default_version_policy: VersionPolicyName::Stable,
        versions: vec![PackageVersion {
            version: version.clone(),
            channel: Channel::Stable,
            release_date: None,
            release_notes_url: None,
            dependencies: Vec::new(),
            artifacts: vec![artifact.clone()],
        }],
        license_expression: "BSD-3-Clause".to_owned(),
        maintainer: "devkit-maintainers".to_owned(),
        updated_at: "2026-11-28T00:00:00Z".to_owned(),
    })?;

    let manager = JobManager::open_with(&db_path, Some(managed_root.path()))?;
    let job_id = manager.enqueue_real_install(
        RealInstallConfig {
            managed_root: managed_root.path().to_path_buf(),
            transport: ReqwestDownloadHttp::new()?,
            source: ResolvedSource { artifact },
            pause: Default::default(),
            // ADR 0014: official SDKs need more than the 2 GiB default.
            limits: ArchiveLimits {
                max_total_uncompressed: 12 * 1024 * 1024 * 1024,
                max_file_count: 100_000,
                max_compression_ratio: 2000,
            },
            vendor_runner: Box::new(ProcessExeRunner),
            validation_hook: None,
        },
        PACKAGE_ID,
        &version,
    )?;
    println!("job {job_id}: downloading the real Flutter SDK…");
    let outcome = manager.wait(&job_id)?;
    println!("final outcome: {:?}", outcome);
    if outcome != RunOutcome::Completed {
        let events = devkit_jobs::JobStore::new(db.connection()).events_since(&job_id, 0)?;
        for event in events {
            println!("  {} {} {}", event.seq, event.stage, event.message);
        }
        return Err("real Flutter install did not complete".into());
    }

    let record = InstalledRepo::new(db.connection())
        .get(PACKAGE_ID, &version)?
        .ok_or("no installed record")?;
    let receipt: devkit_jobs::InstallReceipt = serde_json::from_str(&record.receipt_json)?;
    println!(
        "receipt: {} files, entry = {}",
        receipt.files.len(),
        PathBuf::from(&receipt.install_path)
            .join(receipt.executable_relative_path.unwrap_or_default())
            .display()
    );
    println!("OK: real Flutter SDK installed and validated (temp managed root)");
    Ok(())
}
