# Tasks

## 1. Restructure the GUI

- [x] 1.1 Split `crates/relget-gui/src/main.rs` into `ui/window.rs`, `ui/add_dialog.rs`, `ui/activity_dialog.rs`, `ui/menu.rs`, `ui/format.rs`, and `ui/events.rs` without changing behavior; verify `cargo build -p relget-gui` passes and the existing WayDriver E2E still passes.
- [x] 1.2 Add unit tests for the formatting helpers (status labels, missing-value labels, size formatting, warning aggregation) and verify `cargo test -p relget-gui` passes.

## 2. Adaptive navigation and detail view (P0)

- [x] 2.1 Replace the flat stack/list with `AdwNavigationSplitView`, sidebar and detail `AdwNavigationPage`s, and a `640sp` breakpoint that collapses to one page; verify by resizing across the breakpoint and confirming selection is preserved.
- [x] 2.2 Rebuild sidebar rows as selectable `AdwActionRow`s without inline buttons, using the source slug as the accessible name and the app id as the accessible description, with a status suffix; verify the list renders, selecting a row updates the detail page, and the AT-SPI tree exposes each row by source and app id.
- [x] 2.3 Implement the detail overview (status, source, package, upstream, installed, candidate EVR, last checked) with unknown/not-installed fallbacks; verify against an app that has never been checked and one with detected metadata.
- [x] 2.4 Add the detail primary Install/Update action and a Manage group (Check for Updates, Copy Source, Remove Application), reusing the existing removal confirmation; verify each action and confirm Remove does not run before the alert is accepted.
- [x] 2.5 Preserve the selected app across list refreshes after check, install, and remove, clearing the detail when the app is gone; verify with the WayDriver install/remove flow.
- [x] 2.6 Add sidebar search with `GtkSearchBar`, filtering by id/source/package/upstream and a no-results state; verify with unit tests for the filter plus a manual search and clear.
- [x] 2.7 Add the primary menu (Check All, Keyboard Shortcuts, About, Quit), `AdwAboutDialog`, the shortcuts dialog, and registered accelerators; verify each menu item and shortcut triggers its action and the dialogs show the expected content.

## 3. Adaptive dialogs and forms (P1)

- [x] 3.1 Rebuild the add-source flow as an `AdwDialog` with an `AdwPreferencesPage` form (`AdwEntryRow` source, `AdwEntryRow` asset, `AdwSwitchRow` prereleases), inline `AdwBanner` errors, and a bottom Cancel/Add bar; verify valid, invalid, duplicate, and cancelled submissions and update the E2E selectors.
- [x] 3.2 Rebuild the install activity as one `AdwDialog` with progress, structured package/verification rows, expandable transaction preview, and expandable streamed log; verify the plan shows package, EVR, checksum, signature, cache status, and digest-change warning from `PreparedInstall`.
- [x] 3.3 Add operation generations and dialog execution states so cancelled or superseded workers cannot update a newer dialog, and make the dialog non-closable while dnf runs; verify a cancelled prepare followed by a new install does not cross-update, and the install/remove flow closes the dialog on success and shows errors on failure.
- [x] 3.4 Add unit tests for plan row values and warning aggregation and verify `cargo test -p relget-gui` passes.

## 4. Feedback and polish (P2)

- [x] 4.1 Show check warnings in a dismissible `AdwBanner` and keep one-off results as toasts; verify with a warning-producing E2E response or a targeted GUI test and confirm dismissal does not change app state.
- [x] 4.2 Add spinner/progress states for prepare, download, and dnf execution, keeping the current step visible when the log is collapsed; verify with a screenshot during prepare and during execution.
- [x] 4.3 Polish the empty state, no-results state, and narrow-window layout; verify with WayDriver screenshots at 1024×768 and a narrow 600×700 viewport.
- [x] 4.4 Update the README GUI section to describe the new navigation, detail actions, search, menu, and shortcuts; verify the documented launch command still works.
- [x] 4.5 Update the WayDriver E2E for the new row/detail/dialog structure (no separate activity window), keep the mock GitHub server and fake `dnf5`, and verify the full add → select → check → install → remove flow passes and writes the screenshot/video.
- [x] 4.6 Audit accessible names and roles on the new rows, primary actions, menus, search, and dialogs; verify the main-window and dialog AT-SPI dump contains names for interactive controls, with keyboard alternatives for menu actions.

## 5. Integration verification

- [x] 5.1 Run `cargo fmt --all -- --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test --all`, the excluded WayDriver E2E, and `openspec validate "refine-gui-hig" --strict`; verify all pass.
- [x] 5.2 Manually exercise the refined GUI against a real tracked application (add/select/check/plan/install/remove or a small test package) and verify RPM ownership and state stay consistent.
- [x] 5.3 Push the branch and verify both CI jobs (Fedora test and Ubuntu fmt/clippy) are green.

## 6. Follow-up polish

- [x] 6.1 Replace the `boxed-list` sidebar style with `navigation-sidebar` and verify rows blend with the sidebar background.
- [x] 6.2 Restore a standard `GtkMenuButton` + `Gio.Menu` application menu and verify Check All, Keyboard Shortcuts, About, and Quit still activate.
- [x] 6.3 Remove the detail overflow menu and add the Manage group of activatable action rows; verify the E2E checks and removes through those rows.
- [x] 6.4 Update the README, spec, and design for the single-menu and Manage-group behavior, run all gates and the E2E, then push and verify CI.
- [x] 6.5 Move the search toggle to the right side of the sidebar header, next to the app menu, and verify the header layout and search shortcut.
- [x] 6.6 Give the add-source dialog a usable explicit width instead of shrinking to the form's natural width; verify with an Add-dialog screenshot.
- [x] 6.7 Show only one install indicator at a time: spinner while preparing/executing, progress bar while downloading or when the plan is ready; verify with prepare/execute screenshots.

## Workflow follow-up

- Mark the manual verification task complete after the real-app check succeeds.
- Archive `refine-gui-hig` and sync the `gui-application` spec after CI is green and the user confirms.
