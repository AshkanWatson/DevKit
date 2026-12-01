# Phase 4 — Profiles and project environments

> **Goal:** editable Developer Profiles end-to-end, dependency-resolution
> improvements, and project-level version pinning (version-management.md §5),
> with every contract and security rule from `HANDOFF.md` §5/§6 and
> `DESIGN.md` §4 (journey B) honored.
> **Prerequisite:** Phase 3 acceptance criteria met (`docs/phases/PHASE_3.md`,
> complete 2026-11-23).
> **Status note:** opened 2026-11-23 by explicit user direction after Phase 3
> closed. Profiles were already browseable from the catalog cache (P2-04/P3-05)
> with a simulated "apply" in the Flutter UI; this phase makes profile
> application real and adds editing + project pinning.

## Task list

### P4-01: Profile resolution engine — [x] (2026-11-23)
- **Priority:** High · **Depends on:** Phase 3
- **Contract:** `schemas/profile.schema.json`, `docs/architecture/version-management.md`
  §2/§5, HANDOFF.md §5. A profile is an editable list of package requirements —
  never a binary bundle and never a hard-coded platform artifact.
- **Acceptance criteria:** each profile package selection's declarative
  `VersionPolicyName` (+ optional `version`/`channel`) maps to the runtime
  `VersionPolicy` and resolves against available releases into a concrete,
  reviewable plan; required packages that cannot resolve fail with stable
  codes (`PACKAGE_NOT_FOUND`, `VERSION_NOT_FOUND`, `INVALID_ARGUMENT`); optional
  packages that cannot resolve are skipped with a reason, not fatal; tests use
  in-memory releases only (no network/filesystem).
- **Done (2026-11-23):** new pure module `crates/devkit-core/src/profile.rs`
  (no network/fs/process — devkit-core stays capability-free per HANDOFF §7).
  `ProfileReleaseSource` trait injects available releases (newest-first;
  ordering stays the caller's responsibility, matching `version::resolve`);
  `selection_policy` maps all four policy names (a profile `latest` never opts
  into prereleases); `resolve_profile` returns a `ProfileResolution`
  `{ profile_id, packages: Vec<ResolvedPackage>, skipped }`, where each resolved
  package keeps the applied `VersionPolicy` so an exact pin is never silently
  upgraded. Required-unavailable → `PACKAGE_NOT_FOUND`, required-no-match →
  `VERSION_NOT_FOUND`, inconsistent declarative fields → `INVALID_ARGUMENT`;
  optional packages are skipped (`PackageUnavailable` / `NoMatchingVersion`).
  11 unit tests (all four policies, latest/prerelease, skip vs fail paths,
  empty profile). `cargo fmt/clippy -- -D warnings`/tests clean.

### P4-02: Profile resolution at the engine/bridge boundary — [x] (2026-11-23)
- **Priority:** High · **Depends on:** P4-01
- Wire `resolve_profile` to the catalog cache (`devkit-registry::package_cache`
  → `Release`s, newest-first) behind a bridge operation that hands the Flutter
  adapter a reviewable plan; add an engine test that resolves a seeded profile
  into concrete versions with a loopback/cache source only. Contracts:
  `docs/ffi/bridge-contract.md` (new op), installation-lifecycle.md.
- **Done (2026-11-23):** new bridge API module `devkit-bridge/src/api/profiles.rs`
  with `CacheReleaseSource` (loads cached versions per referenced package,
  sorts newest-first by `release_date` then version) implementing the
  `ProfileReleaseSource` trait; `resolve_profile(profile_id)` reads the cached
  profile, resolves it via `devkit_core::profile::resolve_profile`, and returns
  a `ProfileResolutionDto` (resolved packages keep the applied policy wire
  label + concrete version; skipped optionals carry
  `packageUnavailable`/`noMatchingVersion`). Unknown profile →
  `PACKAGE_NOT_FOUND`, unresolved required → stable codes. 4 engine tests seed
  a temp cache (no network/global engine) and assert plan contents, skip vs
  fail, and codes. Generated FRB bindings refreshed (`profiles.dart` +
  frb_generated files); comment drift reconciled to CI's toolchain. Flutter:
  domain `ProfileResolution`/`ResolvedProfilePackage`/`SkippedProfilePackage`,
  `CatalogRepository.resolveProfile`, FFI + fake implementations, and 2 mapper
  tests (45 Flutter tests total). `cargo fmt/clippy/test`, `dart format`,
  `flutter analyze/test` all green.

### P4-03: Apply a profile end-to-end — [x] (2026-11-23)
- **Priority:** High · **Depends on:** P4-02, Phase 3 pipeline
- From a reviewed plan, enqueue real install jobs for the selected packages
  (progress per package + overall), skip optional failures, finish with an
  installed/skipped summary (DESIGN.md journey B steps 6–8). Replace the
  simulated "Apply (simulated)" dialog in `profiles_screen.dart`. Consent and
  PATH rules from Phase 3 still apply; no global state without consent.
- **Done (2026-11-23):** new `apply_profile(profile_id, selected_package_ids)`
  bridge op re-resolves the plan (engine-authoritative versions) and enqueues
  one real install job per selected package through the shared
  `enqueue_real_install` path (factored out of `start_install`). Required
  packages are always applied; deselected/unresolvable optionals appear in
  `skipped` (new `deselected` reason). Pure `plan_profile_jobs` + injectable
  `apply_resolved` helpers are unit-tested (4 tests: required always included,
  optional selection, one-job-per-package, enqueue-failure propagation). The
  Flutter Profiles dialog now resolves the concrete plan, reviews it, calls
  `applyProfile`, and shows a live per-package progress + installed/skipped
  summary dialog watching the job stream (no fake percentages). Installing
  does not activate/change PATH — those stay the consent-gated P3 ops.
  FRB bindings regenerated; 46 Flutter tests (incl. a new apply-flow widget
  test); all gates green.

### P4-04: Editable personal profiles — [x] (2026-11-23)
- **Priority:** Medium · **Depends on:** P4-03
- Local save/edit of profiles (add/remove packages, change policies, required vs
  optional, "save as personal profile") backed by SQLite (versioned schema +
  migration + migration test) and bridge CRUD ops. Profiles remain editable,
  never a locked one-click bundle (DESIGN.md §4).
- **Done (2026-11-23):** the `profiles`/`profile_packages` tables already ship in
  baseline v1 (versioned migration + `migrations.rs` test coverage); no new
  migration was needed. `ProfileCache::list_user`/`remove_user` isolate and guard
  `origin = 'user'` profiles (2 tests). Catalog re-sync now preserves personal
  profiles (`should_remove_on_sync` pure helper + 2 tests) — they are local,
  non-reconstructible data (local-database.md §3.2). Bridge CRUD ops
  `list_personal_profiles`/`save_personal_profile`/`delete_personal_profile`
  validate manifests in Rust (`ProfileManifest::from_json`, `INVALID_ARGUMENT`)
  and never overwrite/delete catalog profiles. Flutter: "Save as personal" on
  each catalog profile card + a "My profiles" section with delete, backed by
  `CatalogRepository` methods (FFI + in-memory fake) and a
  `personalProfilesProvider`; 48 Flutter tests (incl. save/delete widget + repo
  tests, catalog-overwrite guard). FRB bindings regenerated; all gates green.

### P4-05: Project-level version pinning — [x] (2026-11-26)
- **Priority:** Medium · **Depends on:** P4-01
- New `devkit.project.json` schema (introduced, not a breaking change to the
  profile schema), resolution precedence **project pin > profile policy >
  global active** (exact project pins always win), and suggest-never-auto-apply
  environment changes on entering a project with the same consent flow as
  global activation (version-management.md §5). ADR if the resolution contract
  changes.
- **Done (2026-11-26):** no ADR needed — implements the already-documented §5
  contract. New `schemas/project.schema.json` + positive example + invalid
  fixture added to `scripts/validate_schemas.py`. New pure `devkit-core::project`
  (`resolve_project`, 7 unit tests). Bridge `plan_project` read-only op
  (`plan_project_in` + 2 tests) returns a reviewable plan with pin source +
  change flag; never applies anything. Flutter domain models,
  `CatalogRepository.planProject` (FFI + fake), collapsed "Project version
  pins" preview section, 3 new tests (51 Flutter total). All gates green.
  **Phase 4 complete.**

## Out of scope
- Dependency auto-install from package manifests (distribution/dependency
  resolution beyond profile selections) — deferred; the profile resolver is
  the reviewed boundary.
- Profiles as binary bundles or locked one-click flows — explicitly forbidden
  (HANDOFF.md §5, DESIGN.md §4).

## Definition of done for Phase 4
1. Profile resolution is pure and tested with in-memory data only (no real
   catalog host, no real registry).
2. Exact pins are preserved (never silently upgraded); required/optional and
   stable error codes are test-asserted.
3. The Flutter Profiles screen drives the real engine through the bridge with
   no catalog shortcuts; consent rules from Phase 3 still hold.
4. Personal profiles are editable and persisted with a versioned migration.
5. Project pins resolve with the documented precedence and never auto-apply.
6. Contracts updated in the same change as code: bridge-contract.md (new ops),
   version-management.md §5, DESIGN.md, HANDOFF.md, PLAN.md, TODO.md.
7. All gates green: `cargo fmt/clippy/test --workspace`, `flutter analyze/test`,
   codegen drift check, Django checks.

## Progress log
- 2026-11-23 — Phase opened after Phase 3 closed. P4-01 complete: pure profile
  resolution engine (`devkit-core::profile`) mapping declarative policies to
  runtime policies and resolving them into a reviewable plan with stable error
  codes; 11 unit tests; fmt/clippy/tests clean. Next: P4-02 bridge boundary.
- 2026-11-23 — P4-02 complete: `resolve_profile` bridge op over the catalog cache
  (newest-first release source) returning a reviewable `ProfileResolutionDto`;
  4 seeded-cache engine tests; FRB bindings regenerated; Flutter domain models,
  repository method, FFI/fake implementations + 2 tests. All gates green. Next:
  P4-03 apply a profile end-to-end.
- 2026-11-23 — P4-03 complete: `apply_profile` bridge op enqueues one real install
  job per selected package (required always), returns job IDs for per-package +
  overall progress and an installed/skipped summary; injectable selection/enqueue
  helpers with 4 tests; Profiles screen now does real apply + live progress (no
  simulated dialog); 46 Flutter tests; FRB bindings regenerated; all gates green.
  Next: P4-04 editable personal profiles.
- 2026-11-23 — P4-04 complete: personal-profile CRUD bridge ops backed by the
  existing versioned `profiles` schema; catalog re-sync preserves `origin='user'`
  profiles; `list_user`/`remove_user` guards; "Save as personal" + "My profiles"
  editor in the Profiles screen; 48 Flutter tests; all gates green. Next: P4-05
  project-level version pinning.
- 2026-11-26 — P4-05 complete + Phase 4 closed: new `project.schema.json` +
  example/negative fixture; pure `devkit-core::project` resolver (precedence
  project > profile > global, exact wins, 7 tests); `plan_project` read-only
  bridge op (never applies) + 2 tests; Flutter `ProjectPlan` models, repo method,
  collapsed preview section + 3 tests (51 Flutter total). All gates green. Next:
  Phase 5 (release hardening).
