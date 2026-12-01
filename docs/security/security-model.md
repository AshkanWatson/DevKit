# Security model

> **Status:** Phase 0 contract. Consolidates the security requirements scattered across HANDOFF.md §4/§14, SECURITY.md, and DESIGN.md into one reference for implementation and review.

## 1. Trust boundaries

```text
┌─────────────┐   HTTPS    ┌────────────────┐          ┌──────────────────┐
│ Django API  │◄──────────►│  DevKit client │   HTTPS  │  Official vendor │
│ (metadata)  │            │  (Rust engine) │◄────────►│  release source  │
└─────────────┘            └────────────────┘          └──────────────────┘
      │                            │        direct download,
      │ curated, validated,        │        never via the API
      │ published by maintainers   │
      ▼                            ▼
  untrusted input            artifact bytes = untrusted
  (manifests, notes)         until verified
```

Treat as untrusted: catalog manifests, package descriptions, release notes, artifact bytes, mirror responses. The Rust core is the enforcement point; Flutter is display-only for trust decisions.

## 2. Approved software sources

- Manifests declare artifact URLs pointing at **official vendor release endpoints**. Preferred sources, in order: signed vendor releases → official release endpoints → approved mirrors.
- A mirror is approved only when its provenance and integrity are validated by maintainers at catalog publication time; the mirror host is recorded in the catalog record.
- The client applies **host allowlists / package-specific approved-host policies** derived from the manifest's declared source domains (download may only go to the hosts named in the validated manifest).
- The catalog pipeline (Phase 2) validates required fields, URL policy, schema version, duplicate versions, and source provenance before publishing (HANDOFF.md §4).

## 3. Download URL validation

1. **HTTPS only.** Reject `http://`, relative, and non-HTTP schemes at manifest validation and again at download time. **Loopback carve-out (clarified 2026-11-14, P3-01):** plain `http://` is additionally accepted *only* for `127.0.0.1`, `::1`, and `localhost`, solely so the integration tests mandated by `docs/testing/testing-strategy.md` can run a local fixture HTTP server on loopback. The carve-out exists only in the download engine's runtime check (`devkit-download::http::validate_url`); manifest validation keeps rejecting `http://` outright, and no real vendor host is ever exempt. Implemented in the engine **and** independently in the production transport (defense in depth).
2. **No credentials in URLs** (userinfo) — reject.
3. **Redirect policy:** HTTPS→HTTPS only; redirects must stay within the allowlisted hosts for that artifact; reject cross-scheme redirects and disallowed cross-host redirects; cap redirect count (e.g. 5). The concrete decision (`devkit-download::http::redirect_allowed`) is: same host **and** same scheme as the original request, target scheme HTTPS (or the loopback carve-out), chain capped at 5 — **plus one narrow ADR 0008 exception**: a redirect from an official GitHub release host (`github.com`) to GitHub's asset-delivery hosts (`objects.githubusercontent.com`, `github-releases.githubusercontent.com`) over HTTPS is allowed so real GitHub-hosted releases install directly from the official provider. Credentials in a redirect target are rejected; the allowlist is a compile-time constant in Rust (never catalog data); SHA-256 verification remains unconditional. Unit-tested directly and integration-tested through the real reqwest policy.
4. **Size limits and timeouts:** declared `size_bytes` is the expected size; downloads exceeding it by a safety margin are aborted. Connect/read timeouts enforced. (P3-01 engine: hard cap = declared + max(10%, 64 KiB); the server's Content-Length is cross-checked against the declaration when present; transport error messages never embed the request URL or its query parameters, per §8. *(P3-03: the URL policy applies to every artifact the pipeline downloads, including artifacts resolved from the catalog cache — policy is re-enforced at the download layer regardless of the source.)* )
5. Hostname is resolved and connected with certificate validation; no user-configurable certificate bypass.

## 4. Integrity and signature verification

- **SHA-256 minimum**, declared in the manifest (`sha256` is required in `schemas/package.schema.json`). Verified *before* extraction or execution. Order matters: verify → then extract → then install. *(P3-03 concrete order on the job: `DOWNLOADING` (stream + size cap + SHA-256 into `<artifact>.part`) → rename only after verification → `EXTRACTING` of the verified file. A checksum mismatch never reaches extraction; the partial file is discarded by the engine on every failure.)*
- Checksums prove the bytes match the manifest; they **do not** prove who published the manifest. Catalog publication therefore requires authenticated maintainer access and signed catalog metadata (Phase 2).
- **Provider-resolved sources (P5-09, ADR 0009):** `devkit-sources` copies URL, checksum and (when available) size from the official provider's own HTTPS metadata — Flutter's release manifest and GitHub's Releases API/`.sha256` sidecars. The metadata HTTP client enforces the same HTTPS/redirect policy as the download engine. No URL, version, size or checksum is ever synthesized: Flutter's size comes from the official host's `Content-Length` (HEAD); a missing official checksum (e.g. fd 10.2.0 publishes none) is reported as `verification_limited` and the install is refused rather than faked. GitHub sidecars carry a `CertUtil` header/footer, so the digest is selected by shape (64 hex), not by position. The resolved artifact still goes through the unchanged `devkit-download` verification before extraction.
- **Publisher signatures verified when available** (`signature_url`, `publisher_identity` fields). A missing signature is allowed but surfaces as a visible warning (`TrustStatus` in DESIGN.md §4); an *invalid* signature fails the job (`INTEGRITY_CHECK_FAILED`), never a warning. *(P3-03 status: signature verification is not yet wired — the artifact's `signature_url` is carried in the manifest and unused by the archive pipeline; the visible warning lands with the P3-05 bridge work where `TrustStatus` is displayed.)*
- Verification happens in the Rust core only; Flutter cannot see unverified artifacts. *(P3-03: post-install `validate_installation` additionally re-checks every receipt file's size and path containment inside the managed root — a damaged installation is caught before it is marked `installed`.)*

### 3.5 Pause/resume (P5-10, ADR 0011)

Pause is cooperative and download-only. The engine stops at a chunk boundary,
keeps the `.part` bytes, and records the real byte count. Resume re-requests the
same official URL with an HTTP Range header, appends only after checking that
the remaining `Content-Length` matches the declared size, and seeds SHA-256 with
the preserved bytes so the final digest still covers the whole artifact. If a
server ignores Range, the partial is discarded and the download restarts from
zero rather than appending wrong bytes. No bypass of URL validation, redirect
policy, size cap or checksum verification is introduced.

## 5. Archive extraction safety

- **Path traversal defense:** reject absolute paths, `..` components, and any entry whose resolved target escapes the staging directory (canonicalize and verify containment). *(Implemented in P3-02 as `devkit-install::path::validate_entry_path` + `ensure_within`: pure string-level validation before anything is written, plus a lexical containment check on every joined target.)*
- **Symlink defense:** reject symlinks/hardlinks that escape the target root; platform-specific handling documented per adapter. *(P3-02 archive adapter decision, Windows-first scope: **all** symlinks and hardlinks are rejected — the staging root is a fresh job-created directory, so links serve no legitimate purpose there. Recorded here because the platform-specific handling is "reject outright" for the archive adapter.)*
- **Zip bomb defense:** pre-scan declared sizes, enforce total uncompressed size and file count limits, refuse suspicious compression ratios. *(P3-02: zip central-directory pre-scan enforces count/total/ratio before extraction; tar has no central directory, so cumulative size+count are enforced while streaming — limits: 2 GiB, 50 000 entries, 100:1, configurable via `ArchiveLimits`.)*
- **Malformed archive handling:** extraction errors fail the job cleanly; partially extracted staging data is removed. *(P3-02: an extraction journal quarantines — deletes — every file and directory created so far on any violation, cancellation, or error; the staging directory is left empty.)*
- Extraction always targets the job's staging directory, never the final location directly (docs/architecture/installation-lifecycle.md §2). *(P3-02: extracted file paths and per-file SHA-256 digests are returned in `ExtractResult` for the P3-03 receipt.)* *(P3-03: confirmed — the pipeline extracts into `packages/<pkg>/<version>.staging-<job-id>/` and only then atomically renames to the final version directory.)*

## 6. No arbitrary execution

- **Never execute manifest-provided shell strings.** There is no `post_install` command field in the schema, and none may be added without a reviewed ADR.
- Installer adapters run vendor executables with **fixed, documented silent-install flags** compiled into the adapter - never flags taken from catalog data. *(P3-06 implemented: `crates/devkit-install/src/exe.rs` builds the command line from the reviewed contract table alone (installation-lifecycle.md §2.1); the technology is detected from the **verified** installer bytes — a file outside the table is never executed; catalog text has no path into the command line, which a test asserts. P3-07 extends this to `crates/devkit-install/src/msi.rs`: the verified MSI container (OLE magic) is opened as a **read-only database** via `msi.dll` to read its `ProductCode` — never executed for the read — and install/uninstall use the fixed `msiexec` table of §2.2. The `msiexec` program is resolved from the absolute `SystemRoot\System32\msiexec.exe` path, never PATH (§6 below), so PATH cannot shadow it with a foreign executable.)*
- **System tools are resolved from absolute OS paths, never PATH.** The MSI adapter uses `SystemRoot\System32\msiexec.exe` (P3-07) so an attacker-controlled directory earlier on PATH cannot substitute a different `msiexec`.
- The FFI bridge exposes domain operations only; no shell/filesystem/process passthrough (docs/ffi/bridge-contract.md).

## 7. Privilege boundaries

- The application runs as the **normal user**. Never request elevation at startup and never run the whole app as administrator/root.
- Elevation is required only for narrow, explicit operations when unavoidable (e.g. an adapter whose vendor installer demands it). Such operations: request explicit user consent, elevate only that operation, and are clearly labeled in the plan review (`PERMISSION_REQUIRED` error code).
- Managed installs live under the user profile; no writes to system locations by default.
- PATH/environment changes require explicit consent and show exactly what changes (HANDOFF.md §6, DESIGN.md §8). *(P3-04: implemented in `devkit-jobs::environment` (ADR 0007) — user-scope `HKCU\Environment\Path` only, raw `REG_EXPAND_SZ` writes preserving `%VAR%`, idempotent append, `WM_SETTINGCHANGE` broadcast; never `HKLM`/system PATH, no elevation anywhere in the activation path; PATH access is the injectable `PathEnvironment` seam so tests never touch the real registry, and a declined consent (`PERMISSION_REQUIRED`) writes nothing.)*

## 8. Data and logging

- No secrets, tokens, credentials, or private URL query parameters in logs, events, diagnostics, or crash reports.
- Settings/diagnostics export redacts secrets.
- Telemetry does not exist; if ever added it is opt-in (DESIGN.md §4).

## 9. Release integrity (Phase 5)

- Release binaries are signed and checksums published (Windows Authenticode, macOS notarization; details in `docs/phases/` at that phase).
- CI secrets never printed; signing credentials only via CI secret storage, never in the repository.
- Unsigned builds are clearly labeled as development builds and are not distributed as trusted releases.

## 10. Review checklist for security-sensitive changes

Changes touching the following must receive explicit security review (per SECURITY.md):

- [ ] Manifest validation and publication
- [ ] Download URL/redirect handling
- [ ] Hash/signature verification order and coverage
- [ ] Archive extraction path handling
- [ ] Installer process execution
- [ ] Privilege elevation
- [ ] PATH/environment activation
- [ ] Update/release signing
