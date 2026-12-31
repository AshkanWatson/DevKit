# Release signing guide (ADR 0012)

Signing is **optional** and secrets-gated: with no secrets, the release pipeline
builds honest unsigned artifacts and records `UNSIGNED` in `signing-status-*.txt`.
Never commit a certificate, private key, or passphrase.

## 1. Windows code signing

### Choose a certificate
| Option | What you get | Caveat |
|---|---|---|
| **OV Code Signing** (DigiCert, Sectigo, GlobalSign, SSL.com) | `signtool` signature, ~$200–400/yr | Windows SmartScreen may warn until the signer builds reputation |
| **EV Code Signing** | Immediate SmartScreen trust | Requires a physical USB token/HSM; GitHub-hosted runners cannot plug in a USB token — ask your CA for cloud/HSM signing or use SignPath |
| **SignPath Foundation** | **Free** OV signing for qualifying open-source projects | DevKit is MIT-licensed (OSI-approved, no commercial dual-licensing), so it qualifies; certificate publisher is SignPath Foundation |

### Option A (recommended, free): SignPath Foundation
DevKit's **MIT license** and public GitHub repository meet SignPath's
[open-source conditions](https://signpath.org/terms.html): an OSI-approved
license with no commercial dual-licensing. The workflow already contains a
conditional step using `signpath/github-action-submit-signing-request@v3`.

1. Apply at [signpath.org](https://signpath.org/) with your public repository
   and a link to this guide / signing policy.
2. In the SignPath UI create:
   - an **Organization** (note its Organization ID),
   - a **Project** linked to `DevKit` (note its Project Slug),
   - a **Release signing policy** (note its Signing Policy Slug),
   - an **Artifact Configuration** for the uploaded `DevKit-Windows-x64-setup.exe`
     (single-file artifact; note its Slug).
3. Create a SignPath **CI User API token**.
4. In GitHub **Settings → Secrets and variables → Actions**:
   - Secret `SIGNPATH_API_TOKEN` = the API token
   - Variable `SIGNPATH_ORGANIZATION_ID` = Organization ID
   - Variable `SIGNPATH_PROJECT_SLUG` = Project Slug
   - Variable `SIGNPATH_SIGNING_POLICY_SLUG` = Signing Policy Slug
   - Variable `SIGNPATH_ARTIFACT_CONFIGURATION_SLUG` = Artifact Configuration Slug
5. Push a new tag. The unsigned setup `.exe` is uploaded as an internal
   artifact, submitted to SignPath, and the signed `.exe` is attached to the
   release as `DevKit-Windows-setup`. `signing-status-windows.txt` records
   `SIGNED (SignPath Foundation)`. The portable zip's `devkit.exe` stays
   unsigned unless you also configure Option B.

> SignPath Foundation certificates are issued to SignPath Foundation, not to
> you personally. Signature verification will show SignPath Foundation as the
> publisher. This is normal for free OSS signing.

### Option B (paid, your own certificate): `signtool`
1. Obtain a `.pfx` (certificate + private key + chain) from your CA. If you have separate PEM files:
   ```powershell
   openssl pkcs12 -export -in cert.crt -inkey cert.key -certfile chain.crt -out devkit.pfx
   ```
2. Verify it locally:
   ```powershell
   signtool verify /pa /v DevKit-Windows-x64-setup.exe   # after signing
   certutil -store My                                    # if imported to Windows cert store
   ```
3. Base64-encode the PFX as a **single line**:
   ```powershell
   [Convert]::ToBase64String([IO.File]::ReadAllBytes("devkit.pfx")) | Set-Clipboard
   ```
4. In GitHub: **Settings → Secrets and variables → Actions → New repository secret**:
   - `WINDOWS_SIGNING_CERT` — the base64 text
   - `WINDOWS_SIGNING_PASSWORD` — the PFX password

### What CI does with Option B
`release.yml` signs `devkit.exe` **before** the portable zip is created and
`DevKit-Windows-x64-setup.exe` **after** Inno Setup, using:
```
signtool sign /f <pfx> /p <password> /fd SHA256 /tr http://timestamp.digicert.com /td SHA256 <file>
```
The RFC3161 timestamp keeps the signature valid after the certificate expires.
The PFX is written only to `$RUNNER_TEMP` and deleted in the same step.
`signing-status-windows.txt` records `SIGNED` or `UNSIGNED`.

### Trigger
Push a **new version tag** (e.g. `v0.1.1`) or run the `Release` workflow via
`workflow_dispatch`. Delete/re-push the same tag only if you intend to redo
that release.

## 2. Linux signing

Linux `.tar.gz` archives have **no OS-mandated code-signing certificate**. The
standard method is a **GPG/PGP detached signature** that users verify against
your published public key fingerprint.

### Create a GPG key
```bash
gpg --full-generate-key            # RSA 4096, no expiry or a long expiry
gpg --list-keys --keyid-format LONG
# Publish the public key in the repo or release notes:
gpg --armor --export <FINGERPRINT> > devkit-release-public-key.asc
```
Keep the private key and passphrase offline; never commit them.

### Create the repository secrets
```bash
gpg --armor --export-secret-keys <FINGERPRINT>   # copy entire armored block
```
- `LINUX_GPG_KEY` — the full armored private key block
- `LINUX_GPG_PASSPHRASE` — the key passphrase (leave empty if none)

### What CI does
When both secrets exist, `release.yml` writes the key to `$RUNNER_TEMP`,
imports it into a temporary GNUPGHOME, signs `DevKit-Linux-x64.tar.gz` with
`gpg --batch --detach-sign --armor`, produces `DevKit-Linux-x64.tar.gz.asc`,
and deletes the temporary keyring. `signing-status-linux.txt` records the
signature status.

### How users verify
```bash
gpg --import devkit-release-public-key.asc
gpg --verify DevKit-Linux-x64.tar.gz.asc DevKit-Linux-x64.tar.gz
sha256sum -c SHA256SUMS.txt
```

### If you later ship `.deb` / `.rpm` / AppImage
Those formats also use GPG signatures (apt/rpm repository signing, or
`appimage-sign` for AppImage). The same key can be reused.

## 3. macOS (no Apple Developer Account needed yet)

No secrets → the `build-macos` job still builds and smoke-tests an **unsigned**
`DevKit-macOS.dmg`; release notes explicitly say it is unsigned (Gatekeeper may
require a manual override). If you later join the Apple Developer Program
($99/yr), create a **Developer ID Application** certificate and add:
`MACOS_SIGNING_CERT`, `MACOS_SIGNING_PASSWORD`, `APPLE_ID`, `APPLE_TEAM_ID`,
`APPLE_APP_PASSWORD`. CI then codesigns with hardened runtime, notarizes via
`xcrun notarytool --wait`, and staples the ticket. A non-zero notarization
fails the release — no partial claims.

## Honesty rule
`signing-status-windows.txt`, `signing-status-macos.txt` and
`signing-status-linux.txt` are embedded verbatim in the release notes. A
signature is claimed only when the signing tool actually succeeded.
