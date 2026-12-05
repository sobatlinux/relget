# Proposal

## Why

The Euro-Office end-to-end run exposed two gaps. relget only learns the RPM package name after it installs something, so a package installed manually outside relget is reported as "not installed". And `check` compares the GitHub release tag with the installed RPM, rather than the actual candidate RPM EVR, so it can disagree with `upgrade`.

Both are solved by reading the RPM header from a small prefix of the selected asset. The repository also has no CI, so regressions in this area are currently caught only by hand.

## What Changes

- Read package name, epoch, version, release, and architecture from a **bounded prefix** of the selected RPM asset, using an HTTP range request where supported and a bounded read when it is not.
- On `check`, discover the package name when an app has none, persist it, query the RPM database, and report the installed version.
- Compare the installed EVR with the **candidate RPM's EVR from its header**, not the release tag. Fall back to the tag with a warning when header metadata is unavailable.
- Cache header metadata per asset in SQLite (schema migration v2).
- Keep header metadata advisory: full SHA-256 and `rpm --checksig` verification still run before installation.
- Add GitHub Actions CI: formatting and clippy, plus tests on a Fedora container with `dnf5` and `rpm`.

Out of scope for this change: download/install progress events, cache cleanup, `--json` for mutating commands, GUI, and additional package formats.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `release-sources`: add the ability to read RPM header metadata from a bounded prefix of an asset without downloading the payload.
- `app-registry`: add recognition of packages already installed outside relget by discovering and persisting their package name.
- `rpm-installation`: compare the exact candidate RPM EVR from header metadata instead of the release tag.

## Impact

- `relget-core`: download (prefix fetch), rpm (header metadata), domain (asset metadata), state (schema v2 + metadata cache), and check logic.
- `relget-cli`: `check`/`list` output and warnings; no breaking command changes.
- `.github/workflows/ci.yml`: new CI workflow.
- Local SQLite schema gains an `asset_metadata` table; existing databases migrate in place.
