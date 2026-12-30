# Development setup

Prerequisites: Flutter 3.47.8 (pinned in ADR 0005), Rust stable, Python 3.12+.

## Run the checks locally

```powershell
# Flutter app
cd apps/desktop
flutter pub get
flutter analyze
dart format --output=none --set-exit-if-changed lib test
flutter test

# Rust engine (format, lint, all tests)
cd crates
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace --all-targets

# Catalog API service
cd services/catalog-api
python -m pip install -r requirements.txt
python manage.py check
python manage.py test

# JSON schemas and examples
python scripts/validate_schemas.py
```

Codegen drift check (must match the pinned `flutter_rust_bridge_codegen@2.13.0`):

```powershell
flutter_rust_bridge_codegen generate
git diff --exit-code
```

## Live verification examples

These are **maintainer-only** — they download real vendor artifacts over HTTPS and
are never part of `cargo test`:

```powershell
# Real Python 3.12.8 install -> SHA-256 -> extract -> receipt -> uninstall
$env:DEVKIT_REAL_ARTIFACT='1'
cargo run -p devkit-jobs --example real_install

# Live official-provider catalog (versions from Flutter, Dart, Python, ...)
cargo run -p devkit_bridge --example official_catalog

# Real Flutter Windows SDK install (~1.87 GB)
$env:DEVKIT_REAL_ARTIFACT='1'
cargo run -p devkit-jobs --example flutter_live_install
```

## Conventions and further reading

- Formatting is enforced by `.editorconfig`, `dart format`, `cargo fmt`, and CI.
- Architecture contract: [HANDOFF.md](HANDOFF.md), UI/UX spec: [DESIGN.md](DESIGN.md),
  roadmap: [PLAN.md](PLAN.md), security model: [security/security-model.md](security/security-model.md).
- Release packaging and CI: `.github/workflows/ci.yml` and `.github/workflows/release.yml`.
