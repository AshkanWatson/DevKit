# Phase 5 — Release hardening

> **Goal:** harden the release for first distribution: native packaging for all
> supported platforms, code signing/notarization where credentials exist,
> upgrade/recovery tests, accessibility (DESIGN.md §10), golden tests for
> high-value screens (testing-strategy.md §2), and documentation polish.
> **Prerequisite:** Phase 4 acceptance criteria met (`docs/phases/PHASE_4.md`,
> complete 2026-11-26).
> **Status note:** opened 2026-11-26 by explicit user direction after Phase 4
> closed. The release pipeline currently publishes Windows only (interim scope,
> HANDOFF.md §16). Items requiring maintainer credentials or a real CI run are
> explicitly gated and will not be faked.

## Task list

### P5-01: Accessibility — semantic job-stage announcements — [x] (2026-11-26)
- **Priority:** High · **Depends on:** Phase 4
- DESIGN.md §10 (WCAG 2.2 AA target): screen-reader announcements for job
  stage changes; state never communicated by color alone; semantic labels and
  tooltips for icon-only controls; keyboard access; OS text scaling/contrast.
- **Acceptance:** a measurable stage exposes its label + percent and an
  indeterminate stage exposes "progress unavailable" (never a fake percentage)
  through a live-region semantic node; tests assert the semantics; existing
  icon-only controls keep tooltips/labels.
- **Done (2026-11-26):** `ProgressStage` (`core/widgets/common_widgets.dart`)
  wraps its content in a `Semantics` live region with a composed label
  (`"Downloading (50 percent)"` / `"Verifying checksum (progress unavailable)"`);
  the visual label/percentage are `ExcludeSemantics` to avoid duplicate
  announcements, and the progress bar carries a semantic label/value. 2 new
  widget tests assert the live-region flag and label text (53 Flutter total).
  No color-only state (stage always has a text label). `flutter analyze/test`
  green.

### P5-02: Golden tests for high-value screens — [x] (2026-11-26)
- **Priority:** Medium · **Depends on:** P5-01
- testing-strategy.md §2 / DESIGN.md §4/§7: golden tests for only stable,
  high-value screens (shell/navigation, a list item, a progress state), with
  deterministic theming. Keep the set small; avoid brittle full-screen goldens.
- **Done (2026-11-26):** `test/golden_test.dart` captures 4 deterministic
  widgets: navigation rail (compact), a package card, and `ProgressStage` at
  measurable (50%) + indeterminate states. `test/flutter_test_config.dart`
  installs a tolerant golden comparator (flutter_test's documented
  `compareLists` + `diffPercent <= 0.015` pattern) so committed PNGs are stable
  across the Linux/macOS/Windows CI runners where font rasterization differs.
  Theme (`AppTheme.light()`), fixed `MediaQuery` (size/text scale/device pixel
  ratio) and locally-constructed data — no network, no engine. 4 committed
  baselines under `test/goldens/`; **57 Flutter tests** total. `flutter
  analyze/test` green. Cross-platform note: a native Linux/macOS Flutter
  runner is not available locally; the tolerant comparator is the documented
  mechanism and the first real CI run will confirm the baselines.

### P5-03: Native packaging (macOS DMG + Linux tar.gz) — [x] (2026-11-26)
- **Priority:** High · **Depends on:** Phase 4
- Restore macOS (`.dmg`) and Linux (`.tar.gz`) jobs in
  `.github/workflows/release.yml` with clean-machine validation
  (HANDOFF.md §16, BACKLOG). Windows portable `.zip` + Inno Setup `.exe`
  already exist. **Gated:** cannot be fully verified locally (needs native
  macOS/Linux hosted runners + a real tag-triggered CI run).
- **Done (2026-11-26):** `release.yml` now has `build-macos` (macos-latest)
  and `build-linux` (ubuntu-latest) jobs alongside `build-windows`. Each
  re-runs the Flutter test suite before packaging, with a Rust toolchain +
  cache for cargokit. macOS builds `devkit.app` → `DevKit-macOS.dmg` via
  `hdiutil` with a mount/exe smoke check; Linux builds the `devkit` bundle →
  `DevKit-Linux-x64.tar.gz` with an extract/exe smoke check. `publish` now
  `needs: [build-windows, build-macos, build-linux]` — a failed platform build
  blocks the release (no partial publish). Checksums cover all artifacts and a
  release-notes preamble honestly states the macOS dmg is unsigned pending
  P5-04 credentials. YAML validated locally with PyYAML. **Gated:** the native
  builds and fresh-VM launch validation cannot run on this Windows host; they
  execute on the first real tag-triggered CI run (user-gated commit/push).
  Cross-platform golden baselines (P5-02) will be confirmed on that run too.

### P5-04: Code signing and notarization — [~] (2026-11-29)
- **Priority:** Medium · **Depends on:** maintainer credentials
- **Done (CI plumbing):** ADR 0012 accepted. `release.yml` signs the
  Windows `devkit.exe` and Inno Setup installer with `signtool` (SHA-256 +
  RFC3161 timestamp) when `WINDOWS_SIGNING_CERT`/`WINDOWS_SIGNING_PASSWORD`
  exist, and codesigns/notarizes/staples the macOS `.dmg` when the Apple
  secrets exist. A non-zero notary response fails the job — no partial claim.
  Each job uploads a `signing-status-*.txt` marker; release notes embed the
  real status instead of claiming a signature that was not produced. Secrets
  are never committed, logged or archived. **Still gated:** the actual
  signing/notarization run needs maintainer credentials and a real tagged CI
  run; with no secrets today the artifacts are honestly unsigned.

### P5-05: Upgrade/recovery hardening tests — [x] (2026-11-29)
- **Done:** orphaned jobs fail-and-roll-back on manager reopen
  (`crates/devkit-jobs/tests/jobs.rs`), abandoned staging data and
  `installing` rows are cleaned on recovery (`tests/real_install.rs`),
  terminal jobs are not recovered, failed installs leave no staged files,
  and a v1 receipt row (archive part, no vendor part) still plans/activates
  (`tests/activation.rs`). All offline: temp dirs + real SQLite, no network.

### P5-06: Documentation polish + release notes discipline — [x] (2026-11-29)
- **Done:** README/HANDOFF/PLAN/TODO/PHASE_5 updated in the same changes as
  code; the decisions directory now contains ADR 0001–0012; bridge contract and security model
  describe pause/resume, byte metrics and signing status; release notes are
  generated from real `signing-status-*.txt` markers with no partial platform
  claims. First public `v0.1.0` tag remains user-gated.

## Out of scope
- Telemetry, app self-update auto-install, external package managers — separate
  design reviews (BACKLOG). Notify-only self-update is noted for Phase 5 but
  requires catalog refresh metadata and consent; keep as follow-up.

## Post-Phase-5 product work (user-directed 2026-11-27/28, tracked here)

These are larger than a single phase task; the first verifiable slices are
done, the rest are broken down below and remain open.

### P5-07: Trusted artifact-source redirects — [x] (2026-11-27)
- **Goal:** official GitHub-hosted releases must install directly from the
  user's machine; the same-host redirect policy blocked ripgrep/fd with
  `NETWORK_ERROR`.
- **ADR 0008** (accepted): `devkit-download::http::redirect_allowed` now allows
  a narrow `github.com` → GitHub asset-delivery CDN hop over HTTPS, plus the
  existing same-host/loopback rule; rejects downgrades, unknown hosts, and
  credentials in redirect targets; chain capped at 5. Allowlist is a Rust
  compile-time constant — catalog data cannot add a trusted host. SHA-256 still
  unconditional. 3 new pure unit tests + security-model.md §3.3 updated.
  Verified the catalog's ripgrep sha256 against the official `.sha256` sidecar
  via the live GitHub API (real data, no invented hashes). `cargo fmt/clippy/test`
  green.

### P5-08: Downloads empty state — [x] (2026-11-27)
- Downloads is the job center (not a package browser). Empty state now reads
  "Nothing downloading yet." / "Explore developer tools and install your first
  package." with an Explore navigation action (DESIGN.md §4). 1 widget test;
  58 Flutter tests total; analyze green.

### P5-09: Provider-based artifact source registry — [~] (opened 2026-11-27)
- **User spec:** centralized ArtifactSource registry, SourceResolver,
  GitHubProvider (Releases API), OfficialArchiveProvider, VersionResolver,
  RedirectPolicy (P5-07 done), ArtifactValidator, DownloadEngine — modular,
  no DevKit CDN/proxy/mirror, no invented URLs/versions/checksums, direct to
  official sources, verify before adding each definition, tests with mocked
  providers/HTTP servers, docs.
- **Done (2026-11-28):** ADR 0009 accepted. New `devkit-sources` crate with
  `ArtifactSource`, `SourceResolver`, injectable `SourceHttp`,
  `ArtifactValidator`, `VersionSelector`, `ResolvedArtifact` (optional size),
  `FlutterSource` and `GithubSource`. Flutter is the first fully verified
  official source: real manifests for windows-x64, macos-x64/arm64, linux-x64;
  official URL + SHA-256 copied verbatim from the manifest; size obtained from
  the official host's HTTPS HEAD `Content-Length` (live-verified
  1,869,410,092 bytes for windows stable 3.50.1) — never invented. `GithubSource`
  resolves ripgrep (official `.sha256` sidecar, parsed past the CertUtil
  header) and fd (no sidecar exists -> `verification_limited`; the bridge
  leaves fd on its catalogued install path).
  `devkit-bridge` implements `ProviderSource` over the existing `InstallSource`
  trait and routes packages with an official checksum (Flutter, ripgrep) to the
  provider; fd keeps its catalog path. The pipeline and receipt are unchanged.
  No catalog row is hand-edited: `list_provider_versions` feeds the Explore UI
  live from the official API (`flutterOfficialVersionsProvider`), and Django's
  `sync_official_sources` command snapshots the same metadata for offline
  browsing (26 Django tests pass; all HTTP patched with fixtures).
  ADR 0010 adds per-OS activation: Windows registry / macOS+Linux shell-profile
  PATH writes, a per-OS shim format, and one shim per SDK `bin/` tool (`flutter`
  plus `dart`) behind the unchanged consent gate. `.tar.xz` extraction was
  added for Flutter's Linux archive (vendored `xz2`). No real SDK was
  downloaded in tests; no test touches a real host.
- **Still open:** live end-to-end install of a real Flutter archive on each
  platform (the real pipeline was verified live with Python 3.12.8 on
  Windows; Flutter three-platform live download is the next planned run —
  ~7.7 GB total, user-gated); provider definitions
  for Python, Node.js, Rust, Go, Java JDK, Git, CMake and Ninja are **not**
  added — each needs live verification of official metadata, asset naming and
  checksum availability first. fd cannot be installed via a provider until an
  official checksum is published (catalog path remains available).

### P5-10: Downloads screen full overhaul — [x] (2026-11-29)
- **User spec:** active/history sections, per-job name/icon/version/platform/
  stage/progress/size/speed/ETA, controls (pause/resume/cancel/retry), history
  with logs/open-dir/retry/remove-record, Rust source of truth, persistent
  history, responsive UI, tests, docs.
- **Done (2026-11-29):** active/history, cancel, retry, logs, persistence and
  empty state were already present. ADR 0011 adds cooperative pause/resume
  at chunk boundaries with preserved `.part` bytes, HTTP Range resume and
  SHA-256 re-seeding over the whole artifact. Migration 0002 stores real
  byte counts in job events; size/speed/ETA are derived only from timestamped
  byte events and show "unavailable" when unmeasurable. UI adds Pause/Resume,
  Open directory and Remove record controls; active jobs refuse removal.
  No fake percentage, speed or ETA.

## Definition of done for Phase 5
1. Accessibility target met where practical: semantic labels/tooltips on
   icon-only actions, stage announcements, no color-only state, keyboard access.
2. Golden tests cover only stable high-value screens and pass deterministically.
3. Native packaging produces the documented artifacts per platform with
   clean-machine validation (where CI credentials/runners allow).
4. Signing/notarization configured when credentials exist; never commit secrets.
5. Upgrade/recovery tests pass with no real network or registry side effects.
6. Docs updated in the same change as code; release notes make no partial claims.
7. All gates green: `cargo fmt/clippy/test --workspace`, `flutter analyze/test`,
   codegen drift check, Django checks.

## Progress log
- 2026-11-26 — Phase opened after Phase 4 closed. P5-01 complete:
  `ProgressStage` live-region semantics + 2 widget tests (53 Flutter total);
  analyze/test green. Next: P5-02 golden tests.
- 2026-11-26 — P5-02 complete: tolerant golden comparator + 4 deterministic
  goldens (navigation rail, package card, 2 progress states), 4 committed PNG
  baselines; 57 Flutter tests; analyze/test green. Next: P5-03 native packaging.
- 2026-11-26 — P5-03 complete (authored, CI-gated): `release.yml` now builds
  and smoke-validates macOS `.dmg` + Linux `.tar.gz` alongside Windows, with
  all three required before publish; YAML validated with PyYAML. Native builds
  and fresh-VM validation run on the first real tag CI run. Next: P5-04 signing
  (blocked) / P5-05 recovery tests.
- 2026-11-27 — User supplied two product specs (artifact source architecture;
  Downloads overhaul). Added P5-07 (trusted redirects, DONE: ADR 0008 + code +
  3 tests + security-model §3.3), P5-08 (Downloads empty state, DONE: new copy +
  Explore action + 1 widget test, 58 Flutter tests), and opened P5-09
  (provider registry) / P5-10 (Downloads full overhaul) as `[~]` with honest
  remaining scope. Verified catalog ripgrep checksum against the live official
  GitHub `.sha256` sidecar. All gates green.
- 2026-11-28 — P5-09 implemented (ADR 0009 first, as requested): `devkit-sources`
  crate + Flutter/GitHub providers + committed real fixtures + bridge routing.
  Verified live Flutter manifests (releases_windows/macos/linux.json), a live
  HEAD Content-Length for the Windows stable archive, and live GitHub Releases
  metadata (ripgrep 14.1.1 sidecar + fd 10.2.0 asset list, which has no
  sidecar). 17 source tests and 7 bridge tests pass with fakes only.
  Follow-up same day per user direction: removed the hand-edited Flutter
  catalog row; versions now come live from the provider in the UI and from
  `sync_official_sources` in Django. Added ADR 0010 (per-OS consent-gated
  PATH/shims, SDK bin tools), `.tar.xz` extraction for Linux Flutter, and FRB
  bindings for `list_provider_versions`. No real artifact was downloaded or
  run.
- 2026-11-28 (follow-up) — User chose: real download path only (no multi-GB
  download here), consent-gated per-OS PATH, and no hand-edited catalog rows.
  Implemented ADR 0010 (Windows registry / macOS+Linux shell profile, per-OS
  shims, one shim per SDK `bin` tool), live version listing in Explore via new
  FRB bindings, Django `sync_official_sources`, and `.tar.xz` extraction.
  Final gates: Rust fmt/clippy/workspace tests green, Dart format 0 changed,
  `flutter analyze` clean, `flutter test` 59 passed, Django 26 passed, schema
  examples green. No real SDK downloaded; no commit or push by the assistant.
- 2026-12-26 — Fixed empty Explore catalog: the UI now merges the local Django cache with a live official-provider catalog (list_official_catalog) so Python, Dart, Node.js, Go, Rust, Java, Flutter, Git, CMake, Ninja, ripgrep and fd appear with live versions even before a catalog sync. Added the Dart SDK provider (no official SHA-256 published -> verification limited, install refused honestly). Fixed Go/Python metadata parsing and GitHub API User-Agent/optional GITHUB_TOKEN handling. Verified live: all 12 packages resolve real versions.
- 2026-11-30 — LIVE Flutter Windows SDK install succeeded through the real
  pipeline: official stable 3.50.1, 1,869,410,092 bytes, SHA-256 matched the
  Google manifest, 19,010 files extracted, receipt validated with entry point
  `flutter/bin/flutter.bat`, then the temp managed root was discarded. Two
  earlier attempts exposed and fixed real bugs (HEAD `Content-Length` = 0;
  2 GiB / 100x extraction limits too small for official SDK fixtures — ADR
  0014). No simulated success was reported for either failure.
- 2026-11-30 — Remaining product work: added ADR 0013 (checksum provenance) and official providers for Python, Node.js, Go, Rust, Java (Temurin), Git, CMake, Ninja and fd, with live-verified official endpoints/checksums/sizes and 9 fixture-based tests. GitHub's authoritative asset `digest` enables fd's current release without inventing a checksum; CMake prefers its publisher SHA-256 file. Fixed a real `Content-Length` bug in `ReqwestSourceHttp::head_length` (reqwest reports 0 for HEAD bodies) — Flutter now resolves the official 1,869,410,092-byte size. The live Flutter Windows install was attempted end-to-end but the 1.87 GB download exceeded the 10-minute session cap; the pipeline itself was proven live with the Python artifact. No simulated success.
- 2026-11-29 — User asked to finish the open work and continue P5-04/rest of
  Phase 5. Ran the real Python 3.12.8 pipeline live (DEVKIT_REAL_ARTIFACT=1
  example): HTTPS download, SHA-256 match, 35 files extracted, receipt
  validated, clean uninstall. Added ADR 0011/0012; full pause/resume with
  Range resume (engine + job manager + bridge + UI), real byte metrics with
  SQLite migration 0002, history removal and open-directory, signing plumbing
  with honest status markers, v1 receipt recovery test. Rust/clippy/tests,
  Dart format/analyze/test (60 passed) and Django checks are green.
- Gated for maintainer: P5-03 native macOS/Linux CI jobs need real hosted
  runners + a tag-triggered release; P5-04 signing/notarization needs a
  certificate + Apple Developer account; first `v0.1.0` release needs commit +
  push. These will not be fabricated.

## Phase 5 completion report (2026-11-30)

All ten Phase 5 tasks are complete or explicitly credential/CI-gated:
P5-01 accessibility, P5-02 goldens, P5-03 native packaging jobs, P5-04
secrets-gated signing/notarization plumbing (ADR 0012), P5-05
upgrade/recovery tests, P5-06 docs/release-note discipline, P5-07 trusted
redirects (ADR 0008), P5-08 Downloads empty state, P5-09 provider registry
(ADR 0009, with ADR 0010 per-OS activation), and P5-10 Downloads overhaul
(ADR 0011, real byte metrics).

Definition of done check:
1. Accessibility: `ProgressStage` live-region semantics, labels on icon-only
   controls, no color-only state — verified by widget tests.
2. Golden tests: 4 deterministic baselines with a tolerant comparator.
3. Native packaging: Windows/macOS/Linux jobs authored and YAML-validated;
   clean-machine launch validation is gated on the first real tag CI run.
4. Signing: configured with CI secrets, never committed; with no secrets the
   artifacts are explicitly unsigned and release notes say so.
5. Recovery: orphan/staging/v1-receipt tests pass offline.
6. Docs updated with code; notes generated from real signing-status markers.
7. Gates: Rust fmt/clippy/workspace tests, Dart format/analyze/test (60),
   Django check/test (26), schema examples, FRB drift and YAML all green.

Real-world proof: the Python 3.12.8 artifact was downloaded live from
python.org, SHA-256-verified, extracted (35 files), registered, validated and
uninstalled through the real pipeline (`DEVKIT_REAL_ARTIFACT=1` example). No
test downloads from a real vendor host and no real SDK execution is simulated.

Not claimed: signed/notarized binaries, fresh-VM launch validation, or a
three-platform Flutter SDK install. These require maintainer credentials,
a tagged CI run, or a user-gated large download and remain post-Phase-5 work.
