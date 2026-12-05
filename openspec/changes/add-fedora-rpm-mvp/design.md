# Design

## Context

Greenfield project; the repository contains only OpenSpec scaffolding. The change defines a CLI-only MVP for traditional Fedora. See `proposal.md` for motivation and `specs/` for the behavioral contract.

Constraints that shape the approach:

- The host is Fedora 41+ where `dnf5` is the default package manager; `rpm` is always present.
- Installation must stay system-owned: `rpm`/`dnf5` own files and dependencies, so there is no custom file manifest and no rollback machinery.
- Upstream source is GitHub only for this change.
- The eventual product has a libadwaita GUI, so the core must be frontend-agnostic even though only the CLI ships now.

## Goals / Non-Goals

**Goals:**

- A `relget-core` crate with no CLI or UI dependencies: sources, selection, state, and the dnf5/rpm adapter.
- Deterministic, fixture-testable asset selection and version comparison.
- Safe install/upgrade/remove flow with preview, confirmation, and no state recorded on failure.
- Clean seam so PackageKit, a GUI, AppImage/Flatpak, and other sources can be added later without reworking the core.

**Non-Goals:**

- Dependency resolution of our own; dnf5 does it.
- File-level ownership tracking; the RPM database owns files.
- Background daemon, timers, notifications, or automatic updates.
- Supporting RPM-OSTree, non-Fedora distros, or dnf4-only Fedora releases.
- Hosting or mirroring artifacts.

## Decisions

### Rust workspace with a frontend-agnostic core

`crates/relget-core` holds domain types, GitHub source, resolvers, SQLite state, and the system adapter. `crates/relget-cli` is a thin clap frontend. Dependencies: `reqwest` (rustls), `serde`/`serde_json`, `rusqlite` (bundled), `clap`, `thiserror`, `sha2`, `url`, `fs2` for a state lock, `directories` for XDG paths.

*Alternatives:* Go (weaker libadwaita bindings for the planned GUI), Python (fastest prototype, poor single-binary distribution). Rust keeps the core reusable by the future GTK frontend.

### Native `dnf5`/`rpm` execution, not PackageKit

All package operations shell out to `dnf5` and `rpm`. This gives real dependency resolution for local RPMs, transaction previews, and actionable errors, and needs no daemon. The CLI runs as the invoking user and escalates only the `dnf5` invocation (`sudo dnf5 ...`). PackageKit is deferred and, if added, becomes an optional adapter for the GUI.

*Alternatives:* PackageKit primary (inconsistent `install-local`, weak preview, daemon dependency); libdnf bindings (fast but tightly coupled to dnf internals and hard to test).

### RPM database is the source of truth; no file manifest

State records only the mapping needed to re-find the package: app id, upstream source/policy, resolved package name, last installed EVR, and the last dnf transaction id. Removal and version queries go through `rpm`/`dnf5`. If a file is deleted or modified, `rpm -V`/reinstall handles it, not us.

*Why:* system ownership was the point of this direction; a parallel manifest would drift and create unsafe deletes.

### Two-level version model

- **Upstream selection:** newest non-prerelease by publication date (or newest including prereleases when enabled). This is deliberately date-based because upstream tags are inconsistent.
- **Package comparison:** RPM EVR (`epoch:version-release`) ordering, implemented as a small `rpmvercmp` in core and unit-tested against known vectors.

The selected release is only an update if its resolved package EVR is newer than the installed EVR. Comparing upstream tags with semver is not used for the update decision.

*Alternatives:* `rpmdev-vercmp` (extra package, not guaranteed installed); shelling to `rpm --eval` Lua (fragile quoting). Reading the installed EVR still uses `rpm -q --qf`.

### GitHub REST with conditional requests

Use `GET /repos/{owner}/{repo}/releases?per_page=30`, send `If-None-Match` with the stored ETag, and treat `304` as "cache is current". Store the response validator and payload per app. A token is read from `GITHUB_TOKEN` only (no plaintext config in this change); 403/429 with an exhausted limit yields a distinct error.

*Alternatives:* GraphQL (batching not needed at this scale), HTML scraping (fragile).

### Asset selection as a pure function

`select_asset(release, host, policy) -> Result<Asset>` with no I/O. Rules: `.rpm` only; arch in {`x86_64`, `aarch64`, `noarch`} matched to the host (`uname -m`); reject `.src.rpm`, `-debuginfo`, `-debugsource`, and assets tagged for foreign families (`el\d`, `rhel`, `centos`, `suse`, `opensuse`). Among survivors, prefer Fedora-tagged names, then generic, then lexicographic order so the result is stable. A per-app override regex is applied first and must match exactly one asset.

*Alternatives:* user-supplied globs only (poor default UX); first-match-by-order (non-deterministic across releases).

### State in SQLite, one connection, file-locked

Tables: `apps` (id, source kind/config, policy, package name, installed EVR, last check, etag), `releases` (app id, tag, published, prerelease, assets JSON, fetched at), `installs` (app id, EVR, rpm path, dnf transaction id, installed at). An advisory lock (`fs2`) is taken for mutations so CLI and a future GUI cannot interleave.

*Alternatives:* JSON files (poor concurrency/query), TOML desired-state manifest (good later, not needed for the imperative MVP).

### Preview using dnf5, with confirmation as the real gate

The plan runs `dnf5 install --assumeno <rpm>` (and `dnf5 remove --assumeno <pkg>`) and surfaces the raw transaction summary, plus `rpm -qp` metadata and `rpm --checksig`. Because `--assumeno` output is human-oriented, the parser is best-effort and never the safety mechanism: installation always requires explicit confirmation (or `--yes`). If preview itself fails, no install is attempted.

*Alternatives:* reimplementing dependency resolution (out of scope); `--downloadonly` (doesn't show removals/conflicts as clearly).

### One-step install composes add and upgrade

`relget install <source-or-app>` looks up an existing tracked app first; if none matches, it parses the argument as a GitHub source and records it, then runs the normal resolve/download/preview/install path. If the app was created by this invocation and the operation is declined or fails before completion, the catalog record is removed again. An app that was already tracked is never removed because of a failed install. Rollback touches only the catalog, never the RPM database.

*Alternatives:* keeping the source tracked after a declined first install (surprising for a one-shot command); a separate pending state (more machinery than this MVP needs).

### Verification without trust-on-first-use keys

Report: GitHub asset `digest` (sha256) when present, locally computed sha256, and `rpm --checksig` output. Never import keys. Unsigned/`NOKEY` is a warning in the plan, not a hard block, because most upstream RPMs are not signed with an imported Fedora-trusted key. Store the observed sha256 for the installed EVR and warn if it changes for the same EVR.

### Host guard is explicit

Detect via `/etc/os-release` (`ID`/`ID_LIKE` contains `fedora`), presence of `dnf5` and `rpm`, and absence of `/run/ostree-booted`. Non-Fedora or immutable hosts fail before any download with a message explaining the supported target.

## Risks / Trade-offs

- **Upstream RPM may require packages Fedora does not ship** → dnf5 fails; show its output, record nothing. Do not attempt to work around it.
- **Package-name collision with a Fedora package** (installing upstream `foo` that the distro also ships) → include vendor/version from `rpm -qp` in the plan and warn when a package of the same name is already installed, but do not block.
- **`dnf5` CLI output varies across Fedora versions** → require Fedora 41+, use `LC_ALL=C` and `--queryformat` for data, treat human output as display-only, and keep an integration test matrix on current Fedora.
- **A later distro update can supersede the upstream package** → out of scope to hold; surface drift in `check`/`list` and document that the distro may take over.
- **No rollback** → keep the downloaded RPM and report the dnf transaction id so `dnf5 history undo` is possible manually.
- **Signature warnings are noisy** for unsigned vendor RPMs → warning-only, explicit confirmation, and a documented trust model ("you trust the vendor's HTTPS origin").
- **GitHub rate limits** (60/h unauthenticated) → ETag reuse, optional token, on-demand checks only in this change.

## Migration Plan

Greenfield: no data migration. Ship as a single `relget` binary (cargo build/install). State is created on first `add` under `$XDG_DATA_HOME/relget`. Rollback is deleting the binary and state directory; it does not touch packages, which remain owned by rpm/dnf. Removing the tool does not uninstall tracked software.

## Open Questions

- Whether Fedora 40 and earlier (dnf4) need support; deferred, the MVP targets 41+.
- Where to store an optional GitHub token once a GUI exists (Secret Service vs config); `GITHUB_TOKEN` is sufficient now.
- Whether to expose `untrack` separately from `remove`; behavior is specified, CLI surface can be decided during implementation.
