# Proposal

## Why

The libadwaita GUI is functional, but it is still shaped like a plain GTK form: one flat list with three inline buttons per row, hand-built `GtkWindow` dialogs, and no application menu, search, or adaptive layout. That diverges from the GNOME HIG and makes the desktop app feel bolted on. Now that the GUI ships and is covered by a headless E2E test, it is the right time to make it a proper GNOME application before adding more features.

## What Changes

- Replace the flat list with an adaptive master-detail layout: `AdwNavigationSplitView` with a selectable application sidebar and a content page, collapsing to push navigation below a `640sp` breakpoint.
- Give each application a detail page showing source, package name, upstream version, installed version, candidate EVR, last-checked time, and status, with the primary Install/Update action in the header and Check, Copy Source, and Remove in a Manage group on the page.
- Rebuild the add-source dialog as an `AdwDialog` containing an `AdwPreferencesPage` form (`AdwEntryRow`, `AdwSwitchRow`) with inline validation and a bottom action bar.
- Merge prepare, plan preview, confirmation, and progress into one `AdwDialog`: structured plan fields in preference rows, the dnf transaction preview and streamed log in expandable rows, and Cancel/Install in a bottom bar.
- Add sidebar search/filtering, an application menu with Check All, Keyboard Shortcuts, About, and Quit, plus keyboard shortcuts for the common actions.
- Use `AdwBanner` for persistent check/verification warnings and keep `AdwToast` for transient results.
- Update accessible names and the WayDriver E2E selectors to match the new structure.

Out of scope: backend/core behavior, CLI changes, tray integration, background timers/notifications, token storage, and packaging.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `gui-application`: the layout, navigation, dialogs, menu, search, shortcuts, and feedback surfaces change; existing list/check/install/remove behavior is preserved.

## Impact

- `crates/relget-gui/src/main.rs` is restructured into layout, detail, dialog, and action modules as needed; no new runtime dependencies (GTK4 and libadwaita are already used).
- `crates/relget-gui-tests` selectors and flow are updated for the new navigation and dialogs.
- Desktop metadata is reused by the About dialog; no change to `.desktop`, icon, or core/CLI crates.
