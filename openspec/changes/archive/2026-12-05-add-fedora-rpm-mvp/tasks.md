# Tasks

## 1. Workspace and foundations

- [x] 1.1 Create the Cargo workspace with `crates/relget-core` and `crates/relget-cli`, wire the CLI binary, and verify `cargo build` succeeds.
- [x] 1.2 Define core domain types (app, source config, release, asset, host profile, selection policy) with serde support and verify they compile and deserialize a sample release fixture.
- [x] 1.3 Add a typed error enum with user-facing messages and distinct exit codes (usage, unsupported host, rate limit, resolution, package-manager failure) and verify each maps to the expected code in unit tests.
- [x] 1.4 Add XDG path resolution for config/data, create the SQLite schema and migration for `apps`, `releases`, and `installs`, and verify a fresh database initializes and reopens cleanly.
- [x] 1.5 Add an advisory file lock around state mutations and verify a second simulated process cannot mutate concurrently in a test.

## 2. GitHub release source

- [x] 2.1 Implement the GitHub releases client with optional `GITHUB_TOKEN`, pagination of the first releases page, and `LC_ALL`-independent JSON parsing; verify against a recorded fixture and a local mock server.
- [x] 2.2 Normalize GitHub payloads into domain releases (excluding drafts, capturing tag, date, prerelease, asset name/URL/size/digest) and verify a fixture with mixed drafts and prereleases maps correctly.
- [x] 2.3 Add ETag/`If-None-Match` caching per app and verify a `304` reuses the cache without a new payload and a rate-limit response produces the rate-limit error while keeping the cache.
- [x] 2.4 Implement release selection (newest stable by date, optional prereleases) and verify stable, prerelease-enabled, and empty-repository cases with fixtures.

## 3. Fedora RPM asset selection

- [x] 3.1 Implement the pure `select_asset` function and verify fixtures for host architecture, `noarch`, rejection of `.src.rpm`, `-debuginfo`, `-debugsource`, and foreign-distro markers.
- [x] 3.2 Add the deterministic tie-break (Fedora-tagged, then generic, then lexicographic) and verify repeated runs and shuffled asset order produce the same choice.
- [x] 3.3 Add the per-app override regex and verify single-match selection, zero-match error, and multiple-match error that lists available asset names.
- [x] 3.4 Implement host detection from `/etc/os-release` and `uname -m` and verify Fedora x86_64/aarch64, non-Fedora, and RPM-OSTree (`/run/ostree-booted`) cases.

## 4. RPM metadata, version comparison, and verification

- [x] 4.1 Implement `rpmvercmp` over EVR (epoch, version, release) and verify against a vector table covering epochs, tildes, prerelease strings, and differing segment counts.
- [x] 4.2 Add `rpm -qp --qf` and `rpm -q --qf` wrappers for package name and EVR, and verify parsing against real RPMs in a Fedora integration test.
- [x] 4.3 Add `rpm --checksig` reporting and GitHub asset digest handling, including local sha256 computation and change detection for the same EVR; verify warning (not block) on unsigned/`NOKEY` and no key import occurs.
- [x] 4.4 Verify the update decision uses RPM EVR ordering and returns "up to date" for equal or older candidates in unit tests.

## 5. dnf5 adapter, plan, and package operations

- [x] 5.1 Add a command runner that sets `LC_ALL=C`, captures stdout/stderr, and never prompts; verify with fake `dnf5`/`rpm` scripts on `PATH`.
- [x] 5.2 Implement the install/remove preview via `dnf5 ... --assumeno`, render package metadata, dependencies, conflicts, and signature status, and verify no system change occurs and preview failure aborts.
- [x] 5.3 Implement confirmation with `--yes` override and verify declining leaves state and system unchanged.
- [x] 5.4 Implement install and upgrade through `dnf5` with sudo escalation for the package step only, record package/EVR/transaction id on success, and verify a simulated failure records nothing and surfaces the error.
- [x] 5.5 Implement removal through `dnf5` and verify successful removal forgets the app while a failed removal keeps it tracked.
- [x] 5.6 Verify the tool refuses to run when the invoking user is root and escalates only the package-manager command.

## 6. App registry and CLI

- [x] 6.1 Implement add/list/forget with duplicate and malformed-reference rejection and verify the registry persists policy across process restarts.
- [x] 6.2 Implement `relget resolve` to print release and asset details without downloading and verify it performs no network write or install.
- [x] 6.3 Wire `add`, `list`, `resolve`, `check`, `upgrade`, `remove`, and `untrack` commands and verify human output for tracked, installed, up-to-date, and update-available states.
- [x] 6.4 Add `--json` output for `list`, `resolve`, and `check` and verify it parses as valid JSON for each state.
- [x] 6.5 Write the README with installation, the supported Fedora target, command examples, and the trust model, and verify each documented command runs as written on Fedora.
- [x] 6.6 Implement `relget install <source-or-app>` as add-if-absent plus the normal upgrade path, rolling back a newly added app when the install is declined or fails, and verify success, failure rollback, and decline rollback with CLI tests.
- [x] 6.7 Document `relget install` in the README and verify the documented one-step command works.

## 7. Integration and safety checks

- [x] 7.1 Verify the unsupported-host guard blocks before any download on a simulated non-Fedora and RPM-OSTree host.
- [x] 7.2 Run an end-to-end add/resolve/install/check/upgrade/remove against a real GitHub RPM on Fedora and verify rpm owns the package and state is consistent after each step.
- [x] 7.3 Verify rate-limit and network-failure paths leave cached data intact and produce the documented errors.
- [x] 7.4 Document known limitations (no rollback, distro may supersede upstream packages, unsigned vendor RPMs) and verify the README warnings match observed behavior.

## Workflow follow-up

- Archive the change after review and successful end-to-end verification.
