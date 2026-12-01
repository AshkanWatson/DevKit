# ADR 0013: Checksum provenance for official provider assets

- **Status:** Accepted (2026-11-30)
- **Resolves:** checksum handling for Python/Node/Rust/Java/Git/CMake/Ninja/fd
  provider definitions.

## Context

ADR 0009 requires an official checksum before a provider artifact can enter
the install pipeline. Live verification on 2026-11-30 showed three distinct
official provenance classes:

1. **Publisher checksum file/field**: Flutter manifest `sha256`, Node
   `SHASUMS256.txt`, Rust manifest `xz_hash` + `.sha256`, Adoptium
   `binary.package.checksum`, Go `files[].sha256`, CMake
   `<version>-SHA-256.txt`, ripgrep `.sha256` sidecar.
2. **Provider-computed digest**: modern GitHub Releases assets expose
   `assets[].digest = "sha256:<hex>"`, computed by GitHub from the uploaded
   bytes and rendered on the release page. This is authoritative host metadata,
   not a file published by the software author.
3. **No trusted checksum**: old GitHub assets with `digest: null` or no
   checksum file (e.g. fd v10.0.0 and earlier). fd's maintainer explicitly
   declined to publish checksums (sharkdp/fd#788); recent fd assets do expose
   GitHub's digest.

## Decision

- A provider may use a class-1 checksum without qualification.
- A class-2 GitHub `digest` is accepted **only** when the value is a 64-hex
  digest from the official `api.github.com` asset object. Its provenance is
  recorded as `github-digest` in the resolved artifact's source label so the
  review UI can distinguish it from a publisher checksum. It is still compared
  unconditionally against the downloaded bytes.
- A class-3 asset without either checksum is refused by the install bridge;
  resolution reports `verification_limited` and never invents a digest.
- Size always comes from official metadata when present (Go, Adoptium,
  GitHub `size`), otherwise from the official host's HEAD `Content-Length`
  (Flutter, Node, Rust, Python). A missing/zero size refuses the install.

## Consequences

- fd becomes installable from its current release via GitHub's digest; the
  earlier "no checksum" limitation is resolved with an honest provenance label.
- CMake prefers its publisher SHA-256 file and falls back to GitHub digest only
  if the sidecar cannot be parsed.
- No checksum is fabricated, and no verification step is skipped.
