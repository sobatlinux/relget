# Proposal

## Why

Installing a new application currently looks like a three-step workflow in the GUI: add the source, check it, then install. Checking is not actually required — the Install action already works right after adding — but the flow and the `unknown` status make it look mandatory. The CLI already has the simpler behavior: `relget install github:owner/repo` adds the source if needed and goes straight to the plan.

The GUI should mirror that: enter a repository, choose **Install**, and go straight to the plan. Tracking without installing should remain available as a secondary choice, and it needs a way to stop tracking without uninstalling the package.

## What Changes

- Turn the add dialog into **Install Application** with:
  - **Install** as the primary, default action: add the source if needed, resolve, download, and show the plan immediately.
  - **Track Only** as a secondary action: add and select the source without installing.
- Reuse an existing tracked application when **Install** is used for a source that is already tracked.
- Keep Track Only's duplicate behavior: report that the source is already tracked instead of silently reusing it.
- Remove a newly added source when its install fails, is already up to date, or the user cancels before confirming, matching the CLI. An already-tracked source stays tracked on failure.
- Add **Stop Tracking** to the detail Manage group. It removes tracking but leaves the installed package in place, and requires confirmation.
- Keep **Remove Application** as the destructive action that uninstalls the package and removes tracking.
- Update the GUI spec, README, WayDriver E2E, and real-check harness for the new flow.

Out of scope: changing the CLI, automatic background checks, and changing how the plan or polkit confirmation works.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `gui-application`: the add/install entry point, new-source cleanup, and detail tracking controls change.

## Impact

- `crates/relget-gui/src/ui/add_dialog.rs`: Install/Track Only footer, default action, and find-or-add behavior.
- `crates/relget-gui/src/ui/window.rs` and `ui/events.rs`: start installs before the first list refresh, pass the new-source flag, clean up failed/cancelled new sources, and add Stop Tracking.
- `crates/relget-gui/src/ui/activity_dialog.rs`: carry the new-source flag through confirmation and execution.
- WayDriver E2E and the README.
- No core API or CLI behavior changes; the new flow uses existing `Operations` methods.
