# Design

## Context

The CLI is feature-complete. Its orchestration (fetch releases, discover metadata, download, plan, execute, record) lives in `relget-cli`, so a GUI cannot reuse it without duplication. Native RPM is the chosen packaging path, which means the GUI must escalate through polkit rather than a terminal `sudo`. GTK4/libadwaita development packages are not installed on the development host yet; CI must provide them.

## Goals / Non-Goals

**Goals:**

- One shared workflow in the core for CLI and GUI.
- A sudo/pkexec escalation choice with no password handling in relget.
- A native libadwaita app that lists, adds, checks, installs, upgrades, and removes apps with progress and confirmation.
- Desktop integration files and CI coverage for the GUI build.

**Non-Goals:**

- Flatpak, RPM spec packaging, AppImage/`.deb`.
- Background timers, notifications, tray.
- GUI token storage; `GITHUB_TOKEN` stays an environment variable for now.

## Decisions

### Shared operations in the core

Add `relget-core::operations`:

```rust
pub struct Operations { /* State, Paths, HostProfile, GitHubClient, StateLock */ }

impl Operations {
    pub fn open(paths: &Paths) -> Result<Self>;
    pub fn add_source(&mut self, input: &str, policy: SelectionPolicy) -> Result<TrackedApp>;
    pub fn list(&self) -> Result<Vec<AppSnapshot>>;
    pub fn check(&mut self, app: Option<&str>) -> Result<Vec<CheckReport>>;
    pub fn prepare_install(&mut self, app: &str) -> Result<InstallPlan>;
    pub fn execute_install(&mut self, plan: &InstallPlan, progress: &mut dyn Progress)
        -> Result<InstallOutcome>;
    pub fn remove(&mut self, app: &str, progress: &mut dyn Progress) -> Result<RemovalOutcome>;
}
```

The CLI becomes a formatter over these operations; its existing tests guard behavior. `prepare_install` resolves, downloads, verifies, and builds the plan; `execute_install` runs after the frontend's confirmation. The state lock is acquired per operation, so the GUI does not hold it while idle.

*Alternatives:* duplicate orchestration in the GUI (two divergent code paths); shell out to the CLI (loses structured progress and forces sudo).

### Sudo vs pkexec escalation

Add:

```rust
pub enum Escalation { Sudo, Pkexec }
```

`Dnf5::with_escalation(Escalation)` prefixes `sudo` or `pkexec`. The CLI uses `Sudo`; the GUI uses `Pkexec`. The root guard applies only to the sudo path. `pkexec` invokes `/usr/bin/dnf5` directly; relget never reads, stores, or passes a password. A canceled polkit prompt surfaces as a normal package-manager error and records nothing.

*Alternatives:* PackageKit for the GUI (previously deferred due to inconsistent local-file behavior); a setuid helper (larger security surface).

### GUI stack and structure

Add `crates/relget-gui` using `gtk4` and `libadwaita`, application id `org.sobatlinux.Relget`.

- `AdwApplicationWindow` with a header bar (Add, Check), toast overlay, and a `gtk::ListBox` in a scrolled window.
- Empty state via `AdwStatusPage`.
- Row widget: source/title, upstream and installed version, status pill, and a action menu (Check, Install/Upgrade, Remove).
- Add dialog: source entry, asset override, prerelease switch, inline error label.
- Plan dialog: package, EVR, checksum/signature warnings, and the dnf preview; Cancel/Install.
- Progress dialog: `GtkProgressBar` for downloads and a read-only `GtkTextView` for transaction lines.
- Errors: `AdwAlertDialog`.

### Threading and progress

Core operations are blocking. Each action runs on `std::thread`, sends `Event` values over `async-channel`, and a `glib::spawn_future_local` loop updates widgets on the main thread. A `GuiProgress` implements the core `Progress` trait and forwards download/transaction events. The plan is prepared before the confirmation dialog; only `execute_install` runs after confirmation.

*Alternatives:* blocking the main loop (freezes), `glib` channels (deprecated patterns), async core (a larger rewrite).

### State and locking

Each worker operation opens `Operations` (acquiring the state lock and SQLite connection) and drops it when done. The GUI's list refresh opens a short session to read. This keeps the CLI usable while the GUI is idle and avoids stale locks.

### Desktop integration and CI

Add `data/org.sobatlinux.Relget.desktop`, an SVG icon, and metainfo under `data/`. The README documents a native build/install layout; an RPM spec is deferred.

CI changes:

- Install `gtk4-devel` and `libadwaita-devel` in the Fedora job.
- Run fmt, clippy, and tests in that one Fedora container (the Ubuntu clippy job cannot compile GTK without extra apt packages).
- GUI tests cover pure view-model helpers; no display-dependent UI tests in CI.

## Risks / Trade-offs

- **Workflow refactor regresses the CLI** → existing 122 tests must stay green; add operation-level tests.
- **GTK build time and dependencies** → CI installs devel packages; the host needs the same.
- **pkexec cannot be exercised in CI** → unit-test command construction; verify manually on the host.
- **Polkit agent differences** → use the standard `pkexec` path; surface the error if no agent is available.
- **UI thread safety** → all widget updates happen in the main-context loop; workers only send messages.
- **No token storage** → document `GITHUB_TOKEN`; unauthenticated use is rate-limited to 60 requests/hour.

## Migration Plan

No schema or CLI-breaking changes. The GUI is a new binary. Rollback is removing the crate and data files.

## Open Questions

- Token storage via Secret Service vs config file — deferred.
- RPM spec packaging — deferred.
- Notifications/tray — deferred.
