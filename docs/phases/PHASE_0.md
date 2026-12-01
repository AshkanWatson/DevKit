# Phase 0 — Architecture and Engineering Foundation

> **Goal:** establish everything required for safe implementation: contracts, schemas, security model, testing strategy, CI, and scaffolded projects — with no real installation logic.
> **Status:** Complete (see verification log at the bottom).

## Tasks

### P0-01: Repository structure — [x]
- Directory skeleton: `apps/desktop/`, `crates/`, `services/catalog-api/` (ADR 0003), `schemas/`, `docs/`, `tasks/`, `scripts/`, `.github/workflows/`.
- Flutter app scaffolded (`flutter create`, windows/macos/linux, org `dev.devkit`).
- Rust workspace scaffolded with `devkit-core` (lean start per HANDOFF §7; ADR 0002).
- Django service scaffolded (health endpoint + contract placeholders).
- `.gitignore` (existing, reviewed), `.editorconfig` (new).
- Acceptance: structure matches README map; build artifacts excluded. **Verified:** scaffolds compile/test (see verification log).

### P0-02: Architecture validation — [x]
- ADR 0002: tokio + reqwest (rustls), FRB v2, crate-growth policy.
- ADR 0003: `services/catalog-api/` layout (resolves the `backend/` naming divergence).
- ADR 0004: minimum supported platforms (Windows 10 1809+, macOS 12+, glibc 2.35 Linux; x64+arm64).
- Boundaries confirmed against HANDOFF.md §3: Flutter = presentation; Rust = installation authority; Django = catalog publication; SQLite = local source of truth.
- Acceptance: no silent deviation from HANDOFF; open decisions resolved or tracked.

### P0-03: Package manifest schema — [x]
- `schemas/package.schema.json`: required `license_expression`, `maintainer` (per HANDOFF §5); version-level `dependencies` added; HTTPS-only URLs; SHA-256 format enforced.
- Examples: `python-package.example.json`, `flutter-package.example.json` (multi-platform, archive + exe artifacts).
- Negative fixtures: `invalid/package-bad-checksum.json`.
- Acceptance: `python scripts/validate_schemas.py` passes (schemas + positive + negative).

### P0-04: Developer Profile schema — [x]
- `schemas/profile.schema.json`: typed platform enum, package-ID pattern, exact⇒version / channel⇒channel conditional requirements.
- Examples: `flutter-developer-profile.example.json`, `python-developer-profile.example.json` (demonstrating stable/exact/latest/channel policies).
- Negative fixture: `invalid/profile-exact-without-version.json`.

### P0-05: Installation architecture — [x]
- `docs/architecture/installation-lifecycle.md`: typed adapter interface (`VerifiedArtifact` type-enforces pre-verification), adapter list, full state machine with transition rules, failure-handling table, registration/activation split.

### P0-06: Version management — [x]
- `docs/architecture/version-management.md`: policies (exact/stable/latest/channel), persistence rule (policy + resolved version), side-by-side behavior with staging + atomic rename, activation, upgrade behavior, project-pinning outlook.
- Reference implementation with unit tests: `crates/devkit-core/src/version.rs`.

### P0-07: SQLite design — [x]
- `docs/architecture/local-database.md`: schema v1 (packages, versions, installed, active, jobs, events, cache, profiles, settings, migrations), migration strategy (numbered forward-only, WAL, per-migration tests).

### P0-08: Backend API contract — [x]
- `docs/api/catalog-api.md`: endpoints, query conventions, pagination envelope, ETag caching, error envelope + codes, no-auth public reads + rate limiting, versioning rules. Scaffold service serves `/health` and 501 `NOT_IMPLEMENTED` placeholders (tested).

### P0-09: Flutter-Rust FFI contract — [x]
- `docs/ffi/bridge-contract.md`: operation table (+profile operations), error model (codes shared with `devkit-core`), event model (stages, seq, progress), job independence from widget lifecycle, cancellation semantics.

### P0-10: Security foundation — [x]
- `docs/security/security-model.md`: trust boundaries, approved sources, URL/redirect validation, checksum+signature order, archive traversal/zip-bomb defense, no-arbitrary-execution, privilege boundaries, release integrity, review checklist.

### P0-11: Testing strategy — [x]
- `docs/testing/testing-strategy.md`: per-layer test levels and commands (Flutter/Rust/Django/contract), platform testing matrix, CI independence. Wired into CI.

### P0-12: CI foundation — [x]
- `ci.yml`: four independent jobs — schemas+examples validation (real jsonschema run), Rust (fmt/clippy/test), Flutter (format/analyze/test), Django (check/test); all conditional on scaffold presence, all required.
- `release.yml`: reviewed — tag-triggered, three platform builds with re-run tests, checksums, publish only after all builds succeed; no release published in Phase 0.

### P0-13: Documentation synchronization — [x]
- README updated (actual structure, scaffold status, verification commands); HANDOFF Phase 0 checklist + open decisions updated; AI_AGENT_PROMPT expanded; `AGENTS.md` created as a pointer (no duplication).

### P0-14: TODO organization — [x]
- `tasks/TODO.md`, `tasks/BACKLOG.md`, this file, `docs/phases/PHASE_1.md`, `PLAN.md`. All tasks carry ID/priority/dependencies/acceptance criteria/status.

## Explicitly out of scope (Phase 0)

- Real downloads, installers, activation, or PATH changes.
- Remote catalog implementation (Phase 2).
- Full screens: Phase 1 (DESIGN.md §11). Phase 0 delivers the design system, app shell, navigation, and placeholders.
- License finalization (P0-15 blocked — legal review).

## Verification log (2026-11-12)

| Check | Command | Result |
|---|---|---|
| Rust tests | `cargo test --workspace` (crates/) | 10 passed |
| Django check | `python manage.py check` | no issues |
| Django tests | `python manage.py test` | 4 passed |
| Flutter analyze | `flutter analyze` | no issues |
| Flutter tests | `flutter test` | 4 passed |
| Schema validation | `python scripts/validate_schemas.py` | all pass (4 positive, 2 negative) |
| Rust format/clippy | `cargo fmt --all -- --check` / `cargo clippy --workspace --all-targets -- -D warnings` | both clean |

## Post-completion fixes

- **2026-11-12 (post-verification):** migrated the Flutter app to the standalone `material_ui` package and pinned the Flutter SDK in CI after the first CI run failed on `flutter analyze` (in-framework Material library deprecation, ADR 0005). Locally re-verified: `flutter analyze` no issues, `flutter test` 4 passed.
- **2026-11-12 (post-verification):** release workflow now runs the Windows test suite with captured output attached to the GitHub Release as `DevKit-Windows-test-results.txt` (docs/testing/testing-strategy.md §8).

## Phase 0 acceptance criteria

1. [x] Repository structure matches the documented map (ADR 0003).
2. [x] All four scaffolds run their checks locally.
3. [x] Contracts (schemas, FFI, API, lifecycle, security, DB) exist, are cross-referenced, and are validated where automatable.
4. [x] CI validates schemas and would run each suite once toolchains are present (conditionals remain only as safety nets).
5. [x] Documentation describes actual state; no planned feature is claimed as implemented.
6. [x] Tasks and backlog organized with explicit statuses; blocked items named with owners.
