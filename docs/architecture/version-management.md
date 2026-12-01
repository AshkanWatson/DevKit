# Version management architecture

> **Status:** Phase 0 contract. Implements HANDOFF.md §5 ("Version selection") and the product requirement of exact, side-by-side version management.

## 1. Version policies

Four policies are supported, matching `schemas/package.schema.json` (`default_version_policy`) and `schemas/profile.schema.json` (`version_policy`):

| Policy | Semantics | Persisted pin |
|---|---|---|
| `exact` | Install precisely the requested version. **Never silently resolves to a different version**; if the requested version is not available for the platform, the plan fails with `VERSION_NOT_FOUND` | Exact version string |
| `stable` | Newest release on the `stable` channel that is not a prerelease | Policy + resolved version at install time |
| `latest` | Newest release allowed by the package policy; prereleases only when explicitly requested | Policy + resolved version |
| `channel` | Newest release within a named channel (`stable`, `beta`, `dev`, `nightly`, or package-specific) | Channel + resolved version |

Reference implementation with unit tests: `crates/devkit-core/src/version.rs`.

### Persistence rule

Both the **requested policy** and the **resolved concrete version** are stored at install time. Consequences:

- An `exact` pin is never upgraded silently. Re-resolution of `stable`/`latest`/`channel` happens only through explicit user action ("update", "re-resolve") or a future project-level refresh — never as a side effect of another install.
- The resolved version determines the on-disk directory; the policy explains *why* that version was chosen.

## 2. Side-by-side installation

Installed versions live under the managed root, one directory per concrete version (HANDOFF.md §6):

```text
packages/<package-id>/<version>/
```

Rules:

1. **Never overwrite an existing version directory.** If the target version already exists and is healthy, the install job completes as "already installed" (idempotent). If it exists but is corrupt (validation fails), the user is asked to repair (uninstall + reinstall) — not silently overwritten. *(P3-03: implemented — the pipeline refuses the rename if the target directory exists, and an existing `installed` receipt row short-circuits into an idempotent full-chain walk that touches nothing.)*
2. **Staging and atomic activation:** installation first writes to `packages/<package-id>/<version>.staging-<job-id>/`, then renames to the final directory on success. Rename-on-same-volume is atomic on all supported platforms (ADR 0004). A crashed or cancelled job leaves only a staging directory, which the next job or a maintenance pass removes. *(P3-03: implemented — staging directory plus a sibling `<staging>.artifact.bin` for the download; orphan recovery (`JobManager::open_with` → `pipeline::cleanup_abandoned`) is the maintenance pass, removing staging data, the artifact/`.part` files, and any `installing`-status receipt row a dead job left.)*
3. **Independent lifetimes:** each version can be installed, activated, and uninstalled independently. Uninstalling the active version requires confirmation and clears the active mapping (or asks which remaining version should become active, if any). *(P3-03: `uninstall_version` removes exactly one version — receipt-checked directory + row — and clears the active mapping when it points at that version; the confirmation dialog for an active version is the UI's job (DESIGN.md §8) and arrives with P3-04/P3-05.)*

## 3. Global active-version switching

- One **active version per package** is recorded locally (`active_versions` table, `docs/architecture/local-database.md`).
- Activation applies DevKit-managed **shims** (preferred) or explicit environment launch configuration. DevKit never silently rewrites global PATH (HANDOFF.md non-goals). *(P3-04: implemented — ADR 0007. `plan_activation`/`activate` in `crates/devkit-jobs/src/environment.rs`.)*
  - Shims are `.cmd` launchers at `<managed-root>/shims/<entry-point-stem>.cmd` forwarding `"%*"` to the activated version's absolute executable — no elevation, no copied binaries, no symlinks. Name collisions resolve last-activation-wins (the shim is derived state of the active mapping); uninstalling the version a shim points at removes the shim.
  - PATH integration appends the shims directory to the **user PATH only** (`HKCU\Environment\Path`, raw `REG_EXPAND_SZ` write preserving `%VAR%`, idempotent, `WM_SETTINGCHANGE` broadcast). The system PATH is never touched.
- Before applying, the UI shows exactly what will change (which shims, which PATH entries) and requires consent (DESIGN.md §8, journey C). *(P3-04: the Flutter contract carries `planActivation` + the `showActivationConsent` dialog; the engine refuses to write without `ActivationConsent::Granted` — `PERMISSION_REQUIRED`, nothing modified.)*
- Switching is reversible: the previous active version mapping is retained so a failed activation can be reverted (rollback, HANDOFF.md §6). *(P3-04: previous mapping + previous shim bytes are kept during the operation and restored if any step fails; the plan reports `previous_active_version` for the dialog's revert note.)*
- Activation does not touch system-managed installations. If a package is also installed outside the managed root, the UI states that DevKit only controls its own managed installation. *(P3-04: activation requires a validated `installed` receipt row — `installing`/`broken` rows are refused with `INSTALL_FAILED` (repair = uninstall + reinstall), unknown versions with `VERSION_NOT_FOUND`.)*

## 4. Upgrade behavior

- An "upgrade" is a normal install of a newer version **plus** an explicit user choice about the active version. Installing `3.13.1` while `3.12.7` is active does not switch the active version automatically.
- Update detection ("available updates" in the Home screen) is a catalog comparison against installed versions, introduced with catalog refresh; it is display-only until the user acts.

## 5. Project-level version pinning (Phase 4, P4-05 — implemented)

1. **Manifest:** `devkit.project.json` (`schemas/project.schema.json`) in the
   project root declares package requirements using the same policy vocabulary
   as Developer Profiles. It is a **new schema** — the profile schema is
   unchanged (version-management.md §5 rule 4). `devkit-core::project`
   parses/validates it (stable IDs, unique packages, exact/channel consistency).
2. **Resolution precedence:** project pin > profile policy > global active
   version. Exact project pins always win; an unresolvable pin falls back to a
   selected profile's policy, then the global active version. Implemented by
   the pure `devkit_core::project::resolve_project` engine (unit-tested with
   in-memory releases).
3. **Suggest, never auto-apply:** the `plan_project` bridge op is a pure read
   that returns a reviewable plan (`pins` with source + change flag,
   `unresolved`). Applying a suggested change goes through the same
   consent-gated install/activation ops as global activation (Phase 3) — the
   project feature never changes global state on its own. The Flutter Profiles
   screen exposes a collapsed "Project version pins" preview.
4. **Tests:** schema + positive example + negative fixture via
   `scripts/validate_schemas.py`; core resolution tests; bridge `plan_project`
   tests; Flutter domain/mapping + widget-affordance tests.

## 6. Related documents

- Policy implementation and tests: `crates/devkit-core/src/version.rs`
- Dependency resolution during install: `docs/architecture/installation-lifecycle.md` (RESOLVING stage)
- Storage layout: `docs/architecture/local-database.md`
