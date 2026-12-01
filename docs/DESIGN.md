# DevKit — UI/UX Design Specification

> **Purpose:** define the product experience and visual system before implementation.  
> **Status:** initial design direction; use this as the source of truth for Phase 1 UI.

## 1. Experience principles

1. **Developer-first, not beginner-only:** approachable without hiding technical details.
2. **Clarity before decoration:** version, platform, source, disk use, and install status are always understandable.
3. **Predictable control:** users know what will change before an installation starts.
4. **Progress is observable:** long-running work has visible stage, progress, logs, and recovery actions.
5. **Non-destructive by default:** no silent PATH edits, upgrades, or overwrites.
6. **Fast discovery:** search and categories are primary navigation tools.
7. **Consistent across platforms:** use a shared design language while respecting native window behavior.

## 2. Information architecture

Primary navigation:

- **Home** — summary, recent activity, recommended next actions.
- **Explore** — search and browse all packages.
- **Profiles** — browse, create, edit, and apply Developer Profiles.
- **Installed** — managed packages and all installed versions.
- **Downloads** — active, queued, completed, cancelled, and failed jobs.
- **Settings** — storage locations, network/cache, appearance, notifications, and diagnostics.

Suggested desktop layout:

```text
┌──────────────────────────────────────────────────────────────────┐
│ DevKit                                      Search      Profile   │
├───────────────┬──────────────────────────────────────────────────┤
│ Home          │                                                  │
│ Explore       │                 Main content                     │
│ Profiles      │                                                  │
│ Installed     │                                                  │
│ Downloads  2  │                                                  │
│               │                                                  │
│ Settings      │                                                  │
└───────────────┴──────────────────────────────────────────────────┘
```

## 3. Core user journeys

### A. Install an individual package

1. Open Explore.
2. Search for a package or select a category.
3. Open package details.
4. Select version policy: Stable, Latest, or Exact.
5. For Exact, select a concrete version.
6. Review platform, architecture, source, disk estimate, dependencies, and install location.
7. Review the proposed changes.
8. Start installation.
9. Follow progress and inspect logs.
10. On success, view the installed version and optionally activate it.

### B. Apply a Developer Profile

1. Open Profiles.
2. Select a profile (e.g. Flutter Developer).
3. Inspect its package list.
4. Edit packages, versions, and optional components.
5. Review the combined installation plan.
6. Start the profile setup.
7. Track each package and the overall job.
8. Finish with a summary of installed and skipped items.

A profile must remain editable. Do not treat it as a locked one-click black box.

### C. Manage multiple versions

1. Open Installed and select a package.
2. See all installed versions and their disk locations.
3. Choose Set Active for one version.
4. Show what activation changes (DevKit shim/environment selection).
5. Confirm and update active version.
6. Offer Revert if activation fails.

## 4. Screen specifications

### Home
- Welcome/header and global search.
- Compact summary: installed packages, active jobs, available updates (only if update checks are implemented).
- Recent activity.
- Suggested profiles or popular categories, driven by catalog data.
- Empty state should direct the user to Explore.

### Explore
- Prominent search.
- Category filters: Languages, Frameworks, SDKs, IDEs, Build Tools, Databases, Utilities, AI Tools.
- Filters for OS/architecture, publisher, stable/prerelease, and install status.
- Package cards show name, short description, publisher, category, and supported platform indicators.
- Never label a package as trusted merely because it appears in the catalog; show source verification status accurately.

### Package details
- Name, publisher, description, homepage, and category.
- Version selector with stable/latest/exact policy.
- Release notes and compatibility.
- Artifact source domain, signature/checksum status, and install size.
- Dependencies and conflicts.
- Installation location.
- Primary action: Install / Install another version / Repair (if supported).
- Clear warnings for unsupported platform or unverified publisher.

### Profiles
- Profile cards with intended role, package count, supported platforms, and last update.
- Profile editor with required/optional packages and per-package version policy.
- Show dependency additions and conflicts before applying.
- Allow save as a personal profile.

### Installed
- Search and filter installed packages.
- Package rows show active version, other installed versions, source/ownership, and status.
- Actions: Open details, Set Active, Repair, Uninstall.
- Distinguish DevKit-managed installations from externally detected software.

### Downloads
- Queue and active jobs.
- Stage label, progress, package/version, elapsed time, and estimated remaining time only when reliable.
- Expandable structured logs.
- Cancel action where safe.
- Retry after failure with a readable error and diagnostic identifier.
- Completed and failed history.

### Settings
- Managed storage root and disk usage.
- Catalog refresh and cache status.
- Network/proxy settings if supported.
- Theme: system/light/dark.
- Notifications.
- Diagnostics export with secrets redacted.
- Privacy and telemetry controls (telemetry must be opt-in if added).

## 5. Visual direction

**Design character:** precise, calm, modern, technical, and approachable. Avoid gamer RGB styling, excessive gradients, and noisy dashboards.

Suggested baseline palette (tokens are starting values, not immutable brand identity):

| Token | Light | Dark | Use |
|---|---|---|---|
| Background | `#F7F8FA` | `#111315` | App canvas |
| Surface | `#FFFFFF` | `#1A1D20` | Cards/panels |
| Surface elevated | `#F0F2F5` | `#24282C` | Hover/secondary panels |
| Text primary | `#17191C` | `#F3F5F7` | Main text |
| Text secondary | `#626A73` | `#A4ADB7` | Supporting text |
| Border | `#E1E5E9` | `#30363D` | Dividers |
| Accent | `#F2B705` | `#FFD54F` | Primary actions/focus (yellow, user-directed 2026-11-14) |
| Accent secondary | `#B9A7D9` | `#9B8AC4` | Secondary accents (pastel purple, user-directed 2026-11-14) |
| Success | `#16845B` | `#39B980` | Completed |
| Warning | `#A96812` | `#E6AD55` | Caution |
| Danger | `#C43D4B` | `#F0717D` | Failure/destructive |

Use semantic tokens in code; do not scatter raw color values through widgets.

## 6. Typography and spacing

- Use a highly legible UI sans-serif font with platform fallback.
- Establish a clear type scale: page title, section title, card title, body, metadata, caption.
- Use tabular numerals for versions, sizes, and progress values.
- Use an 8-point spacing rhythm with 4-point adjustments where needed.
- Keep line lengths readable; avoid dense walls of technical metadata.
- Support localization and long package names without overflow.

## 7. Components

Build reusable components:
- `AppShell`
- `SidebarNavigation`
- `GlobalSearch`
- `CategoryChip`
- `PackageCard`
- `PackageHeader`
- `VersionSelector`
- `PlatformCompatibility`
- `TrustStatus`
- `DependencyList`
- `InstallPlanReview`
- `ProgressStage`
- `JobCard`
- `StructuredLogViewer`
- `EmptyState`
- `ErrorState`
- `ConfirmationDialog`
- `Toast/Notification`

Components must support loading, empty, disabled, error, and success states as appropriate.

## 8. Interaction rules

- Destructive actions require confirmation.
- Install actions show a review step before execution.
- Exact version selection must never silently resolve to another version.
- Disabled actions explain why they are unavailable.
- Progress must not be represented as a fake percentage when the installer cannot measure it; use an indeterminate stage.
- Do not show estimated time remaining unless the data is meaningful.
- Keyboard navigation and visible focus indicators are required.
- Search should be accessible by keyboard and retain query/filter state when navigating back.
- Long-running operations continue in the Rust job manager if a screen is closed.

## 9. Responsive behavior

Desktop is the primary target:
- Wide windows: persistent sidebar plus content.
- Medium windows: compact/collapsible sidebar.
- Narrow windows: navigation drawer and single-column content.
- Dialogs should fit smaller laptop screens and allow scrolling.
- Avoid layouts that assume a fixed minimum width without a graceful fallback.

## 10. Accessibility

- Meet WCAG 2.2 AA as a design target where practical.
- Use semantic labels and tooltips for icon-only actions.
- Do not rely on color alone to communicate state.
- Ensure keyboard-only access to navigation, dialogs, selectors, and job controls.
- Respect OS text scaling and contrast preferences.
- Provide readable error messages and screen-reader announcements for job stage changes.

## 11. Phase 1 design scope

Implement only:
- App shell and navigation.
- Home with fixture data.
- Explore list/search/category filters using local fixture catalog.
- Package details and version selector.
- Profiles list and editable profile preview.
- Installed list with mock version states.
- Downloads page with simulated jobs.
- Settings shell.

**Do not implement real downloads or installers in Phase 1.** The UI should call a fake repository/service that conforms to the planned domain contract so it can later be replaced by the Rust FFI implementation without redesigning every screen.
