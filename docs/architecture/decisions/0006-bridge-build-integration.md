# ADR 0006: Rust bridge build integration without the FFI-plugin mechanism

- **Status:** Accepted
- **Date:** 2026-11-13
- **Resolves:** How the Windows build compiles and bundles `crates/devkit-bridge` when the Rust crate lives outside the Flutter app directory.

## Context

`flutter_rust_bridge_codegen integrate` scaffolds the Rust crate as a Flutter **FFI plugin** (`rust_builder/` with cargokit) so `flutter build windows` compiles and bundles the crate. Two problems with our layout (`crates/` workspace outside `apps/desktop/`):

1. The codegen's `integrate` command fails outright in this layout (`dart pub add` receives a null package name with a custom crate name), so the scaffolding had to be completed by hand.
2. cargokit receives the crate directory as a **relative path** and resolves it against the build-time source directory. Flutter resolves plugin sources through `build/.../.plugin_symlinks/<plugin>` junctions; lexical `..` normalization through the junction points at `windows/crates/...`, which does not exist. The build either fails or silently produces no bundled DLL.

## Decision

- `rust_builder/` stays in the repo (vendored cargokit, per-platform scaffolds) but is **not** registered as a pubspec dependency.
- `apps/desktop/windows/CMakeLists.txt` includes the plugin directly:
  `add_subdirectory(../rust_builder/windows plugins/devkit_bridge)` right after `include(flutter/generated_plugins.cmake)`, and appends `${devkit_bridge_bundled_libraries}` to `PLUGIN_BUNDLED_LIBRARIES` so the installer bundles `devkit_bridge.dll`.
- The crate package is named `devkit_bridge` (underscores, matching cargokit's artifact-name derivation and the FRB template convention); the directory remains `crates/devkit-bridge`.
- `apply_cargokit` is called with the underscore library name so the DLL file name matches what the generated Dart loader expects (`devkit_bridge.dll`).
- Windows is wired and verified. macOS/iOS/Android/Linux scaffolds exist but are **unverified** and must be revisited per platform in Phase 5 (their relative crate paths were corrected by hand).

## Consequences

- No `.plugin_symlinks` indirection: relative crate paths resolve against the real tree.
- `flutter build windows` works in CI without extra steps beyond a Rust toolchain on the runner (added to `release.yml`).
- Generated plugin files (`windows/flutter/generated_plugins.cmake`) keep an empty FFI plugin list; the wiring is user-owned CMake, which Flutter does not regenerate.
- If a future platform fails the same way, the same direct-include pattern applies to its build file.

## Revisit when

- flutter_rust_bridge ships an `integrate` flow that supports out-of-tree Rust roots (then consider migrating back to the plugin mechanism).
- Another desktop platform enters scope (Phase 5).
