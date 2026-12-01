# DevKit — Engineering Handoff

> **Audience:** engineers, AI coding agents, reviewers, and future maintainers  
> **Status:** Phase 0 baseline; implementation must follow the contracts in this document  
> **Goal:** provide a single, unambiguous source of truth for building DevKit incrementally

## 1. Product definition

DevKit is a cross-platform desktop application for managing development tools and their versions.

Users can:
1. Discover individual languages, frameworks, SDKs, IDEs, utilities, and AI developer tools.
2. Inspect supported platforms, available versions, dependencies, disk requirements, and installation source.
3. Install an exact version or a supported version channel.
4. Keep multiple versions side by side.
5. select an active version without corrupting system-managed installations.
6. Create or install editable Developer Profiles that bundle package selections.
7. Inspect installation progress, logs, failures, and recovery actions.

### Non-goals for the first implementation

- Replacing every operating-system package manager.
- Running arbitrary scripts supplied by catalog records.
- Installing drivers, kernel modules, or system-wide components without a separate reviewed design.
- Automatically changing a user's global PATH without explicit consent.
- Project-specific environment pinning in Phase 1.
- Running the catalog API as a download proxy for all third-party binaries.

## 2. Confirmed architecture decisions

| Concern | Decision | Reason |
|---|---|---|
| Desktop UI | Flutter | Shared UI code across desktop platforms |
| Local engine | Rust | Safe systems layer for downloads, files, process control, and package lifecycle |
| UI/engine bridge | FFI via `flutter_rust_bridge` | Typed API and generated bindings |
| Catalog | Hybrid | Remote catalog plus local cache |
| Installation ownership | Managed | DevKit owns managed install roots, registry, activation, and lifecycle |
| Remote API | Django REST Framework | Fits the existing Python ecosystem and provides a maintainable catalog service |
| Remote database | PostgreSQL | Catalog metadata, releases, compatibility, and publication state |
| Local database | SQLite | Installed versions, active selections, jobs, cache index, settings |
| Manifests | JSON + JSON Schema | Auditable, versioned, AI- and tool-readable contracts |

Do not change these decisions silently. Propose an Architecture Decision Record (ADR), document trade-offs, and update this handoff when changing them.

## 3. System architecture

```mermaid
flowchart TD
    UI[Flutter Desktop UI] <-->|Generated FFI bindings| BRIDGE[Rust FFI Bridge]
    BRIDGE --> CORE[Rust Application Core]
    CORE --> RESOLVER[Dependency and Version Resolver]
    CORE --> JOBS[Installation Job Manager]
    CORE --> REGISTRY[Local Package Registry]
    CORE --> CACHE[Catalog Cache]
    RESOLVER --> MANIFEST[Manifest Validator]
    JOBS --> DOWNLOAD[Download Manager]
    JOBS --> ADAPTERS[Installer Adapters]
    DOWNLOAD --> VERIFY[Hash and Signature Verification]
    ADAPTERS --> FS[Managed Install Directories]
    REGISTRY --> SQLITE[(SQLite)]
    CACHE --> SQLITE
    CORE <-->|HTTPS JSON API| API[Django REST API]
    API --> PG[(PostgreSQL)]
    API --> CATALOG[Published Catalog Manifests]
    DOWNLOAD --> SOURCES[Approved Official Sources / Verified Mirrors]
```

### Responsibility boundaries

**Flutter**
- Renders UI and gathers user intent.
- Displays plans, progress, logs, errors, and confirmation prompts.
- Does not download or install packages directly.
- Does not decide package trust or bypass Rust validation.

**Rust core**
- Is the authority for local installation behavior.
- Validates manifests and installation plans.
- Resolves dependencies and versions.
- Downloads and verifies artifacts.
- Executes typed installer adapters.
- Maintains installed-version registry and activation.
- Emits structured job events.
- Enforces filesystem boundaries and privilege policy.

**Django catalog API**
- Publishes package metadata, versions, profiles, compatibility, dependencies, and artifact source descriptors.
- Validates and versions submitted catalog records.
- Supports search, filtering, pagination, and manifest retrieval.
- Does not execute package scripts or arbitrary commands.
- Does not need to proxy large binary downloads.

**SQLite**
- Is the local source of truth for DevKit-managed installations and user settings.
- Stores catalog cache entries and job history.
- Must be migrated with explicit schema versions.

## 4. Package acquisition: the correct data flow

The backend must not scrape arbitrary websites at runtime and blindly return files to the client.

Use a curated catalog publishing pipeline:

1. A catalog maintainer adds or updates a package record.
2. The record identifies supported versions, platforms, architectures, official publisher, source URLs, checksums, signatures (when available), dependencies, and installer adapter type.
3. A publication validator checks required fields, URL policy, schema version, duplicate versions, and source provenance.
4. The API publishes the validated manifest.
5. DevKit fetches catalog metadata over HTTPS and caches it locally.
6. When a user selects a package/version, Rust resolves a concrete installation plan.
7. Rust downloads the artifact from the declared official source or approved mirror.
8. Rust verifies the artifact before extraction or execution.
9. A typed installer adapter installs it under the DevKit-managed root.
10. Rust validates the resulting installation and records it in SQLite.

### Important distinction

- **Catalog API:** tells DevKit what a package is, which versions exist, and where trusted artifacts are published.
- **Download manager:** retrieves the exact artifact.
- **Verification layer:** checks integrity and publisher authenticity where possible.
- **Installer adapter:** performs the specific installation method.
- **Registry:** records what was installed and where.

Do not use the Django API as a universal download relay. Use direct HTTPS downloads from official vendor sources or approved mirrors. A mirror may be used only when its provenance and integrity are validated.

### Source acquisition policy

- Prefer official vendor release endpoints.
- Prefer signed releases and publisher signatures when available.
- Require SHA-256 (or stronger) artifact hashes in published manifests.
- A checksum proves that bytes match the manifest; it does **not** prove who published the manifest.
- Protect catalog publication with authenticated maintainer access and signed catalog metadata.
- Restrict schemes to HTTPS; reject credentials in URLs and unsafe redirects.
- Apply host allowlists or package-specific approved-host policies.
- Enforce download size limits and timeouts.
- Never execute a downloaded artifact before verification.
- Do not execute arbitrary `post_install` shell strings from JSON.
- Treat package metadata and release notes as untrusted input.

## 5. Package and profile model

A package is a named product with versioned releases and platform-specific artifacts.

A release can contain multiple artifacts, one per operating system/architecture/installer type.

A profile is an editable list of package requirements. It is not a binary bundle and must not hard-code a single platform artifact.

### Required package fields

- `schema_version`
- `id` — stable reverse-DNS-like identifier, e.g. `devkit.lang.python`
- `name`
- `description`
- `publisher`
- `homepage`
- `category`
- `supported_platforms`
- `versions`
- `default_version_policy`
- `license_expression` or explicit license metadata
- `maintainer`
- `updated_at`

### Required artifact fields

- `os`
- `architecture`
- `installer`
- `url`
- `sha256`
- `size_bytes`
- optional signature metadata
- optional publisher certificate identity
- optional archive root / executable path

### Version selection

Support these policies:
- `exact`: install precisely the requested version.
- `stable`: latest stable release within the package's declared compatibility rules.
- `latest`: newest release allowed by the package policy, including prerelease only if explicitly requested.
- `channel`: stable/beta/dev or package-specific channel.

Always persist both the user's requested version policy and the resolved concrete version. Never silently upgrade an exact pin.

## 6. Managed installation layout

Suggested application data root:

```text
DevKit/
├── downloads/
│   └── <package-id>/<version>/<artifact>
├── packages/
│   └── <package-id>/<version>/
├── shims/
├── cache/
├── logs/
├── state/
│   └── devkit.sqlite
└── temp/
```

Platform-specific roots must use OS-standard user data locations. The directory names above describe logical layout, not hard-coded absolute paths.

### Side-by-side versions

Example:

```text
packages/
└── devkit.lang.python/
    ├── 3.11.9/
    ├── 3.12.7/
    └── 3.13.1/
```

Do not overwrite an existing version directory. Use staging directories and atomic rename where the filesystem supports it.

### Activation

- Keep a per-package active-version record.
- Prefer DevKit-managed shims or explicit environment launch configuration.
- Explain PATH changes and ask permission before applying them.
- Do not overwrite system installations.
- Provide a clear way to revert activation.
- Design project-level pins as a later extension (for example, a project manifest in the working directory).

## 7. Rust workspace

Recommended initial crate layout:

```text
crates/
├── devkit-core/             # orchestration and domain types
├── devkit-bridge/           # flutter_rust_bridge API
├── devkit-catalog/          # API client, cache, manifest loading
├── devkit-manifest/         # schema validation and typed models
├── devkit-resolver/         # version/dependency resolution
├── devkit-download/         # HTTP downloads, resume, hash verification
├── devkit-sources/          # P5-09: official provider registry (ArtifactSource, SourceResolver, Flutter/GitHub sources); depends on devkit-core + devkit-download
├── devkit-install/          # installer adapter interface and lifecycle
├── devkit-registry/         # SQLite repositories and migrations
├── devkit-environment/      # active versions, shims, PATH integration
├── devkit-jobs/             # job state, cancellation, event stream, real install pipeline (P3-03: depends on devkit-download + devkit-install + devkit-registry; tokio current-thread runtime per job; fs4 for the disk-space check)
├── devkit-security/         # URL policy, archive safety, signature checks
└── devkit-platform/         # platform abstraction and OS-specific modules
```

Avoid premature micro-crates. If a module is small and has no independent boundary, keep it inside `devkit-core` until complexity justifies extraction.

*(Status 2026-11-28, P5-09: real crates exist for the layout above except `devkit-manifest`/`devkit-resolver` — kept inside `devkit-core` — and `devkit-environment`/`devkit-security`/`devkit-platform` — not yet extracted. The URL policy lives in `devkit-download`, archive safety in `devkit-install`, receipts in `devkit-registry::installed`, and the install pipeline in `devkit-jobs::pipeline`, per the avoid-micro-crates rule. `devkit-sources` (ADR 0009) is the live-resolution boundary: it resolves official URL/checksum/size only; downloads still go through `devkit-download`, and `devkit-bridge::api::sources::ProviderSource` bridges the result into the unchanged `devkit-jobs` pipeline.)*

## 8. Flutter application structure

Feature-first layout:

```text
apps/desktop/lib/
├── app/
│   ├── app.dart
│   ├── router.dart
│   └── theme/
├── core/
│   ├── bridge/
│   ├── errors/
│   └── widgets/
├── features/
│   ├── dashboard/
│   ├── explore/
│   ├── package_details/
│   ├── profiles/
│   ├── installed/
│   ├── downloads/
│   └── settings/
└── main.dart
```

Use Riverpod for application state and dependency injection, and GoRouter for navigation unless an ADR documents a better choice. Keep generated FFI code isolated from feature widgets.

## 9. FFI contract principles

The bridge should expose domain operations, not raw filesystem or process APIs.

Initial operation families:
- `get_app_info()`
- `get_system_info()`
- `search_catalog(query, filters, page)`
- `get_package_details(package_id)`
- `get_install_plan(package_id, version_policy)`
- `start_install(plan_id)`
- `cancel_job(job_id)`
- `get_job(job_id)`
- `watch_job_events(job_id)`
- `list_installed_packages()`
- `list_installed_versions(package_id)`
- `set_active_version(package_id, version)`
- `remove_managed_version(package_id, version)`

Use typed request/response models. Return structured errors with stable error codes. Long-running jobs must not depend on a Flutter widget remaining mounted. Persist job state and event history.

Do not expose `run_shell(command: String)` or an equivalent unrestricted API.

## 10. Installer adapter contract

Installer adapters should be selected by a typed manifest field and implement a constrained interface.

Conceptual interface:

```rust
trait InstallerAdapter {
    fn validate(&self, artifact: &Artifact, target: &InstallTarget) -> Result<()>;
    async fn install(
        &self,
        artifact: &VerifiedArtifact,
        target: &InstallTarget,
        progress: ProgressSink,
        cancel: CancellationToken,
    ) -> Result<InstallReceipt>;
    async fn validate_installation(
        &self,
        receipt: &InstallReceipt,
    ) -> Result<ValidationReport>;
    async fn uninstall(&self, receipt: &InstallReceipt) -> Result<()>;
}
```

The exact async trait design depends on the selected Rust runtime and crate versions. Keep this interface conceptual until the first adapter is implemented.

Initial adapters:
1. Managed ZIP/TAR archive extraction.
2. Vendor-provided installer executable with explicit silent-install contract.
3. MSI adapter on Windows.
4. Package-manager adapter only when the user explicitly opts into external package-manager ownership.

For external package managers, clearly distinguish externally managed software from DevKit-managed files. Do not claim full version ownership if the external manager does not expose exact versions.

## 11. Installation job state machine

```text
QUEUED
  -> RESOLVING
  -> PREPARING
  -> DOWNLOADING
  -> VERIFYING
  -> EXTRACTING or INSTALLING
  -> CONFIGURING
  -> VALIDATING
  -> COMPLETED
```

Terminal or control states:
- `FAILED`
- `CANCELLED`
- `PAUSED` (only where safe resume is supported)
- `ROLLING_BACK`
- `ROLLED_BACK`

Every transition should emit a structured event with timestamp, job ID, package ID, version, stage, progress, and a safe user-facing message. Logs must not include secrets or sensitive URL query parameters.

Cancellation must be cooperative. Do not terminate arbitrary system processes without a clear ownership relationship.

## 12. Local persistence

SQLite entities (initial logical schema):

- `packages`: stable package identity and cached metadata.
- `package_versions`: release metadata and compatibility.
- `installed_versions`: package/version/install path/status/receipt.
- `active_versions`: package to active version mapping.
- `installation_jobs`: job state and timestamps.
- `installation_events`: ordered progress/error events.
- `catalog_cache`: cached responses and ETag/last-modified metadata.
- `profiles`: user profiles.
- `profile_packages`: package/version policy membership.
- `settings`: application settings and consent state.
- `schema_migrations`: database migration history.

Use foreign keys, transactions, indexes for common lookups, and migration tests. Store paths as platform-native strings and validate that managed paths remain inside the DevKit root.

## 13. Django API outline

Version the API from the beginning, e.g. `/api/v1/`.

Suggested endpoints:
- `GET /api/v1/catalog/packages`
- `GET /api/v1/catalog/packages/{package_id}`
- `GET /api/v1/catalog/packages/{package_id}/versions`
- `GET /api/v1/catalog/profiles`
- `GET /api/v1/catalog/profiles/{profile_id}`
- `GET /api/v1/catalog/categories`
- `GET /api/v1/catalog/health`

Use pagination, filtering, stable IDs, ETags, cache-control, and explicit schema versions. Catalog publication/admin endpoints must require authentication and role checks. Public read endpoints should expose only published records.

## 14. Security requirements

Treat installation as a security-sensitive operation.

- HTTPS only for catalog and artifact downloads.
- Validate manifest schema before use.
- Validate URL scheme, host, redirects, and destination.
- Verify artifact hash before extraction or execution.
- Verify publisher signatures when available.
- Defend against path traversal, symlinks escaping target roots, zip bombs, oversized files, and malformed archives.
- Use staging folders and atomic activation.
- Do not run the whole application as administrator/root.
- Elevate only a narrow, explicit operation when unavoidable, with user consent.
- Never execute manifest-provided arbitrary shell commands.
- Keep secrets out of logs and crash reports.
- Provide uninstall/rollback receipts.
- Sign release binaries and publish checksums.
- Keep dependency versions reviewed and updateable.

## 15. Testing strategy

### Flutter
- Widget tests for navigation, empty/loading/error states, package details, profiles, and job progress.
- State-management tests for cancellation and refresh.
- Golden tests only for stable, high-value screens.

### Rust
- Unit tests for version policies, resolver, manifest validation, URL policy, archive safety, and state transitions.
- Integration tests using local fixture HTTP servers and temporary directories.
- Property/fuzz tests for manifest parsing and archive path validation.
- Never make unit tests depend on live vendor URLs.

### Django
- Model, serializer, permission, API, pagination, and publication validation tests.
- Test unpublished records are not publicly visible.
- Test invalid or unsafe artifact descriptors are rejected.

### End-to-end
- Clean Windows/macOS/Linux virtual machines.
- Install exact version, install second version side by side, switch active version, cancel, fail, recover, uninstall, and reinstall.
- Offline cache behavior.
- Upgrade from previous database schema.
- Verify release artifacts start on clean machines.

## 16. CI/CD and release policy

### Pull request / push CI

Run:
- formatting checks
- static analysis and lint
- unit tests
- schema validation
- Django tests
- Flutter tests
- Rust tests
- build smoke tests on supported OS runners

A pull request must pass required checks before merge. Protect the default branch and require review.

CI layout (`.github/workflows/ci.yml`): piecemeal jobs (Rust, Flutter, Django,
schema validation, codegen drift) run on `ubuntu-latest`; **Linux smoke** and
**macOS smoke** repeat the same combined Rust + Flutter checks per platform so
OS-specific behavior (filesystem, fixture archives, HTTP fixtures) is verified
on each supported OS runner.

### Release

- Release workflow is triggered by a version tag such as `v0.1.0`.
- Re-run required tests before packaging.
- Build Windows, macOS, and Linux on native hosted runners.
- Package platform outputs and generate SHA-256 checksums.
- Sign binaries/notarize macOS builds when signing credentials are configured.
- Publish a GitHub Release only after all required build/test jobs succeed.
- The Windows job's test-suite output is attached to the release as `DevKit-Windows-test-results.txt` and covered by the published checksums.
- Never store signing credentials in the repository; use CI secrets.
- A failed platform build must fail the release workflow rather than silently publishing a partial release.

### Expected artifacts

| Platform | Deliverable | Notes |
|---|---|---|
| Windows | `.exe` installer or portable `.zip` | Flutter Windows build output is not automatically a single self-contained EXE; bundle required runtime files or create an installer |
| macOS | `.dmg` containing `.app` | Sign and notarize for normal distribution; `.app` is a bundle directory |
| Linux | `.AppImage` and/or `.tar.gz` | AppImage packaging requires additional tooling and testing on supported distributions |

**Interim scope (superseded in Phase 5):** while Phases 1–4 were in progress, releases published Windows only (`.zip` bundle plus test results). Phase 5 (P5-03) restores the macOS `.dmg` and Linux `.tar.gz` jobs with artifact smoke checks, and all three platform builds are now required before publish. Signing/notarization (P5-04, ADR 0012) is wired for Windows `signtool` and macOS codesign/notarize/staple when maintainer secrets exist; each job uploads a real `signing-status-*.txt` marker and release notes embed those markers. Until credentials are configured the artifacts are honestly unsigned. Do not claim notarized/full clean-machine validation before the first real tagged CI run.

## 17. Phase plan

### Phase 0 — architecture and contracts
- [x] Confirm architecture decisions
- [x] Define acquisition and trust boundaries
- [x] Define UI/UX direction
- [x] Define CI/release approach
- [x] Approve package/profile JSON Schemas (`schemas/`, validated by `scripts/validate_schemas.py` in CI)
- [x] Finalize FFI request/response/event types (`docs/ffi/bridge-contract.md`; generated signatures pinned when the bridge lands in Phase 1)
- [x] Finalize SQLite schema and migrations (`docs/architecture/local-database.md`)
- [ ] Select license with legal review (blocked — see `tasks/TODO.md` P0-15)

Phase 0 status and verification log: `docs/phases/PHASE_0.md`. Toolchain decisions that were open during drafting are now recorded as ADRs (§20).

### Phase 1 — desktop shell
- Flutter desktop shell and navigation — done (all six destinations real, responsive breakpoints verified)
- Rust workspace and generated bridge — done (`crates/devkit-bridge`, FRB 2.13.0 pinned, ADR 0002/0006)
- Manifest loader/validator — done (`crates/devkit-core/src/manifest.rs`)
- Local fixture catalog + SQLite cache — done (`crates/devkit-catalog`, `crates/devkit-registry`)
- Simulated job manager — done (`crates/devkit-jobs`, full state machine + event persistence)
- Explore/package detail/profile screens — done (consume fake repositories that mirror the planned FFI shape, DESIGN.md §11)
- Installed and Downloads screens with simulated jobs — done
- Settings shell — done (persisted theme mode, storage location display, redacted diagnostics stub)
- No real installer yet (by design; Phase 3)
- Status and verification log: `docs/phases/PHASE_1.md`. The P1-08 final "screens bind to the bridge without widget changes" proof was closed on 2026-11-16 via P3-05 (provider defaults swapped to the FFI repositories, zero widget changes).

### Phase 2 — remote catalog
- Django API and PostgreSQL — done (P2-01/P2-02/P2-03/P2-05, `services/catalog-api/`)
- Catalog publication workflow — done (validation gate + publish/unpublish in Django admin)
- Client cache and offline browsing — done (P2-04: `crates/devkit-catalog/src/remote.rs`, ETag revalidation + offline fallback over the `catalog_cache` SQLite table; bridge ops for the UI stay wired per the P1-08 mapping)

### Phase 3 — managed installation (complete 2026-11-23; see `docs/phases/PHASE_3.md`)
- Download/verify engine (P3-01, `crates/devkit-download` — done 2026-11-14)
- Archive adapter (P3-02, `crates/devkit-install` — done 2026-11-14)
- Exact version installation and side-by-side registry (P3-03 — done 2026-11-15: real pipeline in `crates/devkit-jobs/src/pipeline.rs`, receipts in `crates/devkit-registry/src/installed.rs`)
- Activation and rollback (P3-04 - done 2026-11-15: `crates/devkit-jobs/src/environment.rs`, ADR 0007 - `plan_activation`/`activate` with consent gating (`PERMISSION_REQUIRED` on decline, nothing written), reversible activation (mapping + shim restore on failure), `.cmd` shims under `<managed-root>/shims/`, user-scope `HKCU\Environment\Path` only behind explicit consent; 132 workspace tests green; Flutter contract + consent dialog asserted by widget tests). Extended 2026-11-28 by ADR 0010: macOS/Linux gain user shell-profile PATH writes behind the same consent gate, per-OS shim format, and one shim per SDK `bin/` tool (Flutter `flutter` + `dart`) so a single stable PATH entry covers every version.
- Bridge integration and the P1-08 final proof (P3-05 - done 2026-11-16: `crates/devkit-bridge/src/api/{engine,catalog,jobs,installed,error}.rs` — process-global `init_engine` lifecycle, offline catalog reads + HTTPS `sync_catalog`, real install jobs with persisted event replay + `watch_jobs`/`watch_job_events` streams, settled-state registry reads, consent-gated activation pair, receipt-driven uninstall, `BridgeError` mirroring `devkit_core::error::ErrorCode` one-to-one; Dart provider defaults swapped to `lib/core/data/ffi_repositories.dart` with fakes kept under `flutter test` — zero widget changes, so the Phase 1 screens drive the real engine; end-to-end flow proven against a loopback fixture server in `crates/devkit-bridge/tests/install_flow.rs`; 138 Rust tests + 43 Flutter tests green); `exe` adapter done with P3-06 (2026-11-17: `crates/devkit-install/src/exe.rs`, fixed silent-install contract per installation-lifecycle.md §2.1, Windows-only pipeline gate, receipt v2); `msi` adapter done with P3-07 (2026-11-23: `crates/devkit-install/src/msi.rs`, fixed `msiexec` silent contract per installation-lifecycle.md §2.2, read-only ProductCode read, `msiexec /x` undo on rollback/uninstall, receipt v2 `vendor` part). Phase 3 complete.

### Phase 4 — profiles and project environments (in progress; see `docs/phases/PHASE_4.md`)
- P4-01 profile resolution engine (done 2026-11-23: `crates/devkit-core/src/profile.rs` — pure, injectable release source; declarative `VersionPolicyName` → runtime `VersionPolicy`; `resolve_profile` produces a reviewable plan preserving exact pins, with required/optional semantics and stable codes; 11 in-memory tests)
- Editable profiles (P4-02/P4-03/P4-04 done 2026-11-23: `resolve_profile` + `apply_profile` bridge ops — reviewable plan, real install jobs per selected package, live progress + installed/skipped summary; personal-profile CRUD with catalog-sync preservation and a "Save as personal"/"My profiles" editor; only P4-05 project pinning remains)
- Project-level version pinning (P4-05 done 2026-11-26: `devkit.project.json` schema, pure `devkit-core::project` resolver precedence project > profile > global with exact-wins, `plan_project` read-only bridge op that never auto-applies, Flutter preview section; Phase 4 complete)

### Phase 5 — release hardening (in progress; see `docs/phases/PHASE_5.md`)
- P5-01/P5-02 accessibility + golden tests done 2026-11-26 (`ProgressStage` live-region semantics; 4 deterministic golden widgets with a tolerant comparator; 57 Flutter tests)
- Native packaging (P5-03: restore macOS DMG + Linux AppImage/tar.gz jobs in `release.yml`; gated on native runners + a real tag CI run)
- Code signing and notarization (P5-04: CI plumbing complete per ADR 0012; actual signed/notarized build gated on maintainer certificate + Apple Developer account; never commit secrets)
- Upgrade/recovery tests (P5-05) + documentation polish (P5-06) + first `v0.1.0` release (user-gated)
- Post-Phase-5 product work (user-directed 2026-11-27, see `docs/phases/PHASE_5.md`): ADR 0008 trusted artifact-source redirects (P5-07 done — GitHub release hosts may redirect to GitHub asset CDNs over HTTPS; no DevKit CDN/proxy; allowlist is Rust compile-time, never catalog data); Downloads empty state + Explore action (P5-08 done); provider-based artifact source registry (P5-09 implemented — ArtifactSource/SourceResolver/Flutter and GitHub sources, live version listing + Django sync, verify official sources, no invented URLs/checksums; Python/Node/Go/Rust/Java/Git/CMake/Ninja/fd providers now implemented (ADR 0013 checksum provenance); three-platform Flutter live install remains a user-gated large download) and full Downloads overhaul (P5-10 done — ADR 0011 pause/resume with Range + SHA-256 re-seeding, real byte metrics, no fabricated speed/ETA); ADR 0012 secrets-gated signing/notarization with honest status markers

## 18. Definition of done

A feature is not done merely because the happy path works. It must include:
- typed contracts
- error and cancellation behavior
- tests
- logs that do not leak secrets
- documentation
- platform behavior documented
- accessibility and loading/empty/error UI states where applicable

## 19. AI-agent operating instructions

AI coding agents must follow these rules:

1. Read `README.md`, `HANDOFF.md`, `DESIGN.md`, and relevant schema files before editing.
2. Do not invent product requirements or silently change architecture decisions.
3. Work in small, reviewable tasks. State the files to be changed before broad refactors.
4. Do not implement real package installation before manifest, bridge, and installer contracts are approved.
5. Never add arbitrary shell execution from catalog data.
6. Never download or execute software during tests. Use local fixtures and mocked adapters.
7. Keep Flutter UI independent from installer internals.
8. Keep platform-specific code behind Rust platform interfaces.
9. Add tests for every new resolver, manifest, registry, installer, or security behavior.
10. Update docs and schemas whenever contracts change.
11. Do not commit secrets, signing keys, personal access tokens, or real user data.
12. If a requirement is ambiguous or conflicts with this handoff, stop and ask instead of guessing.
13. Prefer the smallest maintainable solution; avoid speculative abstractions.
14. Before marking work complete, run the relevant formatters, analyzers, tests, and build checks and report exact results.

### Task response format for AI agents

For each task, report:
- **Goal**
- **Assumptions**
- **Files changed**
- **Implementation**
- **Tests run and results**
- **Known limitations**
- **Next task**

## 20. Open decisions

These require explicit decisions before implementation reaches the relevant phase. Resolved Phase 0 items now carry ADR references; do not re-open them without an ADR.

**Resolved (ADR):**
- ~~Minimum supported Windows/macOS/Linux versions and CPU architectures.~~ → ADR 0004 (Windows 10 1809+, macOS 12+, glibc 2.35 Linux; x64/arm64).
- ~~Rust async runtime and HTTP client.~~ → ADR 0002 (tokio + reqwest/rustls).
- ~~Exact `flutter_rust_bridge` version and generated-code workflow.~~ → ADR 0002 (FRB v2; exact crate pinned when the bridge lands in Phase 1).

**Still open:**
- Installer signing/notarization identity and release ownership (Phase 5; requires code-signing certificate and Apple Developer account).
- Whether to support external package managers in the first public release (default: no; revisit with user research).
- Final license choice and legal review — **blocked**; the source-available non-commercial draft in `LICENSE` must be reviewed by a qualified lawyer before public distribution (governing law, contributor copyright ownership, enforcement). Alternatives are described in `README.md`.
