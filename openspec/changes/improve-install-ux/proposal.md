# Proposal

## Why

Two long operations are currently opaque: a 328 MiB download and a multi-GiB `dnf5` transaction show nothing until they finish. Cached RPMs accumulate with no way to inspect or reclaim the space. And while `list`/`resolve`/`check` support JSON, the commands that change state do not, so they are awkward to script.

Now that detection and CI are stable, close these UX and automation gaps.

## What Changes

- Add a **frontend-agnostic progress sink** to the core: download bytes/total and streamed `dnf5` transaction lines.
- Render download progress and transaction output on **stderr** from the CLI, with a no-op sink when progress is not wanted.
- Add `relget cache list` and `relget cache clean` to inspect and reclaim cached RPM/partial-download files safely.
- Add `--json` to `install`, `upgrade`, `remove`, and `cache`; stdout contains one JSON document, while prompts, progress, and diagnostics go to stderr.
- Keep existing install/remove semantics and the existing `list`/`resolve`/`check` JSON unchanged.

Out of scope: GUI, resumable downloads, background timers, cache retention policies, AppImage/Flatpak, and additional package formats.

## Capabilities

### New Capabilities

- `progress-reporting`: download and package-manager progress delivered through a caller-provided sink, without the core writing to a terminal.
- `cache-management`: inspect and clean the local downloaded-RPM cache without touching installed packages.
- `machine-output`: stable JSON output for mutating commands with strict stdout/stderr separation.

### Modified Capabilities

None. The installer's observable install/remove behavior is unchanged; progress is additive.

## Impact

- `relget-core`: download (chunked progress), command execution (streamed output), a new progress abstraction, and a new cache module.
- `relget-cli`: progress rendering, `cache` subcommands, JSON flags and outcome structs, prompts moved to stderr.
- No local schema changes.
- CI continues to run fmt, clippy, and tests on Fedora; new tests cover progress, cache safety, and JSON purity.
