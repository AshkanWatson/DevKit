# ADR 0012: Secrets-gated release signing and notarization

- **Status:** Accepted for Phase 5 (P5-04)
- **Date:** 2026-11-29
- **Resolves:** P5-04 code signing/notarization.

## Context

P5-03 produces Windows (portable zip + Inno Setup exe), macOS `.dmg` and Linux
`.tar.gz` artifacts. Signing requires maintainer-owned secrets (a Windows code
signing certificate; an Apple Developer ID certificate and notarization
credentials). Those secrets are not available in this repository and must never
be committed. Faking a signature, or claiming notarization without a real Apple
success response, would be dishonest and unsafe.

## Decision

1. **CI-only, secrets-only.** Signing runs exclusively in the release workflow
   when the relevant repository secrets are configured. There is no local
   signing path and no test that pretends to sign.
2. **Windows**: DevKit is MIT-licensed (OSI-approved) to qualify for **free
   SignPath Foundation signing** of the Inno Setup `.exe` via
   `signpath/github-action-submit-signing-request@v3` when `SIGNPATH_API_TOKEN`
   and the SignPath organization/project/policy variables exist. Optionally,
   when `WINDOWS_SIGNING_CERT` (base64 PFX) and `WINDOWS_SIGNING_PASSWORD`
   exist, `signtool sign /fd SHA256 /tr <RFC3161 timestamp URL> /td SHA256`
   signs `devkit.exe` before the portable zip is created and the Inno Setup
   `.exe` afterwards. Otherwise the build is explicitly recorded as unsigned.
3. **macOS**: when `MACOS_SIGNING_CERT` (base64 P12), `MACOS_SIGNING_PASSWORD`,
   `APPLE_ID`, `APPLE_TEAM_ID` and `APPLE_APP_PASSWORD` exist, the `.app` is
   codesigned with the Developer ID identity (`--options runtime`), the `.dmg`
   is rebuilt, submitted with `xcrun notarytool ... --wait`, and stapled with
   `xcrun stapler staple`. A non-zero notary response fails the job — no
   partial claim. Otherwise the `.dmg` stays unsigned and the notes say so.
4. **Status is data, not prose.** Each build job uploads a `signing-status.txt`
   marker (`signed` / `unsigned` per platform with the reason). The publish job
   embeds those markers in release notes, so a release never claims a signature
   that was not produced.
5. **Linux** `.tar.gz` has no OS-mandated signing certificate. When
   `LINUX_GPG_KEY` (and optional `LINUX_GPG_PASSPHRASE`) are configured, CI
   produces a GPG detached armored signature (`DevKit-Linux-x64.tar.gz.asc`)
   and verifies it with the same temporary keyring before publishing; the
   public key fingerprint is recorded in `signing-status-linux.txt`. Without
   those secrets the tarball is honestly marked unsigned.
6. **No secrets are ever logged or persisted in artifacts**; private keys are
   written to a runner temp path and deleted in the same step.

## Consequences

- With no secrets configured (today) the pipeline is byte-for-byte as before,
  and release notes explicitly label the macOS dmg and Windows binaries as
  unsigned. This is honest, not a failed release.
- With secrets configured the same workflow produces signed/notarized
  artifacts; this path can only be verified on a real tag-triggered CI run.
- The actual certificate identity and Apple credentials remain maintainer-owned.

## Revisit when

- A maintainer supplies the secrets, or
- A different signing identity/toolchain is chosen (requires updating this ADR).
