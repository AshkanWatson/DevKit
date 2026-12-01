# ADR 0002: Rust toolchain decisions

- **Status:** Accepted for Phase 0
- **Date:** 2026-11-12
- **Resolves:** HANDOFF.md §20 open items "Rust async runtime and HTTP client" and "Exact flutter_rust_bridge version and generated-code workflow"

## Context

HANDOFF.md deferred three Rust toolchain decisions: async runtime, HTTP client, and the `flutter_rust_bridge` version/workflow. Phase 1 needs a working bridge and Phase 3 needs a download engine, so these must be fixed before implementation starts.

## Decision

1. **Async runtime: `tokio`.** Multi-runtime ecosystem support, widely reviewed, first-class timer/IO primitives required by the job manager (cancellation, timeouts, cooperative progress).
2. **HTTP client: `reqwest`** (with `rustls` TLS, no OpenSSL dependency) for catalog API calls and artifact downloads. Supports HTTPS-only policy, redirect control (which we need for the redirect policy in `docs/security/security-model.md`), streaming bodies, and resume-capable ranges.
3. **Flutter bridge: `flutter_rust_bridge` v2, pinned to `2.13.0`.** The runtime crate (`crates/devkit-bridge`) uses `flutter_rust_bridge = "=2.13.0"`, the Dart dependency is `flutter_rust_bridge: ^2.13.0`, and the codegen binary is `flutter_rust_bridge_codegen@2.13.0` — all three must match. Generated code is committed under `apps/desktop/lib/core/bridge/` and regenerated only with the pinned tool version (`flutter_rust_bridge_codegen generate`, config in `flutter_rust_bridge.yaml`; CI enforces via the `codegen-drift` job). The FFI contract in `docs/ffi/bridge-contract.md` defines the domain operations; generated names may differ but the semantics must not.
4. **Workspace growth policy:** Phase 0 scaffolds only `devkit-core` (HANDOFF.md §7 "avoid premature micro-crates"). New crates are extracted when a module crosses an independent boundary; expected order in Phase 1+: `devkit-jobs`, `devkit-download`, `devkit-registry`.

## Consequences

- `tokio` + `reqwest` add compile weight but are the de-facto standard Rust async stack; hiring/community support is strong.
- `rustls` avoids platform OpenSSL build friction on Windows CI.
- FRB v2 pins a code-generation workflow: the generated bindings must not be hand-edited; contract changes go through the contract document first.
- Exact crate versions are chosen when each is first introduced, recorded here, and kept current.

## Revisit when

- `reqwest` proves insufficient for streaming/resume requirements (alternatives: `hyper` directly, `curl` bindings).
- FRB v2 cannot express a required contract shape (alternative: hand-written `flutter_bindgen`-style bindings behind the same contract document).
