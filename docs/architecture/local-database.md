# Local database design (SQLite)

> **Status:** Phase 0 schema contract. The DDL below is authoritative for the first migration; tables are created in Phase 1+ as features land.

## 1. Database location and identity

- Single database file: `<data-root>/state/devkit.sqlite` (HANDOFF.md §6). The data root follows OS-standard user data locations (ADR 0004); paths are never hard-coded.
- All managed filesystem paths stored in the database must resolve inside the DevKit data root; the registry validates this on read and write.

## 2. Schema (v1)

```sql
-- Applied migrations, newest first, in apply order.
CREATE TABLE schema_migrations (
    version     INTEGER PRIMARY KEY,          -- e.g. 1
    name        TEXT NOT NULL,
    applied_at  TEXT NOT NULL                 -- UTC ISO-8601
);

-- Cached package identity and metadata (from the remote catalog).
CREATE TABLE packages (
    id               TEXT PRIMARY KEY,        -- e.g. devkit.lang.python
    name             TEXT NOT NULL,
    description      TEXT NOT NULL,
    publisher        TEXT NOT NULL,
    homepage         TEXT NOT NULL,
    category         TEXT NOT NULL,
    default_version_policy TEXT NOT NULL CHECK (default_version_policy IN ('exact','stable','latest','channel')),
    manifest         TEXT NOT NULL,           -- full cached manifest JSON
    schema_version   INTEGER NOT NULL,
    updated_at       TEXT NOT NULL,
    cached_at        TEXT NOT NULL
);

-- Cached release metadata. One row per (package, version).
CREATE TABLE package_versions (
    package_id    TEXT NOT NULL REFERENCES packages(id) ON DELETE CASCADE,
    version       TEXT NOT NULL,
    channel       TEXT NOT NULL,
    release_date  TEXT,
    is_prerelease INTEGER NOT NULL DEFAULT 0,
    manifest_json TEXT NOT NULL,              -- version fragment as published
    cached_at     TEXT NOT NULL,
    PRIMARY KEY (package_id, version)
);

-- DevKit-managed installations. One row per installed concrete version.
CREATE TABLE installed_versions (
    package_id    TEXT NOT NULL REFERENCES packages(id) ON DELETE CASCADE,
    version       TEXT NOT NULL,
    install_path  TEXT NOT NULL,              -- managed-root-relative
    status        TEXT NOT NULL CHECK (status IN ('installing','installed','broken','removing')),
    receipt       TEXT NOT NULL,              -- InstallReceipt JSON
    installed_at  TEXT NOT NULL,
    PRIMARY KEY (package_id, version)
);

-- Global active version per package (version management doc §3).
CREATE TABLE active_versions (
    package_id    TEXT PRIMARY KEY REFERENCES packages(id) ON DELETE CASCADE,
    version       TEXT NOT NULL,
    activated_at  TEXT NOT NULL,
    FOREIGN KEY (package_id, version) REFERENCES installed_versions(package_id, version)
);

-- Installation/management jobs (independent of UI lifecycle).
CREATE TABLE installation_jobs (
    id           TEXT PRIMARY KEY,            -- job UUID
    kind         TEXT NOT NULL CHECK (kind IN ('install','uninstall','activate','profile_apply')),
    package_id   TEXT,
    version      TEXT,
    profile_id   TEXT,
    state        TEXT NOT NULL,               -- QUEUED..COMPLETED/FAILED/CANCELLED (installation-lifecycle.md §3)
    created_at   TEXT NOT NULL,
    updated_at   TEXT NOT NULL,
    finished_at  TEXT,
    error_code   TEXT                         -- stable code on failure (docs/ffi/bridge-contract.md)
);

-- Ordered structured job events (progress, stage changes, errors).
CREATE TABLE installation_events (
    job_id      TEXT NOT NULL REFERENCES installation_jobs(id) ON DELETE CASCADE,
    seq         INTEGER NOT NULL,             -- monotonically increasing per job
    timestamp   TEXT NOT NULL,
    stage       TEXT NOT NULL,
    progress    REAL,                         -- 0.0..1.0 or NULL when indeterminate
    message     TEXT NOT NULL,                -- safe for display and logs
    error_code  TEXT,
    PRIMARY KEY (job_id, seq)
);

-- HTTP cache metadata for catalog responses.
CREATE TABLE catalog_cache (
    url            TEXT PRIMARY KEY,
    etag           TEXT,
    last_modified  TEXT,
    fetched_at     TEXT NOT NULL,
    response_json  TEXT NOT NULL
);

-- Developer profiles (user-editable; catalog profiles are cached through packages).
-- origin='catalog' rows are re-derived by sync (vanished ones removed);
-- origin='user' rows are local, non-reconstructible data and survive sync (P4-04).
CREATE TABLE profiles (
    id           TEXT PRIMARY KEY,
    name         TEXT NOT NULL,
    description  TEXT NOT NULL,
    origin       TEXT NOT NULL CHECK (origin IN ('catalog','user')),
    manifest     TEXT NOT NULL,               -- profile manifest JSON (schemas/profile.schema.json)
    updated_at   TEXT NOT NULL
);

-- Profile package membership.
CREATE TABLE profile_packages (
    profile_id     TEXT NOT NULL REFERENCES profiles(id) ON DELETE CASCADE,
    package_id     TEXT NOT NULL,
    required       INTEGER NOT NULL,
    version_policy TEXT NOT NULL CHECK (version_policy IN ('exact','stable','latest','channel')),
    version        TEXT,                      -- required when policy = exact (enforced in validation)
    channel        TEXT,
    position       INTEGER NOT NULL DEFAULT 0,
    PRIMARY KEY (profile_id, package_id)
);

-- Application settings and consent state.
CREATE TABLE settings (
    key        TEXT PRIMARY KEY,
    value_json TEXT NOT NULL,
    updated_at TEXT NOT NULL
);

CREATE INDEX idx_installed_status   ON installed_versions(status);
CREATE INDEX idx_jobs_state         ON installation_jobs(state);
CREATE INDEX idx_jobs_package       ON installation_jobs(package_id);
CREATE INDEX idx_versions_package   ON package_versions(package_id);
CREATE INDEX idx_events_job         ON installation_events(job_id, seq);
```

### InstallReceipt JSON (`receipt` column — concrete shape, P3-03)

Produced by `devkit-jobs::pipeline::InstallReceipt` (`receipt_version: 2` as of
P3-06). `receipt_version` lets the format evolve without breaking old rows;
unknown versions are read-only (uninstall refuses rather than guessing). v2
changes (P3-06; generalized in P3-07): `archive` became optional and the
`vendor` part was added (the `exe` part was renamed to `vendor` before commit,
so it covers both `exe` and `msi`); v1 rows still parse
(`#[serde(default)]`, missing `vendor` reads as `None`).

Archive install (`installer: archive`):

```json
{
  "receipt_version": 2,
  "package_id": "devkit.test.tool",
  "version": "1.0.0",
  "installer": "archive",
  "archive": { "format": "zip", "sha256_hex": "<64 hex>", "size_bytes": 4691 },
  "install_path": "packages\\devkit.test.tool\\1.0.0",
  "files": [
    { "relative_path": "app\\bin\\tool.exe", "size_bytes": 102, "sha256_hex": "<64 hex>" }
  ],
  "executable_relative_path": "app/bin/tool.exe",
  "archive_root": "",
  "job_id": "<job UUID>",
  "installed_at": "2026-11-15T12:00:00Z"
}
```

Vendor-installer install (`installer: exe`, P3-06 — no `archive` part, no
`archive_root`; the vendor installer wrote the files, so they are recorded by
observing the result). The `vendor` part (formerly `exe`) carries the detected
`technology` and the installer's `exit_code`:

```json
{
  "receipt_version": 2,
  "package_id": "devkit.test.installer",
  "version": "1.0.0",
  "installer": "exe",
  "vendor": { "technology": "inno-setup", "exit_code": 0 },
  "install_path": "packages\\devkit.test.installer\\1.0.0",
  "files": [
    { "relative_path": "bin\\tool.exe", "size_bytes": 102, "sha256_hex": "<64 hex>" }
  ],
  "executable_relative_path": "bin/tool.exe",
  "job_id": "<job UUID>",
  "installed_at": "2026-11-17T12:00:00Z"
}
```

Windows MSI install (`installer: msi`, P3-07). The `vendor` part additionally
carries the `product_code` read from the verified package; it drives the
`msiexec /x` rollback undo and receipt-driven uninstall (§2):

```json
{
  "receipt_version": 2,
  "package_id": "devkit.test.msi",
  "version": "1.0.0",
  "installer": "msi",
  "vendor": {
    "technology": "msi",
    "exit_code": 0,
    "product_code": "{B01FCC4E-CD9C-4F1A-B3D0-CD9DC0A2C777}"
  },
  "install_path": "packages\\devkit.test.msi\\1.0.0",
  "files": [
    { "relative_path": "app\\bin\\tool.exe", "size_bytes": 102, "sha256_hex": "<64 hex>" }
  ],
  "executable_relative_path": "app/bin/tool.exe",
  "job_id": "<job UUID>",
  "installed_at": "2026-11-21T12:00:00Z"
}
```

`uninstall_version` for an `msi` receipt first runs
`msiexec /x <product_code> /qn /norestart` (exit 0/3010 → continue to directory
removal; 1605 "not registered" → directory removal only; other codes → fail),
so the Windows Installer registration is removed together with the directory.

- `install_path` and `files[].relative_path` are **platform-native** relative
  strings (§4 rule 3); `executable_relative_path`/`archive_root` carry the
  manifest's declared form. All are containment-checked on read
  (`validate_installation`, `uninstall_version`).
- `files[]` records one entry per extracted/installed file with its SHA-256;
  `validate_installation` checks existence + size per entry, `uninstall` uses
  the row to remove exactly what the receipt says.
- `executable_relative_path` and `archive_root` are omitted when the manifest
  declares them empty (`archive_root` is always absent for `exe`/`msi` installs).
- `vendor.technology` is detected from the verified artifact bytes — never from
  catalog data (`inno-setup`/`nsis`: installation-lifecycle.md §2.1; `msi`: §2.2);
  `exit_code` is the vendor installer's own exit code (`Some(0)` = success;
  for msi `Some(3010)` also means success with a recommended reboot; `None` =
  no code reported). `product_code` is present only for `msi` receipts.

## 3. Migration strategy

1. **Numbered, forward-only migrations** in the `devkit-registry` crate: each migration is an ordered `(version, name, SQL)` applied inside a single transaction and recorded in `schema_migrations`.
2. **No down-migrations.** Rolling back data-loss operations is not attempted; a broken database is recovered from backups or rebuilt from the catalog (installed receipts are the only non-reconstructible data, and uninstall receipts remain on disk next to packages).
3. **Startup flow:** open database → read `schema_migrations` → apply pending migrations in order → verify `PRAGMA foreign_keys = ON` and `journal_mode = WAL`.
4. **New tables ship with the feature that uses them**, never before. A migration that ships in a release must have a test that applies it to a fresh database and to a database at the previous version.
5. **Every migration gets a migration test** (HANDOFF.md §15): fresh-apply, sequential-apply, and idempotence (applying twice must fail cleanly, not corrupt).

## 4. Concurrency and safety notes

- WAL mode for concurrent readers while a job writes events.
- All multi-row writes (job + events) are transactional.
- Paths stored as platform-native strings; validate containment inside the managed root on read.
- Logs never contain credentials or private URL query parameters.
