# Design

## Context

See `proposal.md` - Why. The CLI already implements the desired behavior in `install`: it reuses a tracked app when possible, otherwise adds the source, prepares the plan, and removes a newly added source if the install fails or is skipped. The GUI currently exposes add and check separately, even though `Install` already works without a prior check.

The GUI operations are still split across the add dialog, the window, and the activity dialog:

- `add_dialog` adds a source and closes.
- `window` selects the app, starts an install, and owns the activity dialog.
- `events` runs prepare/execute off the UI thread and reports progress.
- `activity_dialog` owns the plan, confirmation, and execution states.

## Goals / Non-Goals

**Goals:**

- Make Install the primary/default action in the add dialog and go straight to the plan.
- Keep Track Only as an explicit secondary action.
- Reuse existing tracking for Install and keep duplicate validation for Track Only.
- Match the CLI's cleanup rules for newly added sources.
- Give Track Only a way to stop tracking without uninstalling.
- Keep the plan confirmation, polkit escalation, and existing cleanup on cancel.

**Non-Goals:**

- Changing the CLI or the core operations API.
- Automatic background checks.
- Changing dependency resolution, verification, or dnf behavior.
- Adding a split button or a second menu.

## Decisions

### Install is the primary/default action; Track Only is a separate button

Dialog footer:

```
[ Cancel ]                         [ Track Only ] [ Install ]
```

- `Install` is `suggested-action` and the dialog's default widget. Pressing Enter in the repository field installs.
- `Track Only` is a normal secondary button. It stays visible rather than moving into a menu.
- No split button: Install and Track Only are different outcomes, not variants of the same action. A split would hide the secondary choice and imply it belongs to Install.

When the source is already tracked:

- `Install` reuses the existing app (matching the CLI's `install`) and starts the plan.
- `Track Only` shows the existing duplicate error inline and keeps the dialog open.

Alternatives: a split button (hides Track Only, wrong action relationship); a checkbox "Install after adding" (less explicit); separate Add and Install dialogs (the current problem).

### Find-or-add before starting the install

The add dialog uses:

```rust
fn find_or_add(paths, input, policy) -> Result<(TrackedApp, bool /* created */)>
```

It calls `Operations::find_app`; on success it returns the existing app with `created = false`, otherwise it calls `Operations::add_source` and returns `created = true`. This mirrors the CLI and avoids a duplicate error when Install is used for a tracked source.

The dialog closes after a successful find-or-add and hands the app id and `created` flag to the window. The window selects the app, refreshes the list, and starts the activity dialog immediately. The list refresh runs in parallel with the prepare work; the modal plan dialog is independent of the refreshed row.

### Carry the new-source flag through prepare and execute

The activity dialog stores `app_id` and `created_source`. The install click passes `created_source` to `spawn_execute`. `spawn_prepare` receives the flag and performs cleanup in the worker:

- On prepare error: untrack the new source, append a note to the error, and report it.
- On prepared `UpToDate`: untrack the new source before reporting that it is up to date.
- On execute error: untrack the new source and append the note.

The worker does the untrack so the UI thread never blocks, and the subsequent list refresh reflects the removal.

### Untrack when the user cancels a new install

Cancelling the activity during prepare or from the plan closes the dialog without running dnf. `App::activity_closed` checks the dialog's `created_source` flag. If true, it calls `spawn_untrack`, which removes tracking and then sends a fresh list; otherwise it simply refreshes the list. Success and error paths call `finish_activity` first, which takes the activity slot, so the close handler does not untrack a successful install.

This matches the CLI's rule that a source added only for an install does not survive a cancelled/failed install, while an existing source stays tracked.

### Add Stop Tracking to the Manage group

Track Only needs a way out that is not "uninstall". The Manage group becomes:

- Check for Updates
- Copy Source
- Stop Tracking
- Remove Application

**Stop Tracking** removes the tracking entry but leaves the installed package. It requires a confirmation: "Stop tracking <app>? The installed package will remain." The CLI's `untrack` already implements the operation.

**Remove Application** remains the destructive action: uninstall through dnf5, then forget the app. It keeps its existing confirmation. This also covers tracked-only apps: Stop Tracking works even when no package is recorded.

Alternatives: reuse Remove for tracked-only apps (confusing because it would change meaning based on package presence); add an "Untrack" item to the app menu (the detail Manage group is more discoverable).

### Authorization wait state and the system-owned prompt

`pkexec` authorizes the generic `org.freedesktop.policykit.exec` action. The polkit agent renders its own "Authentication is needed to run … as the super user" text; the caller cannot change it. Rather than replace `pkexec` with a privileged D-Bus helper (larger security surface, separate change), the GUI:

- shows a centered **"Waiting for system authorization…"** step while dnf has not produced output;
- shows a hint that a system authorization prompt may appear and that relget never sees the password;
- switches to **Installing…** or **Removing…** on the first dnf output line;
- hides the empty Package summary in the removal dialog.

The system prompt itself remains untouched. A custom polkit action with a helper is the only way to change that wording, and is explicitly out of scope here.

### E2E flow

The WayDriver test changes to exercise the new entry point:

1. Track Only a source, search it, open shortcuts and the app menu, reject invalid/duplicate Track Only input, then Stop Tracking it.
2. Install a new source directly from the add dialog; verify the plan appears without a check; install; remove via the Manage group.
3. Track a warning-producing source, check it from the Manage group, dismiss the warning banner.
4. Add a narrow-window source with Track Only, open the detail, and go back.

The mock GitHub server response order is adjusted so the direct install and warning check consume the expected responses. The real `real_check` harness remains read-only.

## Risks / Trade-offs

- **Cleanup races with the dialog close.** → Cleanup happens in the worker for prepare/execute outcomes, and the close handler only handles user cancellation. `finish_activity` takes the slot first on success/error.
- **A failed install removes a source the user wanted to keep.** → This only applies to sources created by this install; existing tracked apps stay. The behavior matches the CLI and is stated in the error message.
- **Stop Tracking versus Remove is ambiguous.** → The rows carry subtitles ("Keep the package installed" / "Uninstall and stop tracking") and separate confirmations.
- **Starting an install before the list refresh means the detail page may briefly show the placeholder.** → The activity dialog is modal and shows the plan; the refreshed list selects the app underneath. This is acceptable and avoids waiting on a redundant check.
- **The add dialog now performs DB work on the UI thread.** → `find_app`/`add_source` are local SQLite operations; the network/download work still happens in the prepare worker.

## Migration Plan

- No schema or data migration. Existing tracked apps keep working; they are reused by Install.
- Rollback is a GUI revert; the add dialog returns to Add-only and the Manage group loses Stop Tracking.
- Verify with the WayDriver E2E, the real read-only check, workspace tests, and CI.
