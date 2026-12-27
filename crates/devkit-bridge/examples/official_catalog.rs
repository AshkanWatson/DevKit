//! Maintainer-only live check of the official-provider catalog
//! (`devkit_bridge::api::sources::list_official_catalog`). Not a test:
//! tests never touch real hosts (testing-strategy.md).

fn main() -> Result<(), Box<dyn std::error::Error>> {
    if std::env::var("DEVKIT_DIAG").is_ok() {
        let rt = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()?;
        let http = devkit_sources::ReqwestSourceHttp::new();
        let platform =
            devkit_sources::TargetPlatform::from_platform(devkit_jobs::current_platform());
        for id in ["devkit.lang.go", "devkit.lang.python"] {
            let source = devkit_sources::official::OfficialSource::new(id);
            let r = rt.block_on(devkit_sources::ArtifactSource::versions(
                &source, id, &platform, &http,
            ));
            println!("{id}: {:?}", r.map(|v| v.len()).map_err(|e| e.to_string()));
        }
    }
    let items = devkit_bridge::api::sources::list_official_catalog()?;
    println!("official catalog: {} packages", items.len());
    for item in items {
        println!(
            "  {:28} {:20} available={} limited={} {}",
            item.id,
            item.version.as_deref().unwrap_or("(metadata unavailable)"),
            item.available_on_platform,
            item.verification_limited,
            item.metadata_error.as_deref().unwrap_or("")
        );
    }
    Ok(())
}
