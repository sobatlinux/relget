# Tasks

## 1. Install directly from the add flow

- [x] 1.1 Add a find-or-add helper in the add dialog that reuses an existing tracked app for Install and adds a new source otherwise; verify installing an already-tracked source does not report a duplicate.
- [x] 1.2 Start prepare immediately after a successful add-dialog Install without waiting for a check; verify the plan dialog appears directly and the app is selected in the list.
- [x] 1.3 Carry the new-source flag through `ActivityDialog`, `spawn_prepare`, and `spawn_execute`, and untrack a newly added source on prepare/execute failure or when the plan is already up to date; verify the error message notes the removal and the list no longer shows it.
- [x] 1.4 Untrack a newly added source when the user cancels the activity before confirming; verify an existing tracked source survives cancel and a new source does not.

## 2. Add-dialog actions

- [x] 2.1 Replace the Add button with Install as the primary/default action and Track Only as the secondary action; verify Enter in the repository field starts Install and both buttons are labelled and accessible.
- [x] 2.2 Keep duplicate validation for Track Only while Install reuses existing tracking; verify the inline banner and that the dialog stays open for a duplicate Track Only submission.

## 3. Stop Tracking

- [x] 3.1 Add Stop Tracking to the detail Manage group with a clear subtitle and confirmation; verify the package remains installed and the app disappears from the list after confirmation.
- [x] 3.2 Keep Remove Application as the destructive uninstall path and verify the two confirmations are distinct.

## 4. E2E and docs

- [x] 4.1 Update the WayDriver E2E to cover Track Only, direct Install from the add dialog, Stop Tracking, invalid/duplicate Track Only errors, and the existing warning/narrow flows; verify the full run passes with screenshots.
- [x] 4.2 Update the README GUI section for Install/Track Only/Stop Tracking and verify the documented shortcuts and commands still match the UI.
- [x] 4.4 Center the install step label and spinner above the progress bar so preparing, downloading, and ready states share the same horizontal alignment; verify with prepare/execute screenshots.
- [x] 4.5 Remove the redundant "Progress" section title and hide the "Details" group until the transaction preview or log has content; verify the preparing and plan screenshots.
- [x] 4.6 Hide the empty Package group in the removal dialog and show the same authorization wait hint for removals; verify the removing screenshot.
- [x] 4.7 Document that the system polkit prompt is system-owned and that relget shows an in-app authorization wait without changing the prompt text; verify the spec validates.
- [x] 4.3 Run formatting, clippy, workspace tests, the E2E, `openspec validate "add-one-step-install" --strict`, and the real read-only check; verify all pass.

## 5. Integration

- [x] 5.1 Push the branch and verify both CI jobs are green.

## Workflow follow-up

- Archive `add-one-step-install` and sync the `gui-application` spec after CI is green and the user confirms.
