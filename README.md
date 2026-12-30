<p align="center">
  <img src="apps/desktop/assets/icon/devkit_icon.png" alt="DevKit logo" width="128" height="128">
</p>

<h1 align="center">DevKit</h1>

<p align="center">
  A cross-platform desktop app for discovering, installing and managing developer tools —<br>
  straight from official providers, with real checksums and side-by-side versions.
</p>

---

## UI / UX preview

<p align="center">
  <img src="apps/desktop/test/goldens/navigation_rail.png" alt="DevKit navigation rail" width="420">
  <img src="apps/desktop/test/goldens/package_card.png" alt="DevKit package card" width="420">
</p>

> Real Flutter-rendered widget captures committed for golden tests (`apps/desktop/test/goldens/`). Text is intentionally painted as neutral bars so the baselines stay deterministic across Windows/macOS/Linux font rasterizers. A full application screenshot/GIF will be added from a native CI build; neither is faked here.

**Explore** is a package browser with search, category chips and live versions from official sources (Flutter, Dart, Python, Node.js, Go, Rust, Java, Git, CMake, Ninja, ripgrep, fd). **Downloads** is the job center: real byte progress, speed/ETA from measured events, pause/resume, cancel, retry, structured logs and history. **Installed** manages active versions and consent-gated PATH activation. **Profiles** applies editable collections of packages for a project.

## What DevKit can do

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
- [Contributing](CONTRIBUTING.md) · [Security policy](SECURITY.md)

## License

Distributed under a **source-available, non-commercial license draft**, not an OSI-approved Open Source license. Commercial use/resale is restricted and attribution/copyright notices must be retained. See [LICENSE](LICENSE).
