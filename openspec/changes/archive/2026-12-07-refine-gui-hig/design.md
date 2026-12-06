# Design

## Context

See `proposal.md` - Why. The GUI is one 850-line `crates/relget-gui/src/main.rs`: an `AdwApplicationWindow` whose content is a `GtkStack` of a flat `GtkListBox` and an `AdwStatusPage`. Each `AdwActionRow` carries three suffix buttons (Check, Install/Update, Remove). Add and activity flows are hand-built `GtkWindow`s with `gtk::Box` content. Progress events are already delivered through `async_channel` and applied on the GTK main thread.

Constraints that shape the approach:

- The backend is sufficient. `Operations` and `AppSnapshot` already expose source, package name, upstream/installed versions, candidate EVR, `last_checked_at`, status, and check warnings. No core or CLI change is required.
- The crate targets GTK 4.10 and libadwaita 1.5 (`features = ["v4_10"]` / `["v1_5"]`). Ubuntu 24.04 in the `fmt-clippy` CI job ships libadwaita 1.5, so the design must not require newer APIs. In particular, `AdwSpinner` (1.6) and `AdwShortcutsDialog` (1.8) are avoided; `GtkSpinner` and a `AdwDialog`-based shortcut list are used instead.
- The excluded `crates/relget-gui-tests` WayDriver E2E is the regression net. Its selectors must change with the UI, and it must keep exercising the real GUI against a mock GitHub server and fake `dnf5`.

## Goals / Non-Goals

**Goals:**

- Make the app follow libadwaita/GNOME HIG structure: adaptive master-detail navigation, one primary action per context, standard adaptive dialogs and form rows, an application menu, search, shortcuts, and banner/toast feedback.
- Preserve the existing operations, threading model, progress reporting, confirmation semantics, and state locking.
- Keep the GUI buildable and testable on the current dependency floor.
- Keep the WayDriver flow working end to end.

**Non-Goals:**

- Any backend, CLI, schema, or package-management behavior change.
- Token storage, background update timers, desktop notifications, tray integration, or packaging.
- New sources or release formats.
- A visual redesign of desktop metadata files.

## Decisions

### Split the GUI into modules

`main.rs` keeps only application bootstrap and action registration. New modules:

| Module | Responsibility |
|---|---|
| `ui/window.rs` | Application window, split view, sidebar, detail page, selection, search |
| `ui/add_dialog.rs` | Add-source dialog and form state |
| `ui/activity_dialog.rs` | Prepare/plan/progress/execute dialog for install and remove |
| `ui/menu.rs` | Primary menu, About dialog, shortcuts dialog |
| `ui/format.rs` | Status labels, size formatting, detail values, warning aggregation |
| `ui/events.rs` | `UiEvent`/`ProgressEvent`, event loop, state-lock-free background workers |

This is a mechanical move plus the layout work; it avoids growing a single file further and lets unit tests target formatting and state helpers.

### Adaptive master-detail navigation

Use `AdwNavigationSplitView`:

- Sidebar: `AdwNavigationPage` (tag `sidebar`) containing an `AdwToolbarView` with:
  - `AdwHeaderBar`: title "Applications"; Add at the leading edge; search toggle and application menu at the trailing edge.
  - `AdwBanner` for persistent warnings.
  - `GtkSearchBar` + `GtkSearchEntry`.
  - A `GtkStack` switching between the selectable `GtkListBox` (`navigation-sidebar`, single selection) and a no-results `AdwStatusPage`.
- Content: `AdwNavigationPage` (tag `detail`) containing the selected application's `AdwToolbarView`, or an `AdwStatusPage` prompting the user to select an application.
- `AdwBreakpointCondition::parse("max-width: 640sp")` added to the window with setters for `split_view.collapsed = true` and `split_view.show_content = false`. A 640sp threshold keeps both panes usable; the previous 400sp example would leave too little room for the detail content.
- Selecting a row renders the detail page; when collapsed, set `show_content = true`. The split view supplies back navigation on the content page. Returning to the list sets `show_content = false`.
- Preserve the selected app id across list refreshes. On initial load, select the first app but do not force `show_content` on narrow windows. If the selected app disappears, clear the detail or select the next app.

Alternatives: `AdwNavigationView` with a manual list page (more code, no side-by-side desktop view); `AdwOverlaySplitView` (overlay is wrong for a primary navigation surface).

### Clean rows, detail-owned actions

Sidebar rows are `AdwActionRow`s with `activatable = true`, title = source slug (for example `owner/repo`), subtitle = upstream/installed summary, and a status label suffix. No buttons live on the row. The accessible name is the full app id (`github:owner/repo`), which also gives the E2E test a stable row target.

The detail page owns actions:

- Header: title = app id, subtitle = status; primary Install/Update button (suggested action) packed at the end. There is no detail overflow menu, so the window has only one application menu.
- Content: `AdwPreferencesPage` with an "Overview" group and a "Manage" group. Overview shows status, source, package, upstream, installed, candidate EVR, and last checked; missing values render as "unknown" or "not installed". Manage contains activatable rows for Check for Updates, Copy Source, and Remove Application; Remove uses the error style and keeps the existing confirmation.
- Install/Update remains the visible primary action because it is the main workflow; everything else is secondary and lives on the page.
- The primary action is insensitive and labelled "Up to date" when the app is current. It stays enabled for `Unknown` so the prepare step can resolve metadata.
- Copy Source uses `gdk::Clipboard::set_text` on the window's display.
- Actions that are unavailable (no package recorded for Remove) are disabled. The existing `AdwAlertDialog` removal confirmation is reused.

Alternatives: keep inline buttons (clutter, three competing actions); a detail overflow menu (creates a second main menu, which is unusual in GNOME); put Install in the Manage group (hides the primary workflow).

### Add dialog as an adaptive form

Replace the `GtkWindow` with `AdwDialog` (`content-width` 560, an explicit 520-wide form, and `follows-content-size = true` for adaptive height). The explicit form width prevents the preferences page from collapsing to its narrow natural width:

- `AdwToolbarView` with an `AdwHeaderBar` titled "Add Application".
- Bottom bar: Cancel and Add (suggested). Enter in the source row submits.
- Content: `AdwPreferencesPage` → `AdwPreferencesGroup` with:
  - `AdwEntryRow` "GitHub Repository" (`github:owner/repo`), accessible name `GitHub repository`.
  - `AdwEntryRow` "Asset Override" (optional).
  - `AdwSwitchRow` "Allow Prereleases".
  - An `AdwBanner` for validation/duplicate errors, revealed on failure; the source row also gets the `.error` style class.
- `add_source` is local parsing plus a database insert, so it does not need a spinner. On success, close the dialog, refresh the list, and select the new app.

Alternatives: `AdwPreferencesDialog` (deprecated in newer libadwaita and less flexible); keep the `GtkWindow` (not adaptive, no standard bottom bar).

### One dialog for prepare, plan, confirmation, and progress

Replace the activity `GtkWindow` with a single `AdwDialog` (`content-width` 640, `content-height` 540):

- Header: `AdwHeaderBar` with `AdwWindowTitle`; subtitle tracks the current step ("Preparing", "Ready to install", "Installing", "Removing").
- Content: `AdwPreferencesPage`:
  - "Progress" group: a step label and exactly one indicator: `GtkSpinner` while preparing or executing, and a `GtkProgressBar` while downloading (determinate when the asset size is known, pulsing otherwise) or when the plan is ready.
  - "Package" group: Plan (Install/Upgrade), Package, EVR, Architecture, Asset, Cache status, and Checksum/Signature results from `InstallPlan`.
  - "Transaction Preview" `AdwExpanderRow` containing the plan's `preview` text.
  - "Log" `AdwExpanderRow` containing a monospace `GtkTextView` in a `GtkScrolledWindow`, auto-scrolled to the end.
- Bottom bar: Cancel and Install (suggested, hidden until the plan is ready).
- Before the plan is ready, Cancel closes the dialog. After Install is pressed, the dialog is not closable (`can_close = false`), Cancel is disabled, and the header shows "Installing"; dnf runs to completion. Removal uses the same dialog without a plan step; after the prior confirmation, it runs and shows progress/log, with Close disabled until done.
- On success the dialog closes and a toast reports the installed EVR or removed package. On failure the dialog closes and the existing error `AdwAlertDialog` is shown; tracking remains.
- The plan preview is built from the structured `InstallPlan` fields, not by re-parsing `Display` output. `PreparedInstall.asset_name`, `used_cache`, and `digest_changed` are surfaced explicitly.

Alternatives: two dialogs (plan then progress) — more state and navigation; a `GtkWindow` — not adaptive and inconsistent with the add dialog.

### Background work and event generation

Keep `std::thread` workers and the `async_channel` + `glib::spawn_future_local` loop. Two changes:

- Events carry an operation generation (`u64`) captured when the worker starts. The window stores the active generation. Events from a canceled or superseded operation are ignored instead of mutating a newer dialog. This matters because a canceled prepare cannot stop its download/dnf preview; the thread finishes in the background.
- While an operation is active, Add/Check/Install/Remove entry points are disabled or ignored, matching the current single-activity behavior.

The state lock remains per mutation inside `Operations`; no lock is held across network, download, or dnf work.

Alternatives: make downloads cancellable (core change, out of scope); migrate to `tokio` (unnecessary; GTK main loop is not async-runtime-aware).

### Menu, About, shortcuts, and actions

Window actions (`gio::SimpleActionGroup` or `gio::SimpleAction` on the window):

| Action | Accelerator | Behavior |
|---|---|---|
| `win.add` | `Ctrl+N` | Open add dialog |
| `win.search` | `Ctrl+F` | Show and focus search |
| `win.check-all` | `Ctrl+R` | Check all applications |
| `win.shortcuts` | `Ctrl+?` | Open shortcuts dialog |
| `win.about` | - | Open About |
| `app.quit` | `Ctrl+Q` | Quit |

The primary `GtkMenuButton` in the sidebar header exposes Check All, Keyboard Shortcuts, About relget, and Quit. Accelerators are registered on the `AdwApplication`. Escape clears search first; on narrow windows it returns to the list.

About uses `AdwAboutDialog` (available in 1.5) with application name "relget", icon `org.sobatlinux.Relget`, version from `CARGO_PKG_VERSION`, developer, website `https://github.com/sobatlinux/relget`, issue URL, and license.

The shortcuts dialog is a small `AdwDialog` with an `AdwPreferencesPage` group of `AdwActionRow`s whose suffixes are `GtkShortcutLabel`s. This lists and renders accelerators without requiring `AdwShortcutsDialog` (1.8).

Alternatives: `AdwShortcutsDialog` (violates the 1.5 floor); `GtkPopoverMenu` for the app menu (less standard than `GtkMenuButton` + `Gio.Menu`).

### Search and persistent warnings

- Search matches a lowercase query against app id, source slug, package name, and upstream version. Rows are rebuilt on refresh and stored with their search text; the filter toggles `visible` and updates a visible count. A `GtkStack` shows "No matching applications" when the count is zero and the query is non-empty.
- Check warnings are aggregated into one `AdwBanner` (last warning, or a count plus the last warning) with a Dismiss button. The banner is revealed until dismissed or the next check replaces it. Verification warnings remain in the plan dialog where they belong. One-off successes use `AdwToast`.

Alternatives: one banner per warning (visual noise); toasts for warnings (disappear before they can be read).

### Accessibility and E2E updates

Accessible names are retained and extended: row name = source slug with the app id as the accessible description, add = "Add repository", search = "Search applications", primary menu = "Main menu", detail primary = visible "Install"/"Update", Manage rows = their visible titles, plan Install = visible "Install", plan Cancel = "Cancel".

Because `AdwDialog` is drawn inside the parent window rather than as a separate toplevel, the WayDriver test must stop using `//Window[not(@name='relget')]` and instead target the dialog/buttons inside the main window. The test flow becomes:

1. Empty state.
2. Add via the header button.
3. Select the app row by accessible name.
4. Check from the detail Manage group.
5. Install from the detail primary action, wait for the plan, confirm.
6. Remove from the detail Manage group, confirm, and verify the empty state.

Selectors are adjusted after dumping the AT-SPI tree; the test keeps its screenshot/video output.

## Risks / Trade-offs

- **WayDriver may not expose `AdwNavigationSplitView` or `AdwDialog` with the expected roles.** → Keep the `dump_tree` diagnostics, locate by accessible names rather than window boundaries, and adjust selectors as the first E2E step.
- **Rebuilding the list resets selection.** → Track `selected_id`, suppress selection signals while restoring, and re-select by id after every refresh.
- **A canceled prepare thread still completes in the background.** → Generation-tag every event and ignore stale ones; disable conflicting actions while an operation is active.
- **`AdwBanner` holds one message at a time.** → Aggregate warnings (count + latest) into a single banner and keep the full list in the details/log.
- **The 640sp breakpoint may be too high for small laptops.** → Verify at 800×600 and 1024×768 with WayDriver screenshots; adjust the threshold if the detail pane is cramped.
- **`AdwDialog` is not resizable and the plan/log need space.** → Use a fixed content size (640×540) that fits the default window; the log is collapsible.
- **Module split can churn the E2E and imports.** → Move code without behavior changes first, then restructure UI; run the E2E after each phase.
- **libadwaita 1.5 floor limits widgets.** → Use `GtkSpinner` and a custom shortcuts list; do not bump the feature without updating CI's Ubuntu dependency.

## Migration Plan

- No data or CLI migration. The state database and desktop files are unchanged.
- Ship as the same `relget-gui` binary; users see the new layout on next launch.
- Rollback is a revert of the GUI commit; no persisted UI state exists beyond the existing app database.
- Verify in order: unit tests → headless WayDriver E2E → manual check against a real tracked app → CI (Fedora build/test and Ubuntu fmt/clippy).
