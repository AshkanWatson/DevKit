# ADR 0004: Minimum supported platforms

- **Status:** Accepted for Phase 0 (defaults; revisit before first public release)
- **Date:** 2026-11-12
- **Resolves:** HANDOFF.md §20 open item "Minimum supported Windows/macOS/Linux versions and CPU architectures"

## Context

DevKit installs third-party toolchains whose own minimum OS requirements are often higher than the OS running DevKit. The application must define its own support floor for CI runners, packaging, and testing.

## Decision (Phase 0 defaults)

| OS | Architectures | Minimum version | Notes |
|---|---|---|---|
| Windows | x64, arm64 | Windows 10 1809 (build 17763) | arm64 is best-effort until an arm64 CI runner validates builds |
| macOS | x64, arm64 | macOS 12 (Monterey) | x64 build retained for Intel Macs; universal binary target in Phase 5 |
| Linux | x64, arm64 | glibc 2.35 baseline (Ubuntu 22.04+, Fedora 36+, Debian 12+) | No musl/Alpine guarantee in early phases |

- Package manifests (`schemas/package.schema.json`) remain the authority on which platform/architecture combinations each *package* supports; DevKit's own floor only bounds the UI.
- The manifest `supported_platforms` enum already covers `windows/macos/linux` × `x64/arm64`.

## Consequences

- CI uses `windows-latest`, `macos-latest`, and `ubuntu-latest` runners; release builds target the same.
- Supporting these floors keeps Flutter's desktop engines viable without additional polyfills.
- Package-level compatibility can be stricter or looser than the DevKit floor; the install plan must warn when a package requires a newer OS than detected.

## Revisit when

- arm64 Windows validation becomes available in CI.
- A supported-distribution survey justifies changing the glibc floor.
- Universal macOS builds are decided in Phase 5 packaging work.
