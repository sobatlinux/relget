# Proposal

## Why

Sidebar rows currently use two columns: a title/subtitle block and a separate right-aligned status label. That costs horizontal space, makes long source names truncate earlier, and spreads one piece of information (state + version) across two places. A single text column is easier to scan.

## What Changes

- Sidebar rows become one text column:
  - title: the source slug (`owner/repo`)
  - subtitle: `Status (version)`, for example `Up to date (9.3.8)` or `Update available (9.4.0)`
- Remove the right-aligned status suffix label.
- Choose the version by status:
  - **Up to date** → installed version
  - **Update available** → new/upstream version
  - **Not installed** → candidate/upstream version
  - **Unknown** → upstream version if known, otherwise status only
- Keep the detail page unchanged; it continues to show both upstream and installed versions.
- Update the `gui-application` spec, tests, and README.

Out of scope: changing the detail page, status logic, or adding icons/columns.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `gui-application`: how the tracked-application list summarizes status and version changes.

## Impact

- `crates/relget-gui/src/ui/window.rs`: row rendering.
- `crates/relget-gui/src/ui/format.rs`: status/version summary helper and tests.
- WayDriver E2E selectors and README wording.
