# Tasks

## 1. Row summary

- [x] 1.1 Add a helper that formats `Status (version)` with the version chosen by status, and unit-test all four states including missing versions.
- [x] 1.2 Render sidebar rows as one text column: source slug on top and the summary subtitle below; remove the right-aligned status suffix and verify the list still selects, searches, and updates.
- [x] 1.3 Update any E2E assertions that depended on the removed suffix label and verify the full WayDriver run passes.

## 2. Docs and integration

- [x] 2.1 Update the README GUI description for the single-column sidebar summary and verify the documented behavior matches the UI.
- [ ] 2.2 Run formatting, clippy, workspace tests, the E2E, `openspec validate "simplify-sidebar-rows" --strict`, then push and verify both CI jobs.

## Workflow follow-up

- Archive `simplify-sidebar-rows` and sync the `gui-application` spec after CI is green and the user confirms.
