# Flutter ↔ Rust Bridge Contract

> **Status:** P3-07 implemented — the real engine surface is live (FRB pinned to 2.13.0 per ADR 0002; generated surface `crates/devkit-bridge/src/api/*` ↔ `apps/desktop/lib/core/bridge/`). Diagnostics were live since P1-02; catalog reads/sync, install jobs, the installed registry, and the activation consent pair landed with P3-05; the `exe` (P3-06) and `msi` (P3-07) adapters (fixed silent-install contracts, Windows only) are both live. Phase 3 is complete; profile ops (Phase 4) are the next gap. Semantics below are binding.

The bridge is a typed domain boundary. It is **not** a generic shell, filesystem, or process execution API. Flutter never bypasses Rust validation; Rust owns all local installation behavior (HANDOFF.md §3, §9).

## Operations

| Operation | Input | Output | Notes |
|---|---|---|---|
| `init_engine` | optional db path, optional managed root | none | One-time, idempotent lifecycle op (P3-05): default paths per HANDOFF.md §6 (`<OS user-local data dir>\DevKit`, db at `<managed-root>\state\devkit.sqlite`); runs migrations + orphan recovery; conflicting re-init → `INVALID_ARGUMENT` |
| `get_engine_paths` | none | managed root, db path | Storage facts for Settings/Storage + diagnostics (P3-05) |
| `get_app_info` | none | app version/build | Diagnostic/About |
| `get_system_info` | none | OS, architecture, capabilities | Used for platform gating (`install_pipeline` capability added in P3-05) |
| `search_catalog` | query?, category? (wire form) | package manifests (full versions/artifacts) | Offline reads over the local SQLite cache only; stable ID ordering (P3-05) |
| `get_package_details` | package ID | package detail or null | Full manifest incl. versions/artifacts (P3-05) |
| `list_catalog_profiles` | none | profiles | Cached locally (P3-05) |
| `list_personal_profiles` | none | profiles | User-created/edited profiles (`origin = 'user'`), ordered by ID (P4-04); catalog profiles are read-only and re-derived on sync |
| `save_personal_profile` | profile manifest JSON | saved profile | P4-04: validates the manifest in Rust (stable ID, unique packages, policy consistency — schemas/profile.schema.json), stores with `origin = 'user'`; catalog re-sync never deletes it. A catalog profile with the same ID is never overwritten (`INVALID_ARGUMENT`) |
| `delete_personal_profile` | profile ID | bool | P4-04: removes only a user-owned profile; returns true when removed, false for unknown or catalog profiles (which can never be deleted via the editor) |
| `plan_project` | project manifest JSON, optional profile ID | reviewable plan (`projectName`, `pins[{packageId, version, source, currentActive, changeNeeded}]`, `unresolved`) | P4-05: pure read that resolves a `devkit.project.json` manifest (validated in Rust) into suggested version changes. Precedence project pin > profile policy > global active; exact pins always win. `source` = `project`/`profile`/`global`. **Never applies anything** — applying uses the consent-gated install/activation ops |
| `resolve_profile` | profile ID | reviewable plan (`profileId`, `packages[{packageId, required, policy, version}]`, `skipped[{packageId, reason}]`) | P4-02: resolves a cached profile's version policies against cached releases (newest-first) into a concrete plan. Pure read, offline-safe. Unknown profile → `PACKAGE_NOT_FOUND`; unresolved required package → `VERSION_NOT_FOUND`/`PACKAGE_NOT_FOUND`; optional failures are skipped with reason `packageUnavailable`/`noMatchingVersion`. Nothing is installed — the plan is for the review step (DESIGN.md journey B) |
| `apply_profile` | profile ID, selected package IDs | apply summary (`profileId`, `jobs[{packageId, version, jobId}]`, `skipped`) | P4-03: from the reviewed plan (re-resolved — versions are engine-authoritative, never UI-supplied), enqueues one real install job per selected package via the same path as `start_install`; required packages are always applied, deselected/unresolvable optionals are in `skipped` (reason `deselected`/…). Returns job IDs to watch for per-package + overall progress; a failed optional job does not block others. Installing does **not** activate a version or change PATH — those remain the consent-gated P3 ops |
| `sync_catalog` | base URL (HTTPS enforced) | sync counters | P2-04 semantics: ETag revalidation, offline degradation (counters, never an error), 4xx keep-cache (P3-05) |
| `start_install` | package ID, version | job ID | Real pipeline: resolves the artifact from the catalog cache (`RegistrySource`), downloads (HTTPS-only + loopback carve-out), verifies SHA-256, extracts, registers the receipt, validates; rollback on any failure (P3-05). The earlier plan-ID design was dropped: the resolution step lives inside the pipeline (the "known adjustment" below is resolved) |
| `cancel_job` | job ID | `accepted` / `alreadyFinished` / `unknownJob` | Cooperative; see event model (P3-05) |
| `get_job` | job ID | job snapshot or null | State + event tail (last 40) + last progress of the current stage (P3-05) |
| `list_jobs` | none | all job snapshots | Active jobs first, then history (P3-05) |
| `get_job_events` | job ID, last seen seq | event list | Persisted replay with `seq > last_seen_seq` — the UI-restart re-attach path (P3-05) |
| `watch_job_events` | job ID, last seen seq, sink | event stream | Replays after `last_seen_seq`, follows to the terminal stage (P3-05) |
| `watch_jobs` | sink | snapshot stream | Full list whenever the store changes; stays alive (new installs appear without re-subscribing); exits when Dart stops listening (P3-05) |
| `list_installed_packages` | none | installed summaries | DevKit-managed rows in settled states (`installed`/`broken`) with the active marker; `installing`/`removing` rows belong to the running job (P3-05) |
| `list_installed_versions` | package ID | version records | Receipt facts: file count, total bytes, entry point (P3-05) |
| `plan_activation_for` | package ID, version | immutable preview plan | Pure read; nothing written. Consent dialog data (P3-05 bridge for the P3-04 engine op) |
| `set_active_version` | package ID, version, consent | activation result | Consent handled in UI before call (P3-04 semantics: the UI first calls the plan operation and shows its output as the consent dialog; the engine call carries the consent flag and refuses with `PERMISSION_REQUIRED` without it, writing nothing. Engine side: `devkit-jobs::environment::{plan_activation, activate}` per ADR 0007) (P3-05 bridge) |
| `remove_managed_version` | package ID, version | removal result (`found`, `files_removed`, `cleared_active`) | Receipt-driven uninstall of exactly one DevKit-managed version; missing version → `found: false` (P3-05 bridge) |

The consent flow pairs two engine functions (bridged as `plan_activation_for` + `set_active_version(consent)`):

- `plan_activation(managed_root, package_id, version, env)` → `ActivationPlan` — pure read: shim files that would be (re)written, the user-PATH change (`AlreadyPresent` / `Append(entry)` / `Unavailable`), and `previous_active_version` for the revert note. Nothing is written.
- `activate(managed_root, conn, package_id, version, consent, env)` → `ActivationOutcome` — applied only with explicit consent; reversible (previous mapping + shim bytes restored on failure).

Additional operations required by the same principles (Phase 4, profile support): `get_profile`, `save_profile`, `apply_profile(plan)` → job ID (`list_catalog_profiles` already exists for reads).

### Phase 1 fake repository mapping (P1-06/P1-08 — resolved in P3-05)

Screens consume only `apps/desktop/lib/core/domain/repository_contracts.dart`; the fakes in `lib/core/data/` simulate these operations without FFI (DESIGN.md §11: screens must not need redesign when the bridge lands). **The P3-05 swap proved the mapping: `lib/core/data/ffi_repositories.dart` implements the same three interfaces over the generated bridge surface and the provider defaults now select them at runtime (fakes remain under `flutter test`).**

| Bridge operation | Dart contract |
|---|---|
| `get_app_info` / `get_system_info` | `appInfoProvider` / `systemInfoProvider` (bridge) |
| `search_catalog`, `get_package_details`, `list_catalog_profiles` | `CatalogRepository.packages/package/profiles` |
| `sync_catalog` | catalog refresh (Settings/diagnostics; auto-sync scheduling arrives later) |
| `start_install` | `JobsRepository.startInstall` (package ID + resolved version; the engine resolves the artifact from the cache — the earlier plan-ID adjustment is dropped) |
| `cancel_job` | `JobsRepository.cancelJob` |
| `get_job` / `list_jobs` / `watch_jobs` | `JobsRepository.jobs` + `JobsRepository.watchJobs` (snapshot stream) |
| `get_job_events` / `watch_job_events` | replay/re-attach path of the same stream (persisted log) |
| `plan_activation_for` + `set_active_version(consent)` | `InstalledRepository.planActivation` + consent dialog, then `InstalledRepository.setActiveVersion` |
| `remove_managed_version` | `InstalledRepository.uninstall` |

The known `start_install` plan-ID adjustment is **resolved**: resolution lives inside the pipeline (`RegistrySource` over the catalog cache), so the bridge op takes package ID + version directly and the screens did not change.

Rules:

- Use typed request/response models for every operation; no raw strings as structured payloads.
- Return structured errors with stable codes (§ Error model). No exceptions escape as strings.
- Do not expose `run_shell(command: String)` or any equivalent unrestricted API. Ever.

## Error model

Stable codes (shared with the Rust model in `crates/devkit-core/src/error.rs`):

- `INVALID_ARGUMENT`
- `PACKAGE_NOT_FOUND`
- `VERSION_NOT_FOUND`
- `UNSUPPORTED_PLATFORM`
- `DEPENDENCY_CONFLICT`
- `NETWORK_ERROR`
- `INTEGRITY_CHECK_FAILED`
- `INSTALL_FAILED`
- `PERMISSION_REQUIRED`
- `CANCELLED`
- `DATABASE_ERROR`

Every error carries:

```json
{
  "code": "INTEGRITY_CHECK_FAILED",
  "message": "The downloaded file did not match the expected checksum.",
  "diagnostic_id": "d-4f9a2c1e"
}
```

- `message` is safe to display and log: no secrets, no credentials, no private URL query parameters.
- `diagnostic_id` is an opaque correlation ID for support/triage.
- Flutter maps codes to user-facing copy; it must not parse `message` for control flow.
- Adding or removing a code is a contract change: update this document, the Rust enum, and the Flutter mapping in the same commit.

### Codes emitted by the real install pipeline (P3-03)

The engine-side producers are live as of P3-03 (`devkit-jobs::pipeline`) and the
FFI surface carrying them since P3-05 (`BridgeError`/`BridgeErrorCode` mirrors
`devkit_core::error::ErrorCode` one-to-one). Mapping used at the job layer:

| Code | Producer |
|---|---|
| `UNSUPPORTED_PLATFORM` | `RESOLVING` - no artifact for the current platform/arch; `exe` artifact on a non-Windows build (P3-06) |
| `PACKAGE_NOT_FOUND` / `VERSION_NOT_FOUND` | `RESOLVING` - artifact source cannot resolve the request |
| `INVALID_ARGUMENT` | `RESOLVING` - installer kind with no adapter yet (`dmg`, `pkg`, `appimage`, `external_package_manager`); `msi` artifact on a non-Windows build (P3-07, `msiexec` is Windows-only); unsafe package id/version path component. `INSTALLING` (exe) - verified installer is not in the fixed contract table (installation-lifecycle.md §2.1); (msi) - verified artifact is not an MSI container or declares no ProductCode (§2.2) |
| `INSTALL_FAILED` | filesystem failures at `PREPARING`..`CONFIGURING`; existing `installing`/`broken` receipt row; post-install validation failure; `INSTALLING` (msi) - failing `msiexec` exit code; uninstall - failing `msiexec /x` (other than 1605) |
| `NETWORK_ERROR` | `DOWNLOADING` — transport failure (URLs never appear in the message) |
| `INTEGRITY_CHECK_FAILED` | `DOWNLOADING`/`VERIFYING` — policy/size/checksum violations; `EXTRACTING` — archive safety violations |
| `DATABASE_ERROR` | registry read/write failures at any stage (rolled back through the normal chain) |
| `CANCELLED` | cooperative cancellation (terminal `CANCELLED` stage carries **no** error code — cancellation is not an error) |
| `PERMISSION_REQUIRED` | activation on a declined consent — `activate` without `ActivationConsent::Granted` refuses and writes nothing (P3-04); elevation-gated adapter work may add producers (P3-06+) |
| `DEPENDENCY_CONFLICT` | not yet produced (dependency resolution, later phase) |

## Event model

Each job event includes:

- `job_id`
- monotonically increasing `seq` (per job, 1-based)
- timestamp (UTC ISO-8601)
- `stage` (`QUEUED`, `RESOLVING`, `PREPARING`, `DOWNLOADING`, `VERIFYING`, `EXTRACTING`, `INSTALLING`, `CONFIGURING`, `VALIDATING`, `COMPLETED`, `FAILED`, `CANCELLED`, `PAUSED`, `ROLLING_BACK`, `ROLLED_BACK` — full machine in docs/architecture/installation-lifecycle.md)
- optional `progress` fraction (0.0–1.0; absent/indeterminate when the installer cannot measure it — the UI must show an indeterminate stage, never a fake percentage, DESIGN.md §8)
- safe `message`
- optional `error_code`

```json
{
  "job_id": "8c1e...",
  "seq": 17,
  "timestamp": "2026-11-12T10:15:30Z",
  "stage": "DOWNLOADING",
  "progress": 0.42,
  "message": "Downloading python-3.12.7-amd64.exe"
}
```

## Job independence from Flutter lifecycle

Installation jobs **must not depend on a Flutter widget being mounted** (DESIGN.md §8, HANDOFF.md §11):

1. Jobs live in the Rust job manager and persist state to SQLite (`installation_jobs`, `installation_events`).
2. Closing a screen, minimizing, or closing/reopening the app window must not cancel or lose a running job.
3. The UI subscribes with `watch_job_events(job_id, last_seen_seq)` and resumes from the persisted event log; missed events are replayed from SQLite.
4. `cancel_job` is the only UI-initiated way to stop a job, and it is cooperative: the job stops at the next safe boundary.

## Cancellation semantics

- `cancel_job` requests cancellation; the result confirms whether the request was accepted, not whether the job has already stopped.
- Terminal states (`COMPLETED`, `FAILED`, `CANCELLED`, `ROLLED_BACK`) reject further cancellation with `INVALID_ARGUMENT`.
- Cancellation during `DOWNLOADING`/`PREPARING` discards staging data; cancellation after `VALIDATING` completes the registration and then reports already-finished. *(P3-03: implemented — the engine checks the shared cancel flag at every chunk, the pipeline at every stage boundary; an error arriving **from** the cancelled download records the `CANCELLED` → `ROLLING_BACK` → `ROLLED_BACK` chain (not `FAILED`), and a request that lands after `VALIDATING` completes registration with a "cancellation arrived after validation" `COMPLETED` event.)*


## P5-10 additions (ADR 0011)

- `pauseJob(jobId) -> PauseJobResult` — accepted only while `state == DOWNLOADING`.
  Acceptance sets a cooperative flag; the engine records a `PAUSED` event with
  the real byte count at the next chunk boundary.
- `resumeJob(jobId) -> PauseJobResult` — accepted only while `state == PAUSED`;
  the engine continues from the preserved `.part` with an HTTP Range request
  and re-seeds SHA-256 over the whole artifact.
- `removeJobRecord(jobId) -> bool` — deletes a terminal job and its events.
  Active jobs are rejected with `INVALID_ARGUMENT`.
- `jobInstallDirectory(jobId) -> String?` — managed-root install directory of
  the job's installed version (for the UI's Open directory action).
- `JobEventDto` now carries `bytesDownloaded` and `sizeBytes` (null outside
  download progress). Speed and ETA are derived in Dart only from two real,
  timestamped byte events; otherwise the UI shows "unavailable".
