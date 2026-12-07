# Tasks

## 1. Output layer

- [x] 1.1 Add `crates/relget-cli/src/output.rs` with borderless `Table` and aligned `Fields` renderers, ANSI styles, `unicode-width` padding, and `color_enabled`; verify unit tests cover plain/colored output and Unicode width.
- [x] 1.2 Add the `unicode-width` dependency to `relget-cli` and verify the CLI builds.

## 2. Tables

- [x] 2.1 Convert `relget list` to the APPLICATION/STATUS/UPSTREAM/INSTALLED/CHECKED table with friendly names, short checked timestamps, status color, and the existing empty state; verify `list --json` is unchanged.
- [x] 2.2 Convert `relget check` to the APPLICATION/STATUS/UPSTREAM/INSTALLED/ASSET table with status color and stderr warnings; verify `check --json` is unchanged.
- [x] 2.3 Convert `relget upgrade` human output to the APPLICATION/ACTION/PACKAGE/VERSION/TRANSACTION table while preserving progress and plan output; verify `upgrade --json` is unchanged.

## 3. Field blocks

- [x] 3.1 Convert `add`, `install`, `resolve`, `remove`, `untrack`, and `cache` human results to aligned field blocks with consistent labels and success/no-op states; verify JSON and confirmation prompts are unchanged.
- [x] 3.2 Ensure piped output is plain and `NO_COLOR`/non-TTY removes ANSI, while TTY output colors headers/status; verify with unit tests and CLI integration output.

## 4. Tests and docs

- [x] 4.1 Update CLI integration tests for table headers, field labels, empty/no-op states, and JSON stability; verify the full CLI test suite passes.
- [x] 4.2 Update the README with example `list`/`check` table output and the color/JSON behavior; verify the documented commands still run.

## 5. Integration

- [ ] 5.1 Run formatting, clippy, workspace tests, `openspec validate "improve-cli-output" --strict`, and the GUI E2E; verify all pass.
- [ ] 5.2 Push and verify both CI jobs.

## Workflow follow-up

- Archive `improve-cli-output` and sync the `cli-presentation` spec after CI is green and the user confirms.
