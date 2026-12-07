# Proposal

## Why

Relget currently ships only as source. Users must install Rust, GTK4, and libadwaita development packages and build it themselves, which makes the first run harder and leaves no verifiable artifact for a release. A tag-driven RPM gives Fedora users an installable package that matches the documented requirements.

## What Changes

- Add `packaging/relget.spec` building two binary packages from one source RPM:
  - `relget`: the CLI, requiring `dnf5`, `rpm`, and `sudo`.
  - `relget-gui`: the GTK4/libadwaita frontend plus the desktop entry, hicolor icon, and AppStream metadata; requires `gtk4`, `libadwaita`, `polkit`, `dnf5`, and `rpm`.
- Target Fedora 45 on x86_64 for the first release. Build in a Fedora 45 container and validate installation there.
- Add a `v*` tag release workflow that:
  - verifies the tag matches the Cargo and spec versions,
  - builds the source tarball and RPMs,
  - installs the RPMs in a clean Fedora 45 container and runs the binaries,
  - validates the desktop entry and AppStream metadata,
  - publishes the RPMs and `SHA256SUMS` to the GitHub release.
- Keep RPMs unsigned for the first release and publish SHA-256 checksums.
- Install `/usr/bin/relget`, `/usr/bin/relget-gui`, the desktop entry, icon, metainfo, license, and README in their standard Fedora locations.
- Update AppStream metadata to the current developer element and add a bug tracker URL.
- Update the README to document the RPM installation path, Fedora 45 baseline, and unsigned-artifact caveat.

## Capabilities

### New Capabilities

- `release-packaging`: build, validate, and publish installable Relget RPMs from a release tag.

### Modified Capabilities

None. Runtime application behavior is unchanged.

## Impact

- New `packaging/relget.spec` and release workflow.
- New `release-packaging` spec.
- `data/io.github.sobatlinux.Relget.metainfo.xml`, `.github/workflows/`, and README.
- No changes to CLI/GUI behavior, state schema, or runtime dependencies beyond package metadata.
