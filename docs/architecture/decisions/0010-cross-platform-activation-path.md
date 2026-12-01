# ADR 0010: Consent-gated, cross-platform activation PATH entries

- **Status:** Accepted for Phase 5
- **Date:** 2026-11-28
- **Resolves:** user request 2026-11-28 ("core/Rust should add the path into
  the environment by OS"); extends ADR 0007 without weakening its consent rule.

## Context

ADR 0007 introduced DevKit-managed shims plus a **consent-gated, user-scope**
PATH entry, but scoped real PATH integration to Windows (`HKCU\Environment\Path`).
On macOS/Linux `plan_activation` reports `Unavailable`, so a freshly installed
Flutter SDK cannot be invoked as `flutter`/`dart` without manual setup. Flutter's
official archive puts both tools in `<archive>/flutter/bin/`, so adding only a
generic shim for `flutter` would leave `dart` unreachable.

The user explicitly wants Rust to configure the environment per OS, while also
confirming that activation must remain consent-gated. No architecture change may
be made without an ADR (HANDOFF.md §19).

## Decision

1. **Consent is unchanged.** `plan_activation` remains a pure read that shows
   the exact changes; `activate` refuses with `PERMISSION_REQUIRED` and writes
   nothing unless the user grants consent. No install mutates global state.
2. **Windows keeps the ADR 0007 implementation**: one shims-directory entry in
   `HKCU\Environment\Path`, `REG_EXPAND_SZ` preserved, idempotent, user scope
   only, `WM_SETTINGCHANGE` broadcast.
3. **macOS/Linux gain a real `PathEnvironment`**: a managed, clearly delimited
   block in the user's shell profile (`~/.zshrc` for zsh, `~/.bashrc` for bash,
   `~/.profile` otherwise), containing `export PATH="<entry>:$PATH"` lines.
   Writes are atomic (temp file + rename), idempotent, user-scope only, and
   never use `sudo`. The block can be removed line-by-line on rollback.
4. **Per-OS shims**: Windows keeps `shims/<stem>.cmd`; Unix writes
   `shims/<stem>` as a `#!/bin/sh` launcher with the executable bit set. Both
   launch the exact receipt target under the managed root.
5. **SDK bin directories**: when a receipt's `executable_relative_path` has a
   parent directory named `bin` (Flutter: `flutter/bin/flutter.bat` or
   `flutter/bin/flutter`), `plan_activation` creates one shim per executable
   actually present in that installed `bin` directory (Flutter ships both
   `flutter` and `dart`). The PATH entry stays the single, version-independent
   shims directory — a version-specific bin path would accumulate stale
   entries on every version switch. Files and names come from the verified
   installation, not invented data. Other tools keep the single declared shim.
6. **Reversibility**: the mapping and every shim are restored if any activation
   step fails (existing ADR 0007 rollback, extended to multiple shims and to
   removal of a PATH entry that was just appended).

## Consequences

- After consent, `flutter` and `dart` resolve on all three supported OS families
  from the official SDK's own `bin` directory; shims still cover the declared
  entry point.
- The profile file is modified only inside a DevKit-owned marker block, so the
  user can see and remove it.
- Tests inject a fake `PathEnvironment` and never touch the real registry or a
  real shell profile (testing-strategy.md rule 1).

## Revisit when

- A platform needs a different shell/profile convention, or
- The user asks for system-scope PATH (would require elevation and a new ADR).
