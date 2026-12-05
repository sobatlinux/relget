# Design

## Context

Today `check` selects the release and asset, then compares the release tag with the installed RPM. The package name is learned only after relget installs a package, so an app installed manually is reported as "not installed". The Euro-Office run and a manually installed `gh` both exposed this. See `proposal.md` for motivation and the delta specs for behavior.

Constraints:

- An RPM header is at the start of the file; `rpm -qp` reads metadata from a 64 KiB prefix (verified locally with both a small and a 219 MiB RPM).
- GitHub asset URLs redirect to a CDN, so range support must be treated as best-effort.
- Header metadata is unauthenticated until the full file is verified; it is for discovery and comparison only.
- Existing SQLite databases must migrate in place.

## Goals / Non-Goals

**Goals:**

- Discover package name/EVR/arch from a bounded prefix, without the payload.
- Detect packages installed outside relget and persist their name.
- Use the exact candidate EVR for `check`, with an explicit fallback.
- Add CI that runs formatting, clippy, and tests on Fedora.

**Non-Goals:**

- Progress reporting, cache cleanup, `--json` for mutating commands, GUI.
- Parsing RPM headers in Rust; `rpm -qp` remains the parser.
- Verifying signatures or payloads from the prefix.

## Decisions

### Bounded prefix fetch using Range

Request `Range: bytes=0-262143` (256 KiB) and read at most that many bytes, regardless of whether the server answers `206`, ignores the range and returns `200`, or redirects. Stream into a temporary `.rpm` file, then run the existing `rpm -qp --qf` metadata query on it.

Why a temporary file: `rpm -qp` already handles the RPM format, including epochs and release strings. A Rust header parser would duplicate a complex, evolving format for no benefit.

Prefix size: 256 KiB covers ordinary headers. If parsing fails, retry once at 1 MiB, then fall back. Do **not** run `rpm --checksig` on a prefix: payload digests are expected to be BAD on a truncated file, and a prefix cannot prove authenticity.

*Alternatives:* full download (hundreds of MB just to check), Rust header parser (high maintenance), `rpm -qp` on a streaming pipe (rpm expects a seekable file for some queries).

### Cache metadata per asset

Add `asset_metadata` keyed by `(app_id, asset_url)` with package name, epoch/version/release, arch, asset size, and fetch time. On lookup, require the size to match; if it does not, refetch. Asset URLs include the version/tag, so a new release gets a new row.

Schema v2 adds the table and sets `PRAGMA user_version = 2`; existing databases migrate on open and the old code can still read the rest of the schema.

*Alternatives:* keying by asset name (names like `tool.rpm` can be reused across releases), storing metadata inside `assets_json` (harder to query and migrate).

### Discovery and exact comparison

`check` flow:

1. Fetch releases (existing cache/ETag behavior).
2. Select release and asset.
3. Load cached metadata; otherwise fetch the prefix and persist it.
4. If the app has no `package_name`, store the header's package name.
5. Query the installed EVR by package name.
6. Compare the installed EVR with the header EVR.
7. If metadata is unavailable: for a known package name, fall back to the tag and warn; for an unknown package name, report `unknown` rather than `not installed`.

`list` stays offline. It uses cached asset metadata when available, otherwise the tag, and keeps `unknown` when the installed state cannot be determined.

`UpdateStatus` gains `Unknown`; JSON adds `"unknown"`. This is additive for a 0.x tool.

### Trust boundary

The prefix is advisory. The full file is still downloaded for installation and still passes SHA-256 comparison (when a digest is published) and `rpm --checksig` before `dnf5` runs. No signature or key decision is made from the prefix.

### CI on Fedora

`.github/workflows/ci.yml` has two jobs:

- **fmt + clippy** on the official Rust image, installing the `rustfmt` and `clippy` components.
- **test** on `fedora:latest`, installing `cargo`, `rust`, `gcc`, `dnf5`, and `rpm`, then running `cargo test`.

The Fedora container is required because the runtime tests exercise `rpm`/`dnf5` and `supported_host` skips elsewhere. Tests that need a cached RPM already skip when none exists.

## Risks / Trade-offs

- **CDN ignores Range** → we still read only the prefix and close the response; worst case is one capped transfer.
- **Header larger than 256 KiB** → one retry at 1 MiB, then fall back to the tag with a warning.
- **`rpm -qp` behavior on a prefix changes** → fallback keeps `check` usable; installation is unaffected.
- **Stale metadata cache** → key includes the asset URL and we validate the size; a changed asset refetches.
- **Header fetch adds latency to the first check per asset** → cached per asset; repeated checks are cheap.
- **CI container lacks a cached RPM** → optional tests skip; the core and CLI tests still run.
- **New `unknown` status** → additive JSON value; document it.

## Migration Plan

Open a v1 database, create `asset_metadata`, set `user_version = 2`. No existing tables or rows change. Rolling back to an older binary leaves the extra table unused; there is no destructive migration.

## Open Questions

- Whether `list` should ever trigger a header fetch. Proposed: no; keep it offline and let `check` discover.
- Whether to expose the prefix size as configuration. Proposed: no for this change.
