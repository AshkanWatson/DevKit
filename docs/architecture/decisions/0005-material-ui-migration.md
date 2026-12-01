# ADR 0005: Adopt standalone `material_ui` package and pin the Flutter SDK

- **Status:** Accepted
- **Date:** 2026-11-12

## Context

CI's `flutter analyze` began failing with eight info-level diagnostics: `package:flutter/material.dart` is deprecated in favor of `package:material_ui/material_ui.dart` (deprecated after v3.47.0-0.0.pre). Flutter 3.47 decoupled the Material and Cupertino design libraries from the SDK into standalone pub packages; the in-framework libraries are frozen since 3.44 and formally deprecated in the November 2026 stable release. `flutter analyze` treats info-level diagnostics as fatal, so the deprecation fails CI even though the code compiles.

The failure also exposed **toolchain drift**: CI installed "stable" (latest), while local development used 3.47.8, so CI and local analyzer behavior diverged.

## Decision

1. **Migrate to `package:material_ui`** (`^1.11.0`, published by the verified `flutter.dev` publisher). Migration applied via `dart fix --apply --code=migrate_design_widgets`: every `import 'package:flutter/material.dart'` becomes `import 'package:material_ui/material_ui.dart'`. Class names are unchanged, so no widget code changed.
2. **No `MaterialUiCompatibilityBridge` is needed**: `go_router` 16.3 and `flutter_riverpod` 3 are compatible with the standalone packages (verified by `flutter analyze` + `flutter test` after migration). The bridge is itself deprecated; re-evaluate only if a future dependency still imports the legacy library.
3. **Pin the Flutter SDK version in all workflows** (`flutter-version: 3.47.8`) to the version verified locally. Upgrade deliberately, together with `pubspec.lock` regeneration and a documented re-verification, not as a side effect of a CI cache.
4. **New Material/Cupertino code imports `package:material_ui`** (and `cupertino_ui` if ever needed). Widgets-level code (`package:flutter/widgets.dart`) stays unchanged.

## Consequences

- CI and local analyzer behavior are identical; the deprecation warnings no longer appear.
- Material library updates now arrive via pub dependency bumps (weekly release cadence) instead of Flutter SDK upgrades.
- The Flutter SDK pin means analyzer/compiler behavior is reproducible; upgrade cadence becomes an explicit maintenance task (tracked in `tasks/BACKLOG.md`).
- `pubspec.lock` is committed and must be regenerated deliberately.

## Revisit when

- A dependency that still uses legacy Material types is introduced (then use `MaterialUiCompatibilityBridge` per the migration guide, or replace the dependency).
- Flutter announces removal of the in-framework libraries (no behavior change expected for us; only docs referencing them).
