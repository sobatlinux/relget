# Proposal

## Why

The CLI output uses fixed `  ` separators and inconsistent labels. `list` and `check` drift out of alignment as values change, and single-result commands each use their own phrasing. DNF-style output is easier to scan because it computes column widths and keeps related fields together.

## What Changes

- Add a shared human-output layer:
  - **Aligned tables** for multi-row results (`list`, `check`, `upgrade`).
  - **Aligned field blocks** for single-record results (`add`, `install`, `resolve`, `remove`, `untrack`, `cache`).
- Use friendly application names (`owner/repo#selector`) in human output; keep full ids in JSON.
- Shorten checked timestamps in tables.
- Color status/action cells only on a TTY, respecting `NO_COLOR`.
- Keep every `--json` output unchanged.
- Keep progress, warnings, and errors on stderr; results stay on stdout.
- Document the output shape and update CLI tests.

Out of scope: changing JSON fields, command semantics, progress rendering, or adding a full TUI table framework.

## Capabilities

### New Capabilities

- `cli-presentation`: human-readable CLI result formatting: tables, field blocks, color, and empty/no-op states.

### Modified Capabilities

None. JSON machine output is unchanged.

## Impact

- `crates/relget-cli`: a small `output` module, command result formatting, tests.
- `unicode-width` dependency for correct column padding.
- README examples/output description.
