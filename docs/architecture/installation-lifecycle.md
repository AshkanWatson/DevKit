# Installation architecture — installer adapters and lifecycle

> **Status:** Phase 0 contract. The conceptual Rust interface below becomes concrete when the first adapter is implemented (Phase 3); its shape must not change without an ADR.

## 1. Installer adapter interface

Installer adapters are selected by the typed `installer` manifest field (`schemas/package.schema.json`: `archive`, `exe`, `msi`, `dmg`, `pkg`, `appimage`, `external_package_manager`). Each adapter implements a constrained interface; no adapter may execute arbitrary commands from catalog data.

```rust
// Conceptual signature (HANDOFF.md §10). The exact async-trait form follows
// the runtime decision in ADR 0002 (tokio).
trait InstallerAdapter {
    /// Static validation before anything is touched: installer type vs
    /// artifact, platform/arch compatibility, target directory writability.
    fn validate(&self, artifact: &Artifact, target: &InstallTarget) -> Result<()>;

    /// Install a *verified* artifact. Cannot accept an unverified artifact
    /// (the type system enforces it: `VerifiedArtifact` is only produced by
    /// the verification layer after hash/signature checks).
    async fn install(
        &self,
        artifact: &VerifiedArtifact,
        target: &InstallTarget,
        progress: ProgressSink,
        cancel: CancellationToken,
    ) -> Result<InstallReceipt>;

    /// Post-install validation: expected files exist, declared entry points
    /// are present, no files escaped the managed root.
    async fn validate_installation(&self, receipt: &InstallReceipt) -> Result<ValidationReport>;

    /// Undo. Must remove only what the receipt records.
    async fn uninstall(&self, receipt: &InstallReceipt) -> Result<()>;
}
```

Key constraints:

1. `install` takes `VerifiedArtifact`, not `Artifact` — verification is a prerequisite type, not a runtime flag.
2. `ProgressSink` and `CancellationToken` are passed in; adapters emit stage-level progress and must check cancellation at safe boundaries.
3. `InstallReceipt` records everything needed for `validate_installation` and `uninstall` (paths, extracted file list or directory, checksums of produced files where feasible).
4. Adapters never modify global state (PATH, registry, env vars). Activation is a separate, consent-gated step (§4).

## 2. Initial adapters (Phase 3 scope order)

| # | Adapter | Notes |
|---|---|---|
| 1 | `archive` | Managed ZIP/TAR extraction with traversal defense; the safest and first adapter. **Status: implemented (P3-02, 2026-11-14) as `crates/devkit-install`** — zip/tar/tar.gz, entry-path validation (`path::validate_entry_path`), zip central-directory pre-scan + streaming tar limits (bomb defense), all symlinks/hardlinks rejected, quarantine-on-failure, per-file SHA-256 for the receipt. The conceptual `InstallerAdapter` trait below is still async-conceptual; the P3-02 functions are synchronous and will be wrapped by the P3-03 pipeline on the job runner's blocking context. *(P3-03, 2026-11-15: the wrapper is real — `devkit-jobs::pipeline` runs `extract_file` at `EXTRACTING` on the job's worker thread and produces the `InstallReceipt` below; the async-conceptual trait remains the Phase-0 sketch, superseded function-by-function as adapters land.)* |
| 2 | `exe` | Vendor installer executable with an explicit, documented silent-install contract; runs the downloaded installer with fixed, known flags — never catalog-supplied strings. **Status: implemented (P3-06, 2026-11-17) as `crates/devkit-install/src/exe.rs` — the fixed contract table is §2.1 below** |
| 3 | `msi` | Windows MSI via documented silent install (`msiexec` flags). **Status: implemented (P3-07) as `crates/devkit-install/src/msi.rs` — the fixed contract table is §2.2 below** |
| 4 | `dmg` / `pkg` / `appimage` | Platform packaging; required before first macOS/Linux release |
| 5 | `external_package_manager` | Only with explicit user opt-in; clearly labeled as externally owned. See HANDOFF.md §10 |

### 2.1 The `exe` adapter's fixed silent-install contract (P3-06, 2026-11-17)

`crates/devkit-install/src/exe.rs`. The adapter runs the **verified** vendor
installer (SHA-256 checked at `VERIFYING`, security-model.md §4: verify →
extract → install) with flags from a hardcoded table — **never** from
catalog-supplied strings. Two technologies are in the contract table, chosen
because both honor an install-directory flag, which keeps the installation
inside the managed root (`packages/<package-id>/<version>/`):

| Technology | Detection (case-sensitive, in the PE image) | Fixed flags |
|---|---|---|
| Inno Setup | `Inno Setup` or `InnoSetupVersion` (plus the `MZ` header) | `/VERYSILENT /NORESTART /SUPPRESSMSGBOXES /LOG=<staging dir>\install.log /DIR=<final dir>` |
| NSIS | `Nullsoft` | `/S /D=<final dir>` — `/D` must be the **last** argument and is passed unquoted, even when the path contains spaces (NSIS contract; the Windows runner uses `CommandExt::raw_arg` for it) |

Rules:

1. **Detection from the verified bytes, never catalog data.** The adapter
   scans the verified artifact (streaming, 1 MiB chunks with overlap,
   bounded memory) for the case-sensitive markers above; a file that is not
   a PE image or carries no supported marker fails the job with
   `INVALID_ARGUMENT` before anything is executed. WiX Burn and other
   bootstrappers are excluded on purpose: they do not honor an
   install-directory flag, so the installation could escape the managed root.
2. **The command line is built by `build_command` from the table alone**;
   catalog text (name, description, URLs, hashes) has no path into it. A test
   asserts the constructed command line for each supported installer kind and
   that differing catalog strings cannot change it.
3. **Process ownership (cancellation).** The installer runs un-elevated as a
   child process owned by the job: the runner polls the job's cancellation
   token (~100 ms) and kills the process when it fires (§3 rule 3: no process
   is killed unless the job owns it — a vendor installer it started). The
   production runner is injected (`ExeRunner` trait, `ProcessExeRunner`) so
   tests record the command line and simulate installer behavior instead of
   running foreign vendor artifacts.
4. **Exit codes.** Exit code 0 = success; any other code (or none) fails the
   job with `INSTALL_FAILED`. Installers that require elevation are out of
   scope (security-model.md §7 backlog): un-elevated they fail with their own
   exit code, never with a silent privilege prompt.
5. **No staging rename.** The vendor installer writes directly into the final
   directory (it owns its layout), so `INSTALLING` covers this adapter (state
   machine: `VERIFYING → INSTALLING`). The final directory is registered for
   rollback **before** the process starts; an empty result (vendor ignored the
   install-directory flag) fails `validate_installation` ("receipt records no
   files") and rolls back. The receipt is built by walking the final
   directory (per-file SHA-256); it carries a `vendor` part (technology +
   exit code; named `exe` at P3-06 time, generalized in P3-07 — see §2.2)
   and no `archive` part (local-database.md §2, receipt v2).
6. **Inno only: `/LOG` into the staging directory** — deleted on rollback,
   not kept on success (the installer's log is not a managed artifact).

### 2.2 The `msi` adapter's fixed silent-install contract (P3-07)

`crates/devkit-install/src/msi.rs`. Like the `exe` adapter, the MSI adapter
runs the **verified** artifact with flags from a hardcoded table — never from
catalog-supplied text — and the production runner is the same injected
`ExeRunner` trait (`ProcessExeRunner`), so tests record the constructed command
line and never execute `msiexec`. The fixed contract table is the **only**
place these flags are produced:

| Step | Fixed command |
|---|---|
| Install | `msiexec /i <verified msi> /qn /norestart INSTALLDIR=<final dir>` |
| Uninstall / rollback undo | `msiexec /x <ProductCode> /qn /norestart` |

Rules:

1. **Container check from the verified bytes.** A file without the OLE
   compound-document magic (first 8 bytes `D0 CF 11 E0 A1 B1 1A E1`) is not
   an MSI and fails with `INVALID_ARGUMENT` before anything is executed or
   opened. A PE installer (`MZ`) is not an MSI container.
2. **ProductCode read read-only from the verified package.** MSI packages
   register with Windows Installer, so deleting the directory alone would
   leave a ghost Add/Remove-Programs entry and break reinstall. The adapter
   opens the verified file as a **read-only database** (`MsiOpenDatabase` with
   `MSIDBOPEN_READONLY` via `msi.dll` FFI — this never executes anything) and
   reads the `ProductCode` property from its Property table. A package with no
   `ProductCode` is refused (`INVALID_ARGUMENT`) and never run.
3. **Receipt v2 vendor part.** The receipt carries a `vendor` part with
   `technology: "msi"`, the installer's `exit_code`, and the `product_code`.
   This drives both the rollback undo and the receipt-driven uninstall.
4. **Rollback undo and uninstall run `msiexec /x {ProductCode}`.** A
   failed/cancelled install may have registered the product before failing;
   `Finish::failed/cancelled` runs a best-effort `msiexec /x` with a fresh,
   non-cancellable token before recording terminal events, so no ghost
   registration remains. Receipt-driven `uninstall_version` runs the same
   `/x` command first: exit 0/3010 continues to directory removal, 1605
   ("product not registered") falls through to directory removal only, any
   other code fails the uninstall (the row's status is restored). The vendor
   runner is injected so tests never run `msiexec`.
5. **Exit codes.** Exit code 0 = success; 3010 = success with a recommended
   reboot (the `/norestart` flag suppresses the reboot; the files are
   installed). Any other code fails the job with `INSTALL_FAILED`.
   Elevation-requiring (per-machine) MSIs fail un-elevated with their own exit
   code (security-model.md §7), never with a silent privilege prompt.
6. **`msiexec` from System32, never PATH.** The program is resolved from the
   absolute `SystemRoot\System32\msiexec.exe` path (security-model.md §6), so
   PATH cannot shadow it with a foreign executable.

## 3. Installation lifecycle and state machine

State machine (HANDOFF.md §11):

```text
QUEUED
  -> RESOLVING      (version + dependency resolution; plan finalized)
  -> PREPARING      (staging directory, disk space check)
  -> DOWNLOADING    (artifact bytes, size limits, timeouts)
  -> VERIFYING      (SHA-256 always; signature when available)
  -> EXTRACTING     (archive adapter) / INSTALLING (installer adapters)
  -> CONFIGURING    (receipt writing, adapter-specific steps; no global state)
  -> VALIDATING     (validate_installation)
  -> COMPLETED
```

Terminal and control states:

| State | Meaning | Allowed transitions |
|---|---|---|
| `FAILED` | Unrecoverable error at any stage | `ROLLED_BACK` (automatic rollback where safe) |
| `CANCELLED` | User cancellation honored at a safe boundary | `ROLLED_BACK` |
| `PAUSED` | Only where safe resume is supported (download stage) | `DOWNLOADING` |
| `ROLLING_BACK` | Removing partial artifacts after failure/cancel | `ROLLED_BACK` |
| `ROLLED_BACK` | Managed root restored to pre-install state | terminal |

### Transition rules

1. **Every transition emits a structured event**: timestamp, job ID, sequence number, package ID, version, stage, optional progress fraction, safe user-facing message, optional error code (docs/ffi/bridge-contract.md).
2. **Failure at any stage triggers rollback review.** Stages `PREPARING`..`CONFIGURING` leave partial state in a staging directory; rollback deletes the staging directory. After `VALIDATING` succeeds, the receipt is written and the installation becomes permanent until explicit uninstall.
3. **Cancellation is cooperative.** Jobs poll the token at stage boundaries; a download in flight stops at the next chunk. No process is killed unless the job owns it (a vendor installer it started).
4. **Jobs persist in SQLite** (`installation_jobs`, `installation_events`) and are independent of any Flutter widget lifecycle. A job started before a screen closes keeps running; the UI re-attaches via `watch_job_events` (docs/ffi/bridge-contract.md).
5. **Idempotent retry:** a failed/cancelled job can be retried by creating a new job; the old job history remains for diagnosis.

**Concrete pipeline (P3-03, 2026-11-15 — `crates/devkit-jobs/src/pipeline.rs`):**

- `RESOLVING` reads the artifact from the catalog cache via the `InstallSource`
  trait (production `RegistrySource`; tests use fixture sources). An existing
  `installed` receipt row short-circuits into an idempotent full-chain walk with
  "already installed" messages (rule 5's sibling: installing an installed version
  again touches nothing); `installing`/`broken` rows fail with `INSTALL_FAILED`
  (repair = uninstall + reinstall).
- `PREPARING` creates `packages/<package-id>/<version>.staging-<job-id>/` plus a
  sibling `<staging>.artifact.bin` and checks free disk space (declared size +
  max(10 %, 64 KiB), `fs4`).
- `DOWNLOADING` streams through the P3-01 engine with **real byte-count progress
  events** (one event per 5 % of the declared size; fractions computed from actual
  bytes — the no-fake-percentages rule). The engine's own partial file is
  `<artifact>.part`, removed on every failure.
- `VERIFYING` reports the engine's real SHA-256 + size. Then the pipeline
  branches on the installer kind: `EXTRACTING` runs the P3-02 archive adapter
  into the staging directory (indeterminate progress — the adapter has no
  per-entry callback; counts arrive in the completion event), while `exe`
  (P3-06) and `msi` (P3-07) artifacts — Windows only — go to `INSTALLING`:
  technology/container detection from the verified bytes + the fixed silent
  flags of §2.1/§2.2, with the vendor installer process owned by the job
  (killed on cancellation). A non-Windows build refuses `exe` at `RESOLVING`
  with `UNSUPPORTED_PLATFORM` (and `msi` with `INVALID_ARGUMENT`, since
  `msiexec` is Windows-only); installer kinds with no adapter yet (`dmg`,
  `pkg`, `appimage`, `external_package_manager`) are refused with
  `INVALID_ARGUMENT`.
- `CONFIGURING` deletes the staged artifact, renames the staging directory to
  `packages/<package-id>/<version>/` (archive; atomic, never overwrites an
  existing version directory — the vendor branch removes the staging debris
  instead, the vendor having written the final directory directly) and writes
  the `InstallReceipt` row with status `installing` (receipt v2: `archive`
  optional, `vendor` part for exe/msi installers — the msi part carries the
  ProductCode used by rollback and uninstall).
- `VALIDATING` runs `validate_installation` (below); `COMPLETED` flips the row to
  `installed`. A cancellation request arriving after validation completes the
  registration first, then reports the job as already finished (bridge contract §
  Cancellation semantics).
- **Rollback implementation:** filesystem cleanup (staging directory, artifact
  file, `.part` file, final directory once renamed) and unvalidated-receipt
  deletion happen **before** the `FAILED`/`CANCELLED` → `ROLLING_BACK` →
  `ROLLED_BACK` events are recorded, so the recorded terminal state is true.
  For an `msi` install (P3-07) the vendor undo also runs here: a best-effort
  `msiexec /x {ProductCode} /qn /norestart` with a fresh, non-cancellable token
  removes any Windows Installer registration the failed install left behind
  (§2.2 rule 4); the undo's own failure never masks the original error. A
  crashed job's leftovers are removed by orphan recovery
  (`JobManager::open_with` → `cleanup_abandoned`: staging data + any
  `installing`-status row).

## 4. Registration and activation

1. **Registration:** a validated installation is recorded in `installed_versions` with the receipt; this makes it visible in the Installed screen and uninstallable. *(Implemented in P3-03: the row is written at `CONFIGURING` with status `installing` **before** validation, and flipped to `installed` after `VALIDATING` succeeds — so a validation failure rolls back the row too and the registry stays pre-install clean, per §5.)*
2. **Activation** (`set_active_version`) is *separate* from installation:
   - Records the active version mapping (`active_versions`).
   - Applies DevKit-managed shims or environment launch configuration.
   - Any PATH or environment change requires explicit user consent, showing exactly what will change before it is applied (DESIGN.md §8, HANDOFF.md §6).
   - Activation is reversible: the previous active version is kept so a failed activation can be reverted.
   - *(Implemented in P3-04 — `crates/devkit-jobs/src/environment.rs`, ADR 0007: `plan_activation` (pure read, produces the consent dialog's shim/PATH/previous-version facts) and `activate` (mapping → atomic shim rewrite → user-PATH append only when the plan says so; refuses without `ActivationConsent::Granted` with `PERMISSION_REQUIRED` and writes nothing; any failure restores the previous mapping and shim bytes before returning). The install pipeline itself still never touches global state — `uninstall_version` only cleans up dangling shims when it clears the active mapping. Non-Windows builds report `PathChange::Unavailable` and activate without PATH integration (Windows-first scope, ADR 0004).)*

## 5. Failure handling summary

| Failure | Handling |
|---|---|
| Network error during download | Job `FAILED` with `NETWORK_ERROR`; user can retry (new job); partial download is discarded unless resume is supported |
| Checksum mismatch | `FAILED` with `INTEGRITY_CHECK_FAILED`; artifact discarded; never extracted or executed |
| Signature invalid/unavailable | Signature missing is allowed with a visible warning; signature *invalid* is `FAILED` |
| Disk full | `FAILED` at `PREPARING`/`DOWNLOADING` with actionable message |
| Adapter validation failed | `FAILED` at `EXTRACTING`/`INSTALLING`; staging directory removed |
| Post-install validation failed | `FAILED` at `VALIDATING`; installation is NOT registered; staging cleaned |
| Extraction safety violation (traversal, symlink escape, zip bomb) | `FAILED` with `INTEGRITY_CHECK_FAILED`; artifact quarantined or deleted |

## 6. Related documents

- Download/verification policy: `docs/security/security-model.md`
- Job events and error codes: `docs/ffi/bridge-contract.md`
- Local persistence of jobs and receipts: `docs/architecture/local-database.md`
