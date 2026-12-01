# ADR 0007: Activation shims and user-PATH integration

- **Status:** Accepted for Phase 3
- **Date:** 2026-11-15
- **Resolves:** version-management.md §3 "activation mechanism" open item; HANDOFF.md §6 "Activation" bullet "Prefer DevKit-managed shims"

## Context

Phase 3 (P3-04) must implement `set_active_version`: switching the active version of an installed package. HANDOFF.md §6 and version-management.md §3 require the mechanism to be reversible, never to overwrite system installations, and to explain PATH changes before applying them (DESIGN.md journey C). Two mechanisms were considered:

1. **Copied executables / symlink farms** in a DevKit bin directory.
2. **Launcher shims**: small files that forward to the version's real executable.

The Windows-first release scope (ADR 0004) constrains what the shim format can be and what PATH integration is realistic.

## Decision

1. **Shims are `.cmd` launcher scripts**, one per package entry point, written under `<managed-root>/shims/` (`shims/<entry-point-stem>.cmd`, HANDOFF.md §6 layout). Content is two lines: `@echo off` and a quoted absolute target with `%*` argument forwarding:
   `@echo off\r\n"<abs packages/<pkg>/<version>/entry.exe>" %*\r\n`
   - No elevation, no copied binaries, no symlinks (no developer-mode dependency), nothing outside DevKit's managed root is written by activation.
   - Name collisions resolve last-activation-wins: the shim is derived state of the active mapping, so the newest activation simply rewrites the file. This is documented UI-visible behavior, not an error.
   - Shims are written atomically (temporary file + rename) and the previous bytes are kept in memory during the operation so a failure can restore them (reversibility, version-management.md §3).
   - Uninstalling the version a shim points at removes the shim (derived-state cleanup, best-effort).
2. **PATH integration is user-scope only**: the shims directory is appended to `HKCU\Environment\Path` when (and only when) it is not already present. The value's `REG_EXPAND_SZ` type is preserved via raw-value writes so `%VAR%` references survive; the write is idempotent (trailing-separator/case-insensitive comparison); and a `WM_SETTINGCHANGE` broadcast notifies running processes. The system PATH (`HKLM`, `HKLM\...\Session Manager\Environment`) is never touched.
3. **PATH access is an injected seam**: the `PathEnvironment` trait (`user_path_entries`, `append_user_path_entry`, `path_integration_supported`) is implemented by `WindowsUserEnvironment` (production, `cfg(windows)`) and `UnsupportedPlatformEnvironment` (non-Windows: activation still works, PATH reports unavailable). Tests inject a recorder — the real registry is never touched in tests (testing-strategy.md rule 3).
4. **Consent gates everything global**: `plan_activation` is a pure read producing the exact dialog content (shim files, the PATH entry that would be appended, the version it reverts to). `activate` refuses with `PERMISSION_REQUIRED` unless the caller passes `ActivationConsent::Granted` — which the UI may only do after the user confirmed the plan (DESIGN.md journey C steps 4–5). Declined consent writes nothing. A failure mid-operation rolls the mapping and shims back to the pre-activation state before returning the error.

Dependencies: `winreg 0.56` (HKCU raw values) and `windows-sys 0.61` (`WM_SETTINGCHANGE` broadcast), target-scoped to `cfg(windows)` in `devkit-jobs`.

## Consequences

- The shims directory gains a permanent place in the managed layout; CI and docs must treat `shims/` as derived state (safe to delete; a later activation rewrites it).
- `.cmd` launchers are Windows-only by nature; a non-Windows shim mechanism (shell scripts / symlinks) is a Phase-5 platform-scope decision, tracked for `devkit-platform`.
- Because PATH writes are user-scope, tools requiring machine-wide visibility need an explicit later ADR; nothing in this design can be escalated silently.
- Tests exercise activation fully offline (fabricated receipt rows + in-memory PATH recorder), keeping the suite free of real-registry and network dependencies.

## Revisit when

- A non-Windows platform ships (revisit shim format + PATH mechanism per OS).
- A package needs multiple entry points with conflicting shim names (currently single `executable_relative_path` per artifact).
- Windows deprecates `WM_SETTINGCHANGE`-based refresh or `REG_EXPAND_SZ` handling changes.
