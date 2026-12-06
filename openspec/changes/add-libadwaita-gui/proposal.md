# Proposal

## Why

The CLI is now feature-complete, and the original goal includes a libadwaita frontend. Native RPM is the chosen packaging path, so GUI installs must escalate through polkit (`pkexec`) rather than a terminal `sudo`. The CLI's check/download/install orchestration currently lives in `relget-cli`; it must move into the core so both frontends share one code path.

## What Changes

- Extract the CLI's app workflows (add, check, prepare install, execute, remove) into `relget-core` operations.
- Add a sudo/pkexec escalation choice to the dnf5 adapter. The CLI keeps `sudo`; the GUI uses `pkexec` and never handles a password.
- Add a **native GTK4/libadwaita application**, `relget-gui`, with:
  - tracked-application list and status,
  - add-source dialog,
  - check actions,
  - install/upgrade plan preview, confirmation, and progress/log view,
  - remove confirmation,
  - error dialogs.
- Add native desktop integration files (`.desktop`, icon, metainfo).
- Update CI to install GTK/libadwaita development packages and build/test the GUI.

Out of scope: Flatpak, RPM spec packaging, AppImage/`.deb`, background timers/notifications, tray integration, and GUI token storage (`GITHUB_TOKEN` remains an environment variable for now).

## Capabilities

### New Capabilities

- `gui-application`: the native libadwaita frontend: listing tracked apps, adding sources, checking, preparing and confirming installs/upgrades/removals, progress, and errors.

### Modified Capabilities

- `rpm-installation`: add a polkit (`pkexec`) escalation path for GUI frontends while the CLI continues to use sudo and refuse root.

## Impact

- `relget-core`: new `operations` module for shared workflows, and an `Escalation` option in the dnf5 adapter.
- New `crates/relget-gui` (GTK4 + libadwaita) and `data/` desktop files.
- CI gains GTK/libadwaita build dependencies and GUI compilation.
- No local schema changes; CLI behavior is unchanged.
