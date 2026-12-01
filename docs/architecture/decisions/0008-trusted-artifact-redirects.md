# ADR 0008: Trusted artifact-source redirects

- **Status:** Accepted for Phase 5
- **Date:** 2026-11-27
- **Resolves:** BACKLOG "CDN-redirect artifact sources vs the same-host redirect policy"; security-model.md §3.3 redirect decision; the real-catalog ripgrep/fd installability blocker.

## Context

`devkit-download::http::redirect_allowed` currently requires redirects to stay
on the **same host and same scheme** (security-model.md §3.3). This is safe but
blocks the two real-catalog GitHub artifacts: `github.com/.../releases/download/...`
responds with a 302 to GitHub's asset-delivery infrastructure
(`objects.githubusercontent.com`), which the same-host rule rejects with
`NETWORK_ERROR`. The catalog data itself is verified real
(`scripts/verify_catalog_artifacts.py`), but those packages cannot install.

The user's artifact-source requirement (2026-11-27) is explicit: DevKit must
download directly from official sources, and the redirect policy must allow
HTTPS cross-host redirects **only to explicitly trusted destinations**, while
rejecting downgrades, unknown hosts, credential forwarding, and unbounded
chains. Disabling the check globally is forbidden.

## Decision

1. Replace the pure same-host rule with a **provider-scoped trusted-destination
   allowlist** in `devkit-download::http::redirect_allowed`:
   - The first hop must be an HTTPS URL validated by `validate_url` (or the
     loopback carve-out for fixture servers).
   - A redirect is allowed when the target is **HTTPS** and either:
     (a) the host is unchanged (the existing same-host case), or
     (b) the original host is an entry in the known GitHub release hosts
     (`github.com`) **and** the target host is in the GitHub asset-delivery
     allowlist (`objects.githubusercontent.com`,
     `github-releases.githubusercontent.com`).
   - Credentials in the URL are always rejected (`validate_url`), and the
     reqwest client is built with `http1_only`/no auth forwarding across hosts
     by construction — no credential is ever attached to a redirected request.
   - The chain remains capped at 5; HTTPS→HTTP downgrades and unknown hosts
     remain rejected. The loopback carve-out keeps fixture-server tests working.
2. The allowlist is **compile-time constants in Rust**, not catalog data — a
   catalog manifest cannot add a trusted destination. Adding a new provider's
   CDN host requires this ADR's decision plus a code change and tests.
3. SHA-256 verification remains unconditional (`verify.rs`), so a trusted
   redirect still cannot deliver an unverified artifact.

## Consequences

- GitHub-hosted releases (ripgrep, fd) become installable; downloads still go
  directly from the user's machine to the official provider — no DevKit CDN,
  proxy, or mirror is introduced.
- The allowlist is intentionally narrow (GitHub → GitHub asset delivery only).
  Official non-GitHub providers (python.org, nodejs.org, etc.) continue to work
  via same-host redirects; adding other CDNs is a future ADR-level change.
- `redirect_allowed` stays a pure function with direct unit tests (trusted
  GitHub CDN allowed; arbitrary cross-host rejected; downgrade rejected; cap
  enforced), plus transport-level integration tests through the real reqwest
  policy. The loopback carve-out is unchanged.
- security-model.md §3.3 and the catalog docs are updated in the same commit.

## Revisit when

- Another official provider needs a cross-host asset-delivery CDN, or
- A provider changes its asset-delivery host, or
- Signature verification (beyond SHA-256) is introduced.
