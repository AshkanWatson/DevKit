# DevKit — Development Plan

> **Purpose:** roadmap and phase sequencing. HANDOFF.md remains the architecture contract; this file tracks what is built when.
> **Status conventions:** `[ ]` not started · `[~]` in progress · `[x]` completed · `[!]` blocked. Details in `tasks/TODO.md` and `tasks/BACKLOG.md`.

## Phase 0 — Architecture and engineering foundation

Goal: everything needed to implement safely — contracts, schemas, security model, testing strategy, CI, and scaffolded projects. **No real installation logic.**

| ID | Task | Priority | Depends on | Status |
|---|---|---|---|---|
| P0-01 | Repository structure + project scaffolds | High | — | [x] |
| P0-02 | Architecture validation and ADRs | High | P0-01 | [x] |
| P0-03 | Package manifest schema + examples | High | P0-01 | [x] |
| P0-04 | Developer Profile schema + examples | High | P0-01 | [x] |
| P0-05 | Installation architecture (adapters, lifecycle) | High | P0-02 | [x] |
| P0-06 | Version management contract | High | P0-02 | [x] |
| P0-07 | SQLite design + migration strategy | High | P0-02 | [x] |
| P0-08 | Backend API contract | High | P0-02 | [x] |
| P0-09 | Flutter–Rust FFI contract | High | P0-02 | [x] |
| P0-10 | Security foundation | High | P0-02 | [x] |
| P0-11 | Testing strategy | High | P0-02 | [x] |
| P0-12 | CI foundation | High | P0-01 | [x] |
| P0-13 | Documentation synchronization | High | all above | [x] |
| P0-14 | TODO organization (tasks/, phase docs) | High | all above | [x] |
| P0-15 | License decision (MIT selected 2026-12-30 for SignPath OSS signing) | High | — | [x] |

Acceptance criteria for Phase 0 completion are listed in `docs/phases/PHASE_0.md`.

## Phase 1 — Desktop shell and local simulation

Goal: a runnable Flutter desktop app over the Rust bridge with a local fixture catalog and simulated installation jobs. **No real downloads or installers.**

| ID | Task | Priority | Depends on |
|---|---|---|---|
| P1-01 | Flutter shell with all screens (DESIGN.md §11 scope) | High | Phase 0 |
| P1-02 | Rust bridge crate + generated bindings (FRB v2, ADR 0002) | High | Phase 0 |
| P1-03 | Manifest loader/validator (Rust, schema-conformant) | High | P1-02 |
| P1-04 | Local fixture catalog + catalog cache (SQLite) | High | P1-02, P0-07 |
| P1-05 | Simulated job manager (real state machine, fake work) | High | P0-05, P0-09 |
| P1-06 | Explore / package details / profiles / installed / downloads screens | High | P1-01, P1-04 |
| P1-07 | Settings shell + diagnostics stub | Medium | P1-01 |
| P1-08 | Fake repository conforming to the domain contract (DESIGN.md §11) | High | P1-05 |

Details: `docs/phases/PHASE_1.md`.

## Phase 2 — Remote catalog

Django API + PostgreSQL, publication workflow, client cache and offline browsing. Implements `docs/api/catalog-api.md`.

**Status: complete (2026-11-14).** P2-01 data model, P2-02 publication workflow, P2-03 public read API, P2-05 PostgreSQL configuration (backend, 18 Django tests), and P2-04 client cache + offline browsing (`crates/devkit-catalog/src/remote.rs`: ETag revalidation, offline fallback, HTTPS-only injectable transport; 9 remote-catalog tests, 68 workspace tests). Production deployment of the API is not part of this phase (see PHASE_2.md). Details: `docs/phases/PHASE_2.md`.

## Phase 3 — Managed installation

Download/verify engine, archive adapter, exact-version side-by-side registry, activation and rollback. Implements `docs/architecture/installation-lifecycle.md` and the security model.

**Status: complete (2026-11-23).** Task breakdown: `docs/phases/PHASE_3.md` (P3-01…P3-07 — download/verify, archive adapter, install pipeline + receipts, activation/consent, bridge integration, exe adapter, msi adapter).

## Phase 4 — Profiles and project environments

**Status: complete (2026-11-26).** Task breakdown: `docs/phases/PHASE_4.md` (P4-01…P4-05 — profile resolution, bridge boundary, apply end-to-end, editable profiles, project pinning).

## Phase 5 — Release hardening

**Status: complete (2026-11-30; P5-01…P5-10 — see the completion report in `docs/phases/PHASE_5.md`).** Task breakdown: `docs/phases/PHASE_5.md` (P5-01…P5-10). ADR 0008–0012 accepted (redirects, provider registry, per-OS activation PATH, pause/resume, secrets-gated signing). P5-04 signing plumbing, P5-05 recovery and P5-10 Downloads overhaul complete. Gated on a real tagged CI run: native clean-machine validation and an actually signed/notarized release. Three-platform Flutter live install (~7.7 GB) and further providers are post-Phase-5 product work, not phase scope. New workspace crate `devkit-sources`; live provider version listing in the UI and Django `sync_official_sources`; `.tar.xz` extraction for Flutter Linux. Release: `.github/workflows/release.yml`, HANDOFF.md §16.

## Sequencing rules

1. Phases are executed in order; no phase is skipped.
2. A phase is complete only when its phase document's acceptance criteria are verified (tests run, docs updated, TODO updated).
3. Cross-cutting contract changes (schemas, FFI, API) may be proposed mid-phase but must update the contract documents and tests in the same change.
