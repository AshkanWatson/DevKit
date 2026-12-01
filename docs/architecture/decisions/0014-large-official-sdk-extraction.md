# ADR 0014: Extraction limits for large official SDKs

- **Status:** Accepted (2026-11-30)
- **Resolves:** real Flutter Windows install rolled back during extraction.

## Context

`devkit-install::ArchiveLimits::default()` caps uncompressed extraction at
2 GiB as a zip-bomb defense (security-model.md §5). Flutter's official Windows
SDK archive is 1.87 GB compressed and expands well past 2 GiB, so the real
provider install reached `EXTRACTING` and then rolled back. The artifact had
already passed HTTPS, declared-size cross-check, the download engine's hard
cap and SHA-256 against the official manifest digest.

## Decision

- Provider-resolved installs (ADR 0009/0013) use a larger, explicitly
  committed limit: 12 GiB total uncompressed, 100,000 entries and a
  compression ratio of 2000. The default 100 ratio caused a real false
  positive on a legitimate highly-compressible Flutter test fixture
  (`flutter\engine\src\flutter\shell\platform\embedder\fixtures\texture.nv12`:
  720,000 bytes from 859 = ~838x). The higher ratio applies only after the
  official SHA-256 and size checks have passed.
- The larger limit applies **only** after the artifact passed the official
  checksum and size gates — it does not apply to arbitrary catalog data or
  untrusted input.
- Catalog-backed installs keep the existing 2 GiB default.
- The downloaded `.artifact.bin` and `.part` files are deleted after
  successful extraction (already implemented in `devkit-jobs::pipeline`);
  only the installed package tree remains. A failed install rolls back and
  removes all staging/artifact files, leaving installed versions untouched.

## Consequences

- Large official SDKs (Flutter, Rust, JDK) can install through the real
  pipeline; zip-bomb protection is retained via ratio, entry-count, size cap
  and the official checksum.
- A malicious artifact that swapped bytes would still fail SHA-256 before any
  extraction happens.
