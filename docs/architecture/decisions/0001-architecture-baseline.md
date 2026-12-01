# ADR 0001: DevKit architecture baseline

- **Status:** Accepted for Phase 0
- **Date:** 2026-11-12

## Context

DevKit needs a cross-platform desktop UI, a secure local installation engine, a remotely maintained catalog, and reliable local version state.

## Decision

- Flutter desktop UI.
- Rust local engine.
- FFI bridge using `flutter_rust_bridge`.
- Hybrid remote catalog plus local cache.
- Django REST Framework and PostgreSQL for catalog service.
- SQLite for local registry and cache.
- Managed installation roots and version activation.
- JSON manifests validated against versioned JSON Schemas.

## Consequences

The UI remains independent from installation internals. Rust owns local lifecycle and security checks. Catalog metadata can be cached for offline browsing. The project must maintain stable schemas and generated bridge contracts.

## Revisit when

A platform constraint, performance issue, security review, or maintainability concern demonstrates that a decision should change. Record the alternative and migration plan in a new ADR.
