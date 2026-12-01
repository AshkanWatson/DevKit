# ADR 0009: Provider-based artifact source registry

- **Status:** Accepted for Phase 5
- **Date:** 2026-11-28
- **Resolves:** user specification 2026-11-27 (official artifact sources / dynamic
  resolution); P5-09 in `docs/phases/PHASE_5.md`; BACKLOG "CDN-redirect artifact
  sources" (redirect half in ADR 0008).

## Context

Today artifacts are declared as fully-resolved rows in the catalog cache
(`Artifact { url, sha256, size_bytes }`, populated by the Django client). This
works for python.org (direct, stable URLs) but fails for GitHub-hosted releases:
the `github.com/.../releases/download/...` URL 302s to GitHub's asset-delivery
CDN, which the old same-host redirect policy rejected (fixed narrowly in ADR
0008). More importantly, a catalog row is a **snapshot**: it cannot answer
"latest stable Flutter", and it cannot discover per-platform assets from an
official metadata source without a fresh snapshot.

The user requirement is explicit: download directly from official providers,
no DevKit CDN/proxy/mirror; dynamic resolution (package -> version policy -> OS ->
arch -> official metadata -> artifact URL + checksum); provider-specific redirect
allowlists; never invent URLs, versions, or checksums; keep it extensible for
Flutter, Python, Node.js, Rust, Go, Java, Git, ripgrep, fd, CMake, Ninja and
future tools; preserve the existing download/install engine.

## Decision

1. **New crate `devkit-sources`** (HANDOFF.md §7 independent boundary; avoids
   bloating `devkit-core`, which stays free of network/filesystem). It exposes:
   - `ArtifactSource` — the provider interface: given a `ResolveRequest`
     (package id, `VersionSelector`, platform) return `ResolvedArtifact`
     (official URL, optional sha256, optional size, installer kind, entry point,
     provenance). Async, injectable HTTP, no global state.
   - `SourceResolver` — registry of `ArtifactSource` implementations by package
     id; dispatch only to a provider declared for that package. Duplicate
     registrations are rejected at construction.
   - Version selection is a pure function of normalized metadata and the
     `VersionSelector` (exact / stable / latest / channel); no provider logic.
   - `FlutterSource` — **the first fully verified official definition**, using
     the real
     `https://storage.googleapis.com/flutter_infra_release/releases/releases_<os>.json`
     manifest (`base_url` + `archive`, `sha256`, `channel`, `version`,
     `dart_sdk_arch`). Verified for windows-x64, macos-x64, macos-arm64 and
     linux-x64.
   - `GithubSource` — GitHub Releases API (`api.github.com/repos/.../releases`),
     asset-name matching per platform, sha256 from the published `.sha256`
     sidecar when present. Real ripgrep sidecars contain a `CertUtil`
     header/footer, so the parser scans for the 64-hex token instead of taking
     the first word. Validated with ripgrep and fd against real assets; fd
     publishes **no** checksum sidecar, so resolution reports
     `verification_limited` and the install path refuses it rather than
     inventing a digest.
   - `ArtifactValidator` — reuses `devkit-download::http::validate_url` and
     verifies digest shape; reports "verification limited" when an official
     checksum is unavailable instead of fabricating one.
   - `RedirectPolicy` — the ADR 0008 logic in `devkit-download` is reused;
     adding a new trusted CDN host requires an ADR-level change, not catalog
     data.
   - `SourceHttp` — injectable metadata HTTP trait. Production uses a reqwest
     client over rustls; tests use an in-memory fake, so no test touches a real
     host.

2. **Unknown official size.** Flutter's manifest publishes a checksum but
   **not** a size. `ResolvedArtifact.size_bytes` is `Option<u64>`; the provider
   performs an HTTPS HEAD against the official archive URL and copies the
   authoritative `Content-Length` (verified live: 1,869,410,092 bytes for
   `flutter_windows_3.50.1-stable.zip`). If the official host supplies no
   length, resolution refuses the install with a clear error instead of
   guessing bytes. The download engine still enforces the hard cap and SHA-256
   against the official digest. The catalog/contract schema is unchanged;
   `Artifact` remains the resolved cache row.

3. **Integration, not replacement.** `devkit-bridge` implements `ProviderSource`
   over the existing public `devkit-jobs::pipeline::InstallSource` trait, so
   `devkit-jobs` stays independent of `devkit-sources`. The existing pipeline
   (RESOLVING -> PREPARING -> DOWNLOADING -> VERIFYING -> EXTRACTING ->
   CONFIGURING -> VALIDATING -> COMPLETED) runs unchanged. PATH configuration
   stays the existing consent-gated `plan_activation`/`activate` flow (ADR
   0007) — installing a version never mutates global state without consent.
   An official provider is used when it publishes an official checksum
   (Flutter, ripgrep). A provider package without one (fd) keeps its existing
   catalogued install path — no install is faked with an invented digest. The
   conversion from `ResolvedArtifact` to `Artifact` requires both an official
   checksum and an official size — neither is ever synthesized. Flutter was
   added to the Django seed catalog with real manifest values so browsing and
   details render real metadata; the install still resolves live through the
   provider.

4. **Catalog stays the metadata authority** for cached browsing; the provider
   registry is the resolution authority for *live* install sources. A provider
   definition (package id -> provider + coordinates) is committed Rust + tested
   fixture data, not user-editable catalog data.

5. **Verification before inclusion.** A new package definition is added only
   after its official metadata endpoint, asset naming, platform coverage, and
   checksum availability are verified against the live provider (recorded in a
   committed fixture). No placeholder URLs or invented digests.

## Consequences

- Flutter can resolve "latest stable" and exact versions across OS/arch from
  official metadata, then download + SHA-256 verify + extract + install +
  validate through the existing pipeline; activation remains consent-gated.
- GitHub-hosted ripgrep/fd resolution exercises the ADR 0008 narrow redirect
  allowlist; ripgrep's published checksum is verified, fd's absence is reported
  honestly (no install is faked).
- Provider-backed installs resolve live metadata, so they need network access
  at install time. `devkit-bridge::api::sources::list_provider_versions`
  exposes the same live listing to the Flutter UI, and Django's
  `sync_official_sources` command can snapshot it for offline browsing —
  neither contains hand-edited version rows. No stale snapshot is silently
  substituted during an install.
- Flutter's official Linux archive is `.tar.xz`, so `devkit-install` gained XZ
  detection/extraction (with the same tar safety checks) via the vendored
  `xz2` crate. Activation of SDK `bin/` tools is covered by ADR 0010.
- Python, Node.js, Go, Rust, Java (Temurin), Git, CMake, Ninja and fd are now
  committed `OfficialSource` definitions (see `devkit-sources/src/official.rs`)
  with live-verified endpoints, official checksums/sizes and fixture tests.
  Checksum provenance is governed by ADR 0013. No download-engine changes were
  needed.
- The new crate adds one workspace member and a dependency edge to
  `devkit-download` (validate_url/redirect policy) and `devkit-core` (types).

## Revisit when

- A provider needs a cross-host CDN not in ADR 0008, or
- Official metadata formats change, or
- Signature verification (beyond SHA-256) is added.
