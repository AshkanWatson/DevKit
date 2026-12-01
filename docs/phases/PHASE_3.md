# Phase 3 — Managed installation

> **Goal:** real managed installation end-to-end: download and verify artifacts from the
> catalog, extract/install them under the DevKit-managed root, record side-by-side
> version receipts, activate versions, and roll back failures — with every security
> rule from `docs/security/security-model.md` and `docs/architecture/installation-lifecycle.md`.
> **Prerequisite:** Phase 2 acceptance criteria met (`docs/phases/PHASE_2.md`).
> **Status note:** started 2026-11-14 by explicit user direction after the user
> installed the app and confirmed Phases 1–2 ("the installing looks like it doesn't
> work / won't add in system PATH" is exactly this phase's scope: real installs,
> receipts, activation, and consent-gated PATH integration).

## Task list

### P3-01: Download and verify engine — [x] (2026-11-14)
- **Priority:** High · **Depends on:** Phase 2 (catalog metadata + manifests)
- New crate `crates/devkit-download` (HANDOFF.md §7 layout): HTTPS-only reqwest/rustls
  streaming download into a staging file, enforced size limits and timeouts, SHA-256
  verification always, cancellation honored at chunk boundaries, Content-Length
  cross-check, redirect policy per the security model (no HTTP downgrade, no
  cross-host redirect follows).
- **Acceptance criteria:** tests run against a **local fixture HTTP server** and temp
  directories (testing-strategy.md — never real vendor hosts); checksum mismatch
  fails with `INTEGRITY_CHECK_FAILED` and the partial artifact is discarded, never
  extracted; a network cut mid-download yields a clean `NETWORK_ERROR` with no
  partial files left behind; cancellation between chunks stops promptly.
- **Delivered (2026-11-14):** crate `crates/devkit-download` with injectable
  transport (`DownloadHttp` + `ChunkStream`, production `ReqwestDownloadHttp` over
  rustls, connect 15 s / read 60 s timeouts), engine `download_and_verify`
  (stream to `destination.part` → Content-Length cross-check → hard size cap =
  declared + max(10 %, 64 KiB) → SHA-256 → rename into place; every failure removes
  `.part`), cooperative `CancelToken` checked per chunk, URL validation
  (`validate_url`: HTTPS-only with the §3.1 loopback carve-out, userinfo rejected)
  and pure redirect decision (`redirect_allowed`: same host + same scheme, cap 5)
  enforced in both engine and transport. Error surface maps transport failures to
  cause chains only — no URLs or query parameters leak (security-model.md §8).
  `NETWORK_ERROR`/`INTEGRITY_CHECK_FAILED` stable codes arrive with the P3-03 job
  mapping; the structured variants here carry the data it needs.
- **Verification (2026-11-14):** `cargo fmt --all` (clean);
  `cargo clippy --workspace --all-targets -- -D warnings` (0 warnings, after fixing
  7 initial findings); `cargo test --workspace --all-targets` = **87 passed, 0
  failed** (was 68: +5 download unit tests incl. `redirect_allowed`/`is_loopback_host`,
  +9 `download_engine.rs` fixture-server tests, +5 `transport_policy.rs` policy
  tests). Tests use the loopback fixture server only; flutter/Django suites are
  unaffected by this change (31 / 18 passing, unchanged).

### P3-02: Archive adapter — [x] (2026-11-14)
- **Priority:** High · **Depends on:** P3-01
- First adapter per installation-lifecycle.md §2: managed ZIP (and TAR) extraction
  with traversal defense (zip-slip), symlink policy, and total-size/file-count bomb
  limits; extraction stays inside the versioned staging directory.
- **Acceptance criteria:** property-style tests on entry-path validation
  (testing-strategy.md § "Property/fuzz"); a crafted traversal archive fails with
  `INTEGRITY_CHECK_FAILED` and is quarantined or deleted; happy-path extraction of a
  committed fixture archive lands files exactly where the receipt says.
- **Delivered (2026-11-14):** new crate `crates/devkit-install` (HANDOFF.md §7
  layout) with:
  - `path::validate_entry_path` — pure, format-agnostic entry-name validation
    (rejects absolute/UNC/drive-letter, `..` traversal, `.` non-canonical, Windows
    reserved device names, trailing dot/space, control chars) and
    `path::ensure_within` lexical containment check.
  - `archive::extract_bytes` / `archive::extract_file` for zip, tar, tar.gz
    (magic-byte format detection). Zip: central-directory **pre-scan** enforces
    file count, total uncompressed size, and per-entry compression ratio before any
    byte is written, then a second pass extracts. Tar (streaming): cumulative size
    and count enforced entry by entry. Symlinks and hardlinks are rejected in both
    formats (staging root is a fresh directory; Windows-first scope — recorded in
    security-model.md §5).
  - Every extracted file is hashed (SHA-256) into `ExtractedFile` for the P3-03
    receipt. On **any** violation, cancellation, or failure the journal quarantines:
    all partially extracted output is deleted and the staging directory is left
    empty. Errors carry stable codes (`INTEGRITY_CHECK_FAILED` for safety
    violations, `INSTALL_FAILED` for filesystem errors, `CANCELLED`).
- **Verification (2026-11-14):** `cargo fmt --all -- --check` (clean);
  `cargo clippy --workspace --all-targets -- -D warnings` (0 warnings);
  `cargo test --workspace --all-targets` = **111 passed, 0 failed** (was 87: +5
  unit tests in `path.rs`, +14 `archive_extraction.rs` tests against committed
  fixtures (`tests/fixtures/happy.zip`, `happy.tar.gz`, generated by the committed
  `generate_fixtures.py`) and in-test crafted hostile archives, +5 proptest
  property tests over entry-path validation). Fixture HTTP/download suites
  unaffected.

### P3-03: Install pipeline and registry receipts — [x] (2026-11-15)
- **Priority:** High · **Depends on:** P3-02
- Wire the real engine into the `devkit-jobs` runner stages
  (`PREPARING`..`VALIDATING`..`COMPLETED`), write install receipts into
  `installed_versions` via `devkit-registry`, implement `validate_installation` and
  `uninstall` for exact versions, and support side-by-side versions
  (installation-lifecycle.md §3/§4, local-database.md §2).
- **Acceptance criteria:** an end-to-end engine test (fixture HTTP server → download →
  verify → extract → receipt → validate → registry) passes; a failure at any stage
  triggers the documented rollback chain and leaves the managed root and registry in
  their pre-install state; two versions of one package can coexist as separate
  receipts.
- **Delivered (2026-11-15):** new `crates/devkit-jobs/src/pipeline.rs` walking the
  real state machine with real work:
  - `RESOLVING` — `InstallSource` trait; production `RegistrySource` resolves the
    current-platform artifact from the catalog cache (`packages`/`package_versions`,
    populated by the Django catalog client). `PACKAGE_NOT_FOUND` / `VERSION_NOT_FOUND`
    / `UNSUPPORTED_PLATFORM` stable codes; non-`archive` installer kinds are refused
    with `INVALID_ARGUMENT` (exe/msi adapters are P3-06/07). An existing `installed`
    row makes the job an idempotent full-chain "already installed" walk;
    `installing`/`broken` rows are refused with `INSTALL_FAILED` (repair = uninstall
    first).
  - `PREPARING` — staging directory `packages/<pkg>/<version>.staging-<job-id>/` +
    sibling `<staging>.artifact.bin` file (version-management.md §2 rule 2), disk
    space check via `fs4` (declared size + max(10 %, 64 KiB)).
  - `DOWNLOADING` — `devkit-download` engine with **real byte-count progress
    events** (one event per 5 % of the declared size, computed from real bytes —
    no fake percentages); `devkit-download` gained
    `download_and_verify_with_progress` and `CancelToken::from_shared` (the job's
    cooperative-cancel flag drives the engine directly).
  - `VERIFYING` / `EXTRACTING` — real SHA-256/size report, then the P3-02 archive
    adapter (traversal/link/bomb defenses, per-file hashes).
  - `CONFIGURING` — atomic rename into `packages/<pkg>/<version>/` (never
    overwrites an existing version directory) + `InstallReceipt` row (status
    `installing`) through new `devkit-registry::installed::InstalledRepo`
    (`register/get/list/list_for_package/update_status/delete` +
    `active_version/set_active/clear_active_if_points_at` plumbing for P3-04).
  - `VALIDATING` — `validate_installation`: every receipt file exists with its
    declared size, containment inside the managed root (`ensure_within`), declared
    entry point present; test-only `validation_hook` injection point.
  - `COMPLETED` — receipt status flips to `installed`. Cancellation after
    validation completes the registration first (bridge contract § Cancellation
    semantics).
  - **Rollback:** every failure/cancel path runs filesystem cleanup (staging dir,
    artifact file, `.part` file, final dir) + unregistered-receipt deletion
    **before** recording `FAILED`/`CANCELLED` → `ROLLING_BACK` → `ROLLED_BACK` via
    the shared `runner.rs::record_terminal_chain` (extracted from the simulated
    runner; simulated messages unchanged). `RollbackPaths` fields are all-`Option`
    so cleanup can never touch the managed root itself. Registry-write failures
    surface as `DATABASE_ERROR` through the same chain (never a bare escape that
    would strand a job non-terminal).
  - `uninstall_version` — exact-version uninstall: receipt/row path agreement,
    containment check, `removing` status, active-mapping cleared when it points at
    the version (FK order), directory deleted, row removed; siblings untouched;
    re-uninstall reports `NotFound`. `cleanup_abandoned` removes staging data +
    `installing` rows left by dead jobs; `JobManager::open_with(managed_root)`
    wires it into orphan recovery. `JobManager::enqueue_real_install` runs the
    pipeline on a per-job thread with a per-job tokio current-thread runtime.
  - `InstallReceipt` JSON (`receipt_version` 1): artifact format/SHA-256/size,
    managed-root-relative `install_path`, per-file `{relative_path, size_bytes,
    sha256_hex}` (platform-native paths), `executable_relative_path`,
    `archive_root`, `job_id`, `installed_at` — documented in local-database.md §2.
- **Verification (2026-11-15):** `cargo fmt --all` (clean);
  `cargo clippy --workspace --all-targets -- -D warnings` (0 warnings);
  `cargo test --workspace --all-targets` = **123 passed, 0 failed** (was 111: +12
  `tests/real_install.rs` — end-to-end happy path through `JobManager` with stage
  chain + real progress assertions and per-file receipt hashes, checksum-mismatch
  rollback, mid-download cancellation rollback (trickle fixture server),
  validation-failure rollback, `VERSION_NOT_FOUND`, non-archive `INVALID_ARGUMENT`,
  side-by-side 1.0.0 + 1.1.0 with exact uninstall + re-uninstall `NotFound`,
  uninstall clears the active mapping, idempotent re-install, `RegistrySource`
  catalog-cache resolution (+ unknown version/package codes), orphan-recovery
  cleanup, `validate_installation` tamper/entry-point/escape rejection). Tests use
  the loopback fixture server and temp managed roots only. Flutter/Django suites
  are unaffected by this change.

### P3-04: Activation, rollback, and PATH with explicit consent — [x]
- **Priority:** High · **Depends on:** P3-03
- `set_active_version` on the registry (`active_versions`), reversible activation
  (previous active version retained), and DevKit-managed PATH/environment
  integration **gated on explicit user consent**: the UI shows exactly what will
  change before anything is applied (security-model.md §1, DESIGN.md §8). No global
  state is modified by the install pipeline itself (installation-lifecycle.md §1).
- **Acceptance criteria:** activation is reversible and tested; PATH/env writes are
  behind a consent step whose dialog content is asserted by widget tests; declining
  consent changes nothing; a failed activation reverts cleanly.
- **Delivered (2026-11-15):** `crates/devkit-jobs/src/environment.rs` (ADR 0007):
  - `plan_activation` — pure read producing the consent dialog's data
    (`ActivationPlan`: per-entry-point shim plan `shims\<stem>.cmd` → absolute
    target, `PathChange::{AlreadyPresent, Append(entry), Unavailable}`,
    `previous_active_version`). Requires an `installed` receipt row
    (`VERSION_NOT_FOUND` unknown / `INSTALL_FAILED` for `installing`/`broken` —
    repair = uninstall + reinstall); library packages (no entry point) activate
    with no shim.
  - `activate` — applies the plan only with `ActivationConsent::Granted`;
    `Declined` → `PERMISSION_REQUIRED` and **nothing is written**. Order:
    mapping → shims (temp file + rename, previous bytes kept) → user PATH only
    when the plan says `Append` (idempotent). Any failure rolls the mapping and
    shim bytes back before the error returns (DESIGN.md journey C step 6).
  - `WindowsUserEnvironment` (ADR 0007): user-scope `HKCU\Environment\Path`
    only — raw `REG_EXPAND_SZ` writes preserving `%VAR%`, case/separator-insensitive
    idempotence, `WM_SETTINGCHANGE` broadcast; never `HKLM`, no elevation. Non-Windows: `UnsupportedPlatformEnvironment` →
    `PathChange::Unavailable` (activation itself still works). The seam is the
    injectable `PathEnvironment` trait — tests record PATH changes in memory,
    the real registry is never touched.
  - Shim lifecycle: last-activation-wins on name collisions (documented,
    ADR 0007); `uninstall_version` removes dangling shims (content matches the
    removed install path) when it cleared the active mapping.
  - Flutter (Phase 1 contract, fakes): `ActivationPlan` domain model,
    `InstalledRepository.planActivation`, `showActivationConsent` dialog, and
    the Installed screen Set Active flow = plan → consent → activate.
- **Verification (2026-11-15):** `cargo fmt --all` (clean);
  `cargo clippy --workspace --all-targets -- -D warnings` (0 warnings);
  `cargo test --workspace --all-targets` = **132 passed, 0 failed** (was 123: +9
  `tests/activation.rs` — plan shows shims/PATH append/previous active and
  writes nothing; granted activation switches mapping + shim content +
  idempotent single PATH entry; declined consent changes nothing
  (`PERMISSION_REQUIRED`); injected PATH-write failure rolls mapping + shim
  back; unknown/installing/broken rows refused with stable codes;
  `AlreadyPresent` appends nothing; uninstall of the active version removes its
  shim (and keeps it when uninstalling an inactive version); library packages
  activate without a shim; `remove_shims_referencing` deletes only matching
  shims). Widget tests assert the consent dialog content (shim file, user-PATH
  line, reversibility note), that Cancel changes nothing, and that Confirm
  activates. `flutter analyze` (no issues); `flutter test` = **34 passed**
  (was 32). UI still binds to fakes until P3-05.

### P3-05: Bridge integration and end-to-end proof — [x] (2026-11-16)
- **Priority:** High · **Depends on:** P3-03 (P3-04 for activation ops)
- Expose the real install operations over the existing FRB surface
  (docs/ffi/bridge-contract.md ops: `start_install`, `cancel_job`, `get_job`,
  `watch_job_events`, `list_installed_packages`, `list_installed_versions`,
  `set_active_version`, `uninstall`), swap the Dart provider defaults from fakes to
  the FFI repositories (the **P1-08 final proof**: no widget changes), and run the
  end-to-end flows through the bridge against fixture servers.
- **Acceptance criteria:** the same screens drive the real engine (covered by widget
  tests running against the FFI repositories in integration mode); the deferred
  P1-08 acceptance line is closed in `docs/phases/PHASE_1.md`.
- **Verified (2026-11-16):** `crates/devkit-bridge/src/api/` gained `engine.rs`
  (`init_engine` process-global lifecycle, idempotent, default paths per HANDOFF.md
  §6, migrations + orphan recovery at init; `get_engine_paths`), `catalog.rs`
  (offline `search_catalog`/`get_package_details`/`list_catalog_profiles` over the
  SQLite cache + HTTPS-only `sync_catalog` running the P2-04 client on a dedicated
  thread), `jobs.rs` (`start_install` with `RegistrySource` + `ReqwestDownloadHttp`,
  cooperative `cancel_job`, `get_job`/`list_jobs` snapshots with display names from
  the cache and the last progress of the current stage, persisted `get_job_events`
  replay, `watch_jobs` list stream + `watch_job_events` re-attachable stream — both
  exit when Dart stops listening), `installed.rs` (settled-state registry reads,
  receipt facts, `plan_activation_for` + consent-gated `set_active_version`,
  `remove_managed_version`), and `error.rs` (`BridgeError`{code, message,
  deterministic `diagnostic_id`} mirroring `devkit_core::error::ErrorCode`
  one-to-one). Codegen regenerated (FRB 2.13.0); `PathChangeDto` is a struct +
  unit enum (no freezed dependency). Dart side: `lib/core/data/ffi_repositories.dart`
  maps the generated DTOs onto the unchanged domain contracts (consent-dialog copy
  mirrors the P3-04 fake word for word; source-domain-only artifact mapping;
  newest-first version normalization shared with the fake); provider defaults in
  `repository_providers.dart` now select the FFI repositories at runtime —
  `Platform.environment.containsKey('FLUTTER_TEST')` keeps the fakes under
  `flutter test`, so widget tests still never touch FFI or the engine. End-to-end
  proof: `crates/devkit-bridge/tests/install_flow.rs` drives init → cache seed →
  real install from a loopback fixture server → persisted event replay → registry
  reads → declined-consent refusal → granted activation (shims written) →
  receipt-driven uninstall, plus the unknown-package `PACKAGE_NOT_FOUND` →
  `ROLLED_BACK` failure path — all through bridge operations only, never real
  vendor hosts, real PATH, or the real registry. Checks: `cargo fmt --all -- --check`
  clean, `cargo clippy --workspace --all-targets -- -D warnings` clean,
  `cargo test --workspace --all-targets` **138 passed / 0 failed** (132 + 6 bridge
  unit + 2 bridge integration), `flutter analyze` clean (0 issues), `flutter test`
  **43 passed** (34 baseline + 9 mapping/provider tests in
  `test/ffi_repositories_test.dart`). P1-08 closed in `docs/phases/PHASE_1.md`;
  bridge-contract.md updated to the live surface in the same change.

### P3-06: `exe` adapter with a fixed silent-install contract — [x]
- **Priority:** Medium · **Depends on:** P3-03
- Vendor installer executables run with fixed, documented silent flags per
  installer kind — never catalog-supplied strings (installation-lifecycle.md §2 #2,
  security-model.md). Cancellation of a running installer is owned by the job.
- **Acceptance criteria:** flags come from a hardcoded per-adapter table reviewed in
  this document; a test asserts the constructed command line for each supported
  installer kind and that catalog text can never reach the command line.
- **Done (2026-11-17):** `crates/devkit-install/src/exe.rs` (Inno Setup + NSIS,
  the table is §2.1 of installation-lifecycle.md); pipeline gates `exe` at
  `RESOLVING` (Windows only, else `UNSUPPORTED_PLATFORM`), runs the vendor
  installer at `INSTALLING` with the job owning the process (cancel = kill),
  writes receipt v2 (`archive` optional + `exe` part); tests assert the
  command line per technology, that catalog text cannot reach it, the
  kill-on-cancel (real process, self-spawned stub), and full rollback.

### P3-07: `msi` adapter — [x] (2026-11-23)
- **Priority:** Medium · **Depends on:** P3-06
- Windows MSI via documented `msiexec` silent flags. Same command-line-construction
  tests as P3-06.
- **Done (2026-11-23):** `crates/devkit-install/src/msi.rs` — the `msi` adapter.
  A verified MSI container (OLE compound magic) is opened as a **read-only
  database** via `msi.dll` FFI to read the `ProductCode` from its Property table
  (never executed for the read); a file without the magic, or with no
  ProductCode, is refused with `INVALID_ARGUMENT`. Fixed command table: install
  `msiexec /i <msi> /qn /norestart INSTALLDIR=<final>`; uninstall/rollback undo
  `msiexec /x <ProductCode> /qn /norestart`. Exit 0 and 3010 (reboot recommended,
  `/norestart` suppresses) succeed; 1605 during uninstall falls back to
  directory removal. `msiexec` resolves from the absolute
  `SystemRoot\System32\msiexec.exe` (never PATH); the same injected `ExeRunner`
  is used so tests never run `msiexec` (28 devkit-install tests including a real
  msi.dll round-trip). The pipeline generalizes the `exe` receipt part to a
  `vendor` part (`technology`, `exit_code`, optional `product_code`) and runs the
  `/x` undo in `Finish::failed/cancelled` and in receipt-driven
  `uninstall_version` (new `vendor_runner` param). Off Windows msi reports
  `INVALID_ARGUMENT` at the gate. Cross-platform CI fixes in the same change:
  the stale `non_supported_installer_kinds` test now uses a later-phase kind
  (`dmg`), and `shims_dir_entry` builds the PATH entry lexically so macOS
  `/var`→`/private/var` canonicalization cannot make activation non-idempotent.
  Generated Dart comments refreshed to match CI's codegen toolchain.
  installation-lifecycle.md §2/§2.2/§3, local-database.md §2,
  security-model.md §6 updated in the same change.

## Out of scope

- `dmg`/`pkg`/`appimage` adapters and macOS/Linux release builds — Phase 5
  (installation-lifecycle.md §2 #4; first Windows release is the interim scope).
- `external_package_manager` adapter — opt-in design + ownership decision first
  (HANDOFF.md §10, BACKLOG).
- Repair operation — backlog, after uninstall/validate are proven.
- Download resume (HTTP range) — backlog; only where sources support it.

## Definition of done for Phase 3

1. All engine tests use local fixture HTTP servers / committed fixture archives and
   temp directories; no test touches a real vendor host (testing-strategy.md rule 1).
2. HTTPS-only and redirect policy are enforced and tested at the download engine.
3. SHA-256 verification is unconditional; a mismatch never extracts or executes.
4. Receipts support side-by-side versions; uninstall removes exactly one version.
5. PATH/env changes require the consent dialog, and its content is test-asserted.
6. The Flutter UI binds to the real engine through the bridge without widget changes
   (P1-08 final proof closed).
7. Contracts updated in the same change as code: installation-lifecycle.md (status +
   concrete adapter interfaces), docs/ffi/bridge-contract.md (real ops), HANDOFF.md,
   PLAN.md, tasks/TODO.md.
8. All gates green: `cargo fmt/clippy/test --workspace`, `flutter analyze/test`,
   codegen drift check, Django checks.

## Progress log

- 2026-11-14 — Phase opened; task breakdown written; P3-01 started.
- 2026-11-14 — P3-01 complete: `devkit-download` engine verified (fmt, clippy `-D warnings` clean, 87 workspace tests green). Security-model.md §3.1 loopback carve-out and testing-strategy.md fixture-server sanction documented in the same change. Next: P3-02 archive adapter.
- 2026-11-14 — P3-02 complete: `devkit-install` archive adapter (zip/tar/tar.gz) with entry-path validation, bomb limits, link rejection, and quarantine-on-failure; 111 workspace tests green. Security-model.md §5 and installation-lifecycle.md §2 annotated with the concrete adapter policy in the same change. Next: P3-03 install pipeline and registry receipts.
- 2026-11-15 — P3-03 complete: real install pipeline (resolve → prepare → download with real byte-count progress → verify → extract → atomic rename + receipt → validate → complete) with rollback on every failure/cancel, exact-version uninstall, side-by-side receipts, orphan-recovery cleanup, and `RegistrySource` reading the Django-populated catalog cache; 123 workspace tests green. installation-lifecycle.md, local-database.md §2, security-model.md §3/§4, bridge-contract.md, version-management.md §2, and HANDOFF.md §7 annotated in the same change. Next: P3-04 activation/consent (P3-05 bridge swap depends on P3-03).
- 2026-11-15 - P3-04 complete: activation with rollback and consent-gated PATH
  (`devkit-jobs::environment` per ADR 0007 - `.cmd` shims under
  `<managed-root>/shims/`, user-scope `HKCU\Environment\Path` only with
  `REG_EXPAND_SZ` preserved + `WM_SETTINGCHANGE`, injectable `PathEnvironment`);
  declined consent writes nothing (`PERMISSION_REQUIRED`), failures roll back
  mapping + shims, dangling shims GC'd on uninstall; Flutter contract gains
  `planActivation` + `showActivationConsent` with dialog content asserted by
  widget tests; 132 Rust tests + 34 Flutter tests green. version-management.md
  §3, installation-lifecycle.md §4, security-model.md §7, bridge-contract.md,
  and HANDOFF.md annotated in the same change. Next: P3-05 bridge swap (the
  P1-08 final proof) or P3-06 exe adapter.
- 2026-11-16 - P3-05 complete: the real engine surface is live over FRB
  (`init_engine` lifecycle + catalog reads/sync + install jobs with the two
  streams + installed registry + activation consent pair + uninstall, with
  `BridgeError` mirroring `devkit_core::error::ErrorCode` one-to-one); Dart
  provider defaults swapped to `FfiCatalogRepository`/`FfiInstalledRepository`/
  `FfiJobsRepository` (`lib/core/data/ffi_repositories.dart`) with fakes kept
  under `flutter test` — no widget changes (the P1-08 final proof, closed in
  `docs/phases/PHASE_1.md`). End-to-end flow proven against a loopback fixture
  server through bridge ops only (`crates/devkit-bridge/tests/install_flow.rs`).
  138 Rust tests + 43 Flutter tests green; `bridge-contract.md` updated to the
  live surface in the same change. Next: P3-06 exe adapter.
- 2026-11-17 - P3-06 complete: the `exe` adapter with the fixed
  silent-install contract (`crates/devkit-install/src/exe.rs`; Inno Setup +
  NSIS, technology detection from the verified bytes — streaming 1 MiB
  chunks with overlap, `INVALID_ARGUMENT` for anything outside the table;
  `ExeRunner`/`ProcessExeRunner` injectable, un-elevated, cancel = kill).
  The pipeline gates `exe` Windows-only at `RESOLVING`
  (`UNSUPPORTED_PLATFORM` elsewhere), runs it at `INSTALLING` (vendor
  installer writes the final directory directly; rollback target registered
  before the process starts), and writes receipt v2 (`archive` optional +
  `vendor` part; v1 rows still parse — the part was named `exe` at the time,
  generalized to `vendor` in P3-07). Tests assert the constructed command
  line per technology, that catalog text cannot reach it, kill-on-cancel on
  a real process (self-spawned test-binary stub), failure/rollback, and
  receipt/uninstall of exe installs; 161 Rust tests green on Windows and
  153 on Ubuntu (WSL CI proxy), fmt/clippy `-D warnings` clean on both.
  installation-lifecycle.md §2/§2.1/§3, local-database.md §2,
  security-model.md §6, bridge-contract.md, and HANDOFF.md annotated in the
  same change. Next: P3-07 msi adapter.
- 2026-11-23 - P3-07 complete: the `msi` adapter
  (`crates/devkit-install/src/msi.rs`; OLE container magic detection, read-only
  `msi.dll` Property-table read of the ProductCode, fixed `msiexec` install and
  `/x` uninstall tables, System32 path resolution, success codes 0/3010 and
  1605 fallback). The pipeline generalizes the `exe` receipt part to a `vendor`
  part (technology + exit code + optional product code), runs the `msiexec /x`
  undo on failed/cancelled installs and on receipt-driven uninstall, and
  reports msi `INVALID_ARGUMENT` off Windows. 28 devkit-install tests (incl. a
  real msi.dll round-trip) green; fmt/clippy clean. Cross-platform CI fixes:
  the stale `non_supported_installer_kinds` test uses a later-phase kind
  (`dmg`); `shims_dir_entry` is lexical so macOS `/var`→`/private/var`
  canonicalization cannot break activation idempotence; generated Dart comments
  refreshed to CI's toolchain output (codegen-drift clean). This completes
  Phase 3. Next: Phase 4 (profiles and project environments).
