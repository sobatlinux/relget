# Design

## Context

Downloads use `io::copy` with no feedback, `dnf5` output is captured and discarded, cached RPMs have no management command, and only read commands emit JSON. See `proposal.md` and the delta specs for the required behavior.

## Goals / Non-Goals

**Goals:**

- A core progress sink usable by the CLI now and a GUI later.
- Chunked download progress with known or unknown totals.
- Streamed `dnf5` transaction lines without losing the transaction id or failure detail.
- Safe cache inspection and cleaning.
- JSON output for mutating commands with clean stdout.

**Non-Goals:**

- Resumable downloads, background jobs, cache retention policies.
- Changing install/remove semantics or the RPM ownership model.
- GUI progress widgets in this change.

## Decisions

### Progress sink in the core

Add:

```rust
pub trait Progress {
    fn download(&mut self, downloaded: u64, total: Option<u64>);
    fn transaction_line(&mut self, line: &str);
}

pub struct NoProgress;
```

Core operations accept a `&mut dyn Progress` (or a generic `P: Progress`) and never write to stdout. The CLI supplies a stderr renderer; JSON mode supplies `NoProgress`. This keeps terminal formatting out of the core and gives the future GUI a direct event source.

*Alternatives:* printing from the core (couples it to a terminal), a callback closure (harder to store in a struct), a channel-only API (more machinery than a synchronous operation needs).

### Chunked download with progress

Read the response in 64 KiB chunks and call `download(downloaded, total)` after each chunk. `total` comes from `Content-Length`, falling back to the release asset size; it is `None` when neither is known. Write through a `.part` file and rename on success, as today. The no-progress wrapper keeps the existing `download` signature.

### Streamed command execution

Add `command::run_streaming(program, args, on_line)`:

- Spawn with piped stdout/stderr and stdin null.
- Reader threads drain both pipes and send tagged lines over an `mpsc` channel.
- The caller forwards lines to the progress sink and accumulates the full text.
- On exit, join the readers and return the status plus accumulated output.

Concurrent readers avoid the classic pipe-buffer deadlock. `dnf5` previews stay captured (they are short); install/remove use streaming and keep parsing the transaction id from the accumulated text.

### CLI rendering

`StderrProgress` implements `Progress`:

- Download: when stderr is a terminal (`std::io::IsTerminal`), update a `\r` line with percentage; otherwise print a line at coarse intervals (for example every 10% or 1 MiB). Always end with a newline.
- Transaction: `eprintln!` each line.
- JSON mode: use `NoProgress` and suppress human output; prompts and errors go to stderr.

Prompts move to stderr in all modes, which keeps stdout clean for JSON without changing interactive behavior.

### Cache management

New `cache` module:

- `inspect(dir)` walks only direct entries and reports regular file count and total bytes.
- `clean(dir)` removes regular files only, including `.part` files; it skips symlinks and subdirectories and never recurses.
- Both return a `CacheReport { files, bytes }`.

The CLI exposes `relget cache list` and `relget cache clean`. There is no automatic retention policy yet; explicit cleaning is predictable and avoids surprising deletions.

*Alternatives:* automatic pruning by age/count (needs a policy decision), deleting recursively (unsafe), delegating to dnf (does not know relget's cache layout).

### JSON mutation outcomes

Define one outcome shape:

```json
{
  "id": "github:owner/repo",
  "action": "installed | upgraded | up_to_date | skipped | removed",
  "package": "tool",
  "evr": "2.0-1",
  "transaction_id": "42"
}
```

- `install`: one object.
- `upgrade`: one array, including up-to-date/skipped apps.
- `remove`: one object.
- `cache list`/`cache clean`: one report object.

`UpgradeResult` grows to carry the package, EVR, and transaction id so the array can be built. Completed outcomes are collected and printed once at the end; per-app errors go to stderr. A single-app failure prints no JSON. A partially successful multi-app upgrade prints the valid array and exits non-zero.

Prompts and progress are stderr-only, so stdout always parses.

## Risks / Trade-offs

- **Pipe deadlock** → read stdout and stderr concurrently; test with a fake script that writes to both.
- **Progress noise in non-interactive logs** → coarse periodic lines, no `\r`, and a no-op sink for JSON/tests.
- **Cache deletion safety** → `symlink_metadata`, regular files only, no recursion, and only under the configured cache directory.
- **Transaction id lost while streaming** → accumulate all lines and parse the same way as before.
- **Partial JSON** → buffer outcomes; print once; errors only on stderr.
- **TTY detection differences** → rendering uses `IsTerminal`; tests exercise the non-TTY path.

## Migration Plan

No schema or command-breaking changes. Existing JSON for `list`/`resolve`/`check` stays as-is. Rollback is removing the new commands/flags.

## Open Questions

- Cache retention policy (keep last N, max size) — intentionally deferred.
- Resumable downloads — deferred.
- Whether to show a final download summary line on TTYs — can be decided during implementation.
