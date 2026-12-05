# Proposal

## Why

Fedora users who want software distributed outside Fedora's repositories (Docker, VS Code, GitHub CLI, vendor tools, etc.) currently do it by hand: watch an upstream release page, pick the right RPM asset, verify it, and run `dnf install ./file.rpm`. There is no Obtainium-like tool that tracks upstream releases and updates system-owned RPMs.

`relget` closes that gap on Fedora: it discovers upstream releases, selects the correct RPM for the machine, and hands installation to `dnf5`, so RPM still owns files, dependencies, and removal. `relget` only owns the upstream-version tracking that the distro package manager does not do.

## What Changes

- Introduce a Rust CLI, `relget`, with commands to add, install, list, resolve, check, upgrade, remove, and untrack tracked applications.
- Add a **release source** layer for GitHub releases that resolves release assets and caches responses with ETag conditional requests.
- Add **Fedora RPM asset selection**: filter by architecture, reject source/debug/foreign-distro artifacts, and allow a per-app override.
- Add **version tracking**: choose the upstream release to follow (stable/beta, newest by release date) and compare it against the installed RPM version using RPM version semantics.
- Add an **installation layer** that previews the `dnf5` transaction, installs a downloaded RPM through `dnf5`, records the resulting package identity, and removes packages through `dnf5`.
- Add a **local state store** for tracked apps, upstream release cache, and observed system package state. It does not record a file manifest: the RPM database remains authoritative.
- Add **verification reporting**: show checksum availability, `rpm --checksig` result, and require explicit confirmation before a root-level package change. No automatic key import.
- Support only traditional Fedora (Workstation/Server, `dnf5`, Fedora 41+). Detect and refuse RPM-OSTree/Atomic systems with a clear message.

Out of scope for this change: GUI, AppImage, Flatpak, `.deb`, PackageKit, third-party repo management, non-Fedora distributions, other release sources (GitLab, Codeberg/Forgejo, generic scrapers), background timers/notifications, and rollback guarantees.

## Capabilities

### New Capabilities

- `app-registry`: the persisted catalog of tracked applications and their upstream/observed state, including the `add`/`list`/`remove` lifecycle and per-app source, asset, and channel configuration.
- `release-sources`: querying GitHub releases, normalizing releases and assets, caching responses, selecting a Fedora-compatible RPM asset, and choosing the release to track.
- `rpm-installation`: previewing, installing, upgrading, and removing system RPM packages through `dnf5`, reading installed package state from RPM, and guarding root-level changes with verification and confirmation.

### Modified Capabilities

None. This is the initial capability set; no existing specs are affected.

## Impact

- New code: a Rust Cargo workspace with `crates/relget-core` (domain, sources, state, RPM/dnf adapter) and `crates/relget-cli` (argument parsing and output).
- New local state under the user's XDG data/config directories (SQLite).
- Runtime dependencies: `dnf5` and `rpm` on the host; `sudo` or Polkit for package changes; network access to upstream sources (GitHub token optional but recommended for rate limits).
- No existing project code or specs are modified.
