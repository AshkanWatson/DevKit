# Phase 2 — Remote Catalog

> **Goal:** Django REST catalog API on PostgreSQL with a publication workflow, public unauthenticated reads, pagination/caching per `docs/api/catalog-api.md`, and client-side caching when the Phase 1 bridge exists.
> **Scope note:** started by explicit user direction while Phase 1 shell tasks remained open (see `tasks/TODO.md`). P2-04 (client cache/offline browsing) landed 2026-11-14 after the Phase 1 bridge and SQLite cache repositories existed.

## Task list

### P2-01: Catalog data model — [x]
- **Priority:** High · **Depends on:** Phase 0 contracts
- `Package`, `PackageVersion`, `Artifact`, `Profile`, `ProfilePackage` mirroring `schemas/package.schema.json` and `schemas/profile.schema.json`; publication state (`is_published`, `published_at`); platform membership table for DB-agnostic filtering.
- **Verified:** migration `0001_initial` applies; unique constraints (`unique_package_version`, `unique_artifact_target`, `unique_profile_package`); model choices enforced.

### P2-02: Publication workflow — [x]
- **Priority:** High · **Depends on:** P2-01
- Validation gate before publish (HTTPS URLs, SHA-256 format, ≥1 artifact, dependency-policy correctness) + publish/unpublish admin actions.
- **Verified (tests):** HTTP URL, bad checksum, and artifact-less packages cannot be published; unpublish hides records.

### P2-03: Public read API — [x]
- **Priority:** High · **Depends on:** P2-01
- Endpoints per `docs/api/catalog-api.md`: packages (summaries/manifests/versions/raw manifest), profiles, categories, health; `q`/`category`/`platform` filters; stable pagination envelope (page cap 100); ETag/`If-None-Match` + `Cache-Control`; error envelope with `X-Request-Id`.
- **Verified (tests, 18 total):** pagination shape, filtering, 404 envelope, 304 handling, unpublished invisibility.

### P2-04: Client cache and offline browsing — [x]
- **Priority:** High · **Depends on:** P2-03 **and the Phase 1 bridge (P1-02/P1-04)**
- Rust catalog client + `catalog_cache` SQLite table (`docs/architecture/local-database.md`), ETag revalidation, offline reads from cache.
- **Acceptance criteria:** cached browsing works with the network down; ETag round-trip avoids re-downloading unchanged catalogs.
- **Verified (2026-11-14):** `crates/devkit-catalog/src/remote.rs` — `RemoteCatalog` wraps the P1-04 offline cache (browsing reads always come from SQLite, never the network) and revalidates it against the public API. Transport is injectable (`CatalogHttp` trait, `Send` futures); production transport `ReqwestCatalogHttp` (reqwest + rustls per ADR 0002) with the HTTPS-only policy enforced at the client level (security-model.md §1) — non-HTTPS base URLs are rejected, and local API development is exercised through the injected transport in tests, never by relaxing the check. Sync behavior: every GET carries `If-None-Match` when a validator exists; `304` responses replay the cached payload and change nothing (no re-download); `200` payloads are stored in `catalog_cache` (URL-keyed, with validator) and parsed into the structured `packages`/`package_versions`/`profiles` tables; list endpoints are followed through `next` links (page cap 50) and only a *complete* list fetch drives reconciliation (packages/profiles missing from the remote list are dropped as unpublished); network failures degrade per-endpoint to cache-only browsing and never fail a sync, while a malformed API payload fails it (contract violation). Bridge ops (`search_catalog`/`get_package_details`) stay wired to the P1-08 mapping — the Dart-side swap to the FFI repositories remains the deferred P1-08 final proof. Tests: `crates/devkit-catalog/tests/remote_catalog.rs` (9 tests, all over an in-memory fake transport — no sockets, per testing-strategy): first-sync cache population, second-sync ETag revalidation with zero bodies re-downloaded, cached browsing with the network down (including an empty cache), changed-catalog reconciliation + unpublished-package removal, `next`-link pagination, non-HTTPS rejection, 4xx keeping stale data, and fixture-seeded database reconciliation. Checks: `cargo fmt --all` clean, `cargo clippy --workspace --all-targets` 0 warnings, `cargo test --workspace` 68 passed.

### P2-05: PostgreSQL deployment configuration — [x]
- **Priority:** Medium · **Depends on:** P2-03
- Env-driven DB settings (`DEVKIT_DB=postgres` + `POSTGRES_*`), `psycopg[binary]` dependency, env-driven `DEBUG`/`ALLOWED_HOSTS`.
- **Verified:** `manage.py check` passes under both SQLite default and `DEVKIT_DB=postgres`; 18 tests green.

## Out of scope

- Real artifact downloads or publication of vendor binaries through the API (non-goal, HANDOFF.md §1).
- Catalog maintainer UI beyond Django admin; richer tooling is backlog.
- Production deployment of the API service (hosting, TLS termination, domain) — deployment configuration is in place (P2-05), but operating a public instance is release-operations work tracked outside this phase.

## Definition of done for Phase 2

1. Public read API matches `docs/api/catalog-api.md` (endpoints, pagination envelope, ETag/304, error envelope) with tests. — Done (P2-03, 18 Django tests).
2. Publication workflow gates publishing and hides unpublished records. — Done (P2-02).
3. Client browses offline after a successful sync; ETag round-trip avoids re-downloading unchanged catalogs. — Done (P2-04; `crates/devkit-catalog/tests/remote_catalog.rs`, 9 tests over an in-memory transport — no network access in tests per `docs/testing/testing-strategy.md`).
4. Engine-side checks green. — Done (2026-11-14): `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace --all-targets` (68 passed); Django `manage.py check` + `test` (18 OK) re-verified the same day.
5. Contracts updated in the same change as code. — Done (`docs/api/catalog-api.md` status + client-behavior note; `docs/architecture/local-database.md` §2 `catalog_cache` is the implemented table; no schema or FFI contract changes were required).

## Closure note (2026-11-14)

All five tasks `[x]`. The Phase 1 UI still consumes the fake repositories by design — binding the Dart providers to the FFI catalog surface (`search_catalog`, `get_package_details` over the P2-04 cache) is the deferred P1-08 final proof and belongs to the Dart-side integration work that continues into Phase 3.
