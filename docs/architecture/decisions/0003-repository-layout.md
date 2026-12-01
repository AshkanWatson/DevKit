# ADR 0003: Repository layout

- **Status:** Accepted for Phase 0
- **Date:** 2026-11-12

## Context

The Phase 0 task brief proposed `backend/` for the Django service. The repository already committed (README.md repository map, `.github/workflows/ci.yml` and `release.yml`) to `services/catalog-api/`, and its CI conditionally checks that exact path.

## Decision

- **Django catalog service lives at `services/catalog-api/`.** The `backend/` name was never implemented; `services/` also leaves room for future services (e.g. a signing/metadata service) without ambiguity.
- **Rust workspace lives at `crates/`** with a single `devkit-core` crate in Phase 0 (ADR 0002).
- **Flutter app lives at `apps/desktop/`** (HANDOFF.md §8).
- **Schemas, docs, tasks, and workflows live at top level** as `schemas/`, `docs/`, `tasks/`, `.github/workflows/`.

## Consequences

CI, release workflows, and README agree with the physical layout; an agent following either the task brief or the repository cannot diverge silently. Future services follow the `services/<name>/` convention.

## Revisit when

A second backend-style service appears, or the Flutter app gains sibling apps (mobile shell), which would confirm the `apps/` + `services/` split.
