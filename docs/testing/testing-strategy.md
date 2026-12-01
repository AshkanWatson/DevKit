# Testing strategy

> **Status:** Phase 0. Establishes the strategy and CI wiring; suites grow with each phase. Tests must run independently in CI (no cross-job ordering).

## 1. Principles

1. **Never touch the network or vendor servers in automated tests.** All download/install behavior is tested with local fixture HTTP servers, fixture files, and mocked adapters (HANDOFF.md §15).
2. **Tests live next to the layer they verify:** unit tests in each crate/package, contract tests against the documents in `docs/` and `schemas/`.
3. **Security-relevant logic always gets explicit tests** (resolver, manifest validation, URL policy, archive safety, state transitions).
4. Tests must be deterministic and fast; timeouts and size limits are asserted, not hoped for.

## 2. Flutter (`apps/desktop/`)

| Level | Scope | Examples |
|---|---|---|
| Widget tests | Navigation, empty/loading/error states, shell responsiveness | `test/widget_test.dart` |
| State tests | Riverpod providers: refresh, cancellation, error mapping | Phase 1+ |
| Golden tests | Only stable, high-value screens (DESIGN.md §4/§7; P5-02) | `test/golden_test.dart` (navigation rail, package card, progress states) with a tolerant comparator in `test/flutter_test_config.dart` |

Commands:

```powershell
cd apps/desktop
flutter analyze          # static analysis (CI: warnings fail)
flutter test             # widget + unit tests
dart format --output=none --set-exit-if-changed lib test   # formatting (CI)
```

Material/Cupertino widgets come from the standalone `package:material_ui` package, not the deprecated in-framework library (ADR 0005). The Flutter SDK version is pinned identically in CI (`flutter-version: 3.47.8`) and must be upgraded deliberately together with local verification.

## 3. Rust (`crates/`)

| Level | Scope | Examples |
|---|---|---|
| Unit tests | Version policies, resolver, manifest validation, URL policy, archive safety, state transitions | `devkit-core` version/error tests |
| Integration tests | Fixture HTTP server + temp directories: download → verify → extract | Phase 3 |
| Property/fuzz tests | Manifest parsing, archive path validation | Phase 3+ |
| Migration tests | Apply each SQLite migration fresh and sequentially | `devkit-registry`, Phase 1+ |

Commands:

```powershell
cd crates
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```

Rules: unit tests never depend on live vendor URLs; integration fixtures are committed under `crates/<crate>/tests/fixtures/`.

**Fixture HTTP servers (sanctioned from P3-01):** download-engine integration tests spin up a local HTTP server bound to an ephemeral loopback port (`127.0.0.1:0`, `tiny_http`) instead of pre-recording fixtures — this is the *only* sanctioned use of plain `http://`. The download URL policy's loopback carve-out (`127.0.0.1` / `::1` / `localhost`, security-model.md §3.1) exists exclusively to make this possible; no test may contact a real vendor host, and manifest validation keeps rejecting `http://` outright.

## 4. Django (`services/catalog-api/`)

| Level | Scope |
|---|---|
| Endpoint tests | Health, contract placeholders, later: pagination, filtering, ETags |
| Publication tests | Unpublished records are not publicly visible (Phase 2) |
| Validation tests | Invalid or unsafe artifact descriptors are rejected (Phase 2) |
| Permission tests | Admin/publication endpoints require authentication and roles (Phase 2) |

Commands:

```powershell
cd services/catalog-api
python manage.py check
python manage.py test
```

CI pins Python and installs exactly `requirements.txt`.

## 5. Contract tests (cross-language)

The JSON Schemas are the inter-language contract; CI validates them:

```powershell
python scripts/validate_schemas.py
```

This checks: every schema parses, every example validates against its schema, and negative fixtures (invalid manifests) fail validation. As implementations land, additional contract tests assert that Rust deserialization accepts exactly the schema-valid examples (Phase 1+) and that Django-serialized records conform to the same schemas (Phase 2).

## 6. Platform testing requirements

- **CI matrix:** Windows, macOS, Linux runners for the Flutter and Rust suites; Django on Ubuntu. Platform-specific code (paths, archive adapters, shims) must be exercised by at least one runner of that platform once implemented.
- **End-to-end (Phase 3+):** clean Windows/macOS/Linux VMs; install exact version, install second version side by side, switch active version, cancel, fail, recover, uninstall, reinstall; offline cache behavior; database upgrade from previous schema; release artifacts start on clean machines (HANDOFF.md §15).
- Windows-first development here means Windows paths/behavior are validated continuously locally; other platforms at minimum via CI.

## 7. CI independence

Each CI job (schemas/docs, Rust, Flutter, Django) checks out, installs its toolchain, and runs its own commands with no ordering dependency; a failure in one fails the run without blocking unrelated suites (`.github/workflows/ci.yml`). All jobs are required checks before merge. The Flutter SDK version is pinned in CI (ADR 0005).

## 8. Release test outputs

On a version tag, the release workflow (`.github/workflows/release.yml`) runs the Windows test suite first and captures its full console output to `DevKit-Windows-test-results.txt`. That file is uploaded as a build artifact and attached to the published GitHub Release (alongside the platform packages), and it is included in the generated `SHA256SUMS.txt`. A test failure fails the release before any build/publish step.
