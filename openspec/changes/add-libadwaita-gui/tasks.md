# Tasks

## 1. Shared operations in the core

- [ ] 1.1 Add `relget-core::operations` with an `Operations` session that opens state/lock, lists apps, and adds a source; verify the CLI `add`/`list` paths delegate without changing output.
- [ ] 1.2 Move release fetching, header metadata discovery, and `check` into operations; verify existing check tests and JSON output remain unchanged.
- [ ] 1.3 Move prepare/download/plan, execute, record, and remove into operations; verify the CLI install/upgrade/remove tests still pass.
- [ ] 1.4 Add operation-level tests for add, check, prepare, execute, and remove with the fake-dnf/mock-server path.

## 2. Sudo and pkexec escalation

- [ ] 2.1 Add an `Escalation` enum (`Sudo`, `Pkexec`) to the dnf adapter and make the CLI use sudo; verify sudo and pkexec command vectors in unit tests.
- [ ] 2.2 Apply the root guard only to sudo and leave pkexec to polkit; verify the cancel/error path records nothing.

## 3. GUI scaffold

- [ ] 3.1 Add `crates/relget-gui` with `gtk4` and `libadwaita`, register it in the workspace, and verify `cargo build -p relget-gui` after installing the GTK development packages.
- [ ] 3.2 Implement the `AdwApplication` main window with an empty state and a tracked-app list showing source, versions, and status; verify it launches and renders both states.

## 4. GUI actions

- [ ] 4.1 Add the add-source dialog with asset override and prerelease controls, inline validation, and list refresh; verify valid, malformed, and duplicate inputs.
- [ ] 4.2 Run check-one and check-all on a worker thread and update rows as results arrive; verify the window remains responsive.
- [ ] 4.3 Prepare an install/upgrade, show the plan and transaction preview, require confirmation, then execute; verify cancel leaves state unchanged.
- [ ] 4.4 Add a progress dialog showing download percentage and streamed dnf output; verify progress arrives while the operation runs.
- [ ] 4.5 Add remove confirmation and error dialogs/toasts; verify successful removal forgets the app and failure keeps it tracked.

## 5. Desktop integration and CI

- [ ] 5.1 Add `.desktop`, icon, and metainfo files plus README instructions for the native GUI; verify the desktop file is valid and the binary launches.
- [ ] 5.2 Update CI to install `gtk4-devel` and `libadwaita-devel` and run fmt, clippy, and tests in the Fedora container; verify the workflow is valid.

## 6. Verification

- [ ] 6.1 Run `cargo fmt --check`, clippy with `-D warnings`, the full test suite, and OpenSpec validation; verify all pass.
- [ ] 6.2 Manually exercise the GUI: add a source, check it, preview an install, cancel, then install/remove a small package; verify RPM ownership and state stay consistent.
- [ ] 6.3 Verify a GUI mutation uses `pkexec` with no password in argv or environment, and that canceling polkit leaves state untouched.

## Workflow follow-up

- Archive the change after review and CI is green.
