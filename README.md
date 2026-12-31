<p align="center">
  <img src="apps/desktop/assets/icon/devkit_icon.png" alt="DevKit logo" width="128" height="128">
</p>

<h1 align="center">DevKit</h1>

<p align="center">
  A cross-platform desktop app for discovering, installing and managing developer tools —<br>
  straight from official providers, with real checksums and side-by-side versions.
</p>

---

## What DevKit can do

- **Four main views** — Explore (browse and install tools), Downloads (job center), Installed (version management and consent-gated activation) and Profiles (editable package collections).
- **Official sources only** — downloads directly from Google, python.org, nodejs.org, go.dev, static.rust-lang.org, Adoptium and official GitHub Releases. No DevKit CDN, proxy or mirror.
- **Integrity first** — HTTPS only, official SHA-256 (or GitHub's authoritative asset digest) checked before extraction, authoritative size from official metadata, and no invented checksums, versions or progress.
- **Side-by-side versions** — multiple versions coexist under a managed root; switch active versions with one click; PATH/shim changes require explicit consent and are reversible.
- **Real install pipeline** — download, verify, extract (zip / tar / tar.gz / tar.xz), receipt registration, per-file validation and rollback on failure.
- **Pause & resume** — preserves partial bytes and resumes with HTTP Range while keeping SHA-256 verification over the whole file.
- **Offline browsing** — the Django catalog cache lets you browse previously synced packages without a connection.

> **Project status:** Phases 0–5 complete (2026-11-30). Windows Flutter SDK 3.50.1 (1,869,410,092 bytes, 19,010 files) was verified end-to-end against Google's official manifest. Release signing/notarization is wired in CI but requires maintainer credentials; the current published release is unsigned. See `docs/phases/PHASE_5.md`.

## How to install DevKit

### From a release

1. Open the [GitHub Releases](../../releases) page for the latest tag.
2. Download the artifact for your OS:
   - **Windows:** `DevKit-Windows-x64.zip` (portable) or `DevKit-Windows-x64-setup.exe` (Inno Setup installer)
   - **macOS:** `DevKit-macOS.dmg`
   - **Linux:** `DevKit-Linux-x64.tar.gz`
3. Verify the SHA-256 against `SHA256SUMS.txt` in the release.
4. Launch the app and install a tool from **Explore**.

> Signing status is published alongside each release. Until signing credentials are configured, binaries are unsigned: macOS Gatekeeper may ask for a manual override, and Windows SmartScreen may show a warning. DevKit never claims a signature it did not produce.

### Build from source

See [Development setup](docs/development-setup.md) for Flutter, Rust, Django and validation commands.

## Documentation

- [Development setup](docs/development-setup.md)
- [UI/UX design specification](docs/DESIGN.md)
- [Architecture contract](docs/HANDOFF.md)
- [Development plan](docs/PLAN.md)
- [Security model](docs/security/security-model.md)
- [Release signing guide](docs/release-signing-guide.md)
- [Contributing](CONTRIBUTING.md) · [Security policy](SECURITY.md)

## License

Open source under the **MIT License** — free to use, modify and redistribute, including commercially, with attribution. See [LICENSE](LICENSE). The MIT license also qualifies DevKit for free Windows code signing through the SignPath Foundation; see [Release signing guide](docs/release-signing-guide.md).
