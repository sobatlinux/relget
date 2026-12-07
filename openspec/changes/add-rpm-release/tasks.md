# Tasks

## 1. Package metadata and spec

- [x] 1.1 Update `data/io.github.sobatlinux.Relget.metainfo.xml` to the `<developer id="io.github.sobatlinux"><name>SobatLinux</name></developer>` form and add the issue-tracker URL, keeping the canonical desktop categories; verify with `appstreamcli validate data/io.github.sobatlinux.Relget.metainfo.xml` and `desktop-file-validate data/io.github.sobatlinux.Relget.desktop`.
- [x] 1.2 Add `packaging/relget.spec` with `relget` and `relget-gui` subpackages, `ExclusiveArch: x86_64`, `%global debug_package %{nil}`, and the install layout for binaries, desktop entry, icon, metainfo, and license in both packages plus README in the main package; verify `rpmspec -q --qf '%{name} %{version}\n' packaging/relget.spec` lists both packages in a Fedora 45 container.
- [x] 1.3 Add `packaging/check-version.sh` that compares a `v*` tag, the Cargo workspace version, and the spec version; verify it accepts `v0.1.0` with matching versions and exits non-zero for a mismatched tag.
- [x] 1.4 Build the source tarball and RPMs in a `fedora:45` container; verify `rpm -qpl` lists the expected paths and `dnf install` succeeds on a clean container.

## 2. Release workflow

- [x] 2.1 Add `.github/workflows/release.yml` triggered by `v*` tags with `contents: write`; run the version check, source tarball, `rpmbuild`, and the install validation before any upload; verify the workflow YAML parses and the version-check step behaves correctly for matching and mismatched tags.
- [ ] 2.2 Add `SHA256SUMS` generation and upload both RPMs plus the checksum file to the GitHub release using `softprops/action-gh-release`; verify a real tag run attaches exactly those assets.
- [x] 2.3 Document the RPM install command, Fedora 45 x86_64 baseline, unsigned-package caveat, and checksum verification in the README; verify the documented commands match the artifact names produced by the build.

## 3. Validation script

- [x] 3.1 Add `packaging/validate-rpm.sh` that installs the built RPMs in a clean Fedora 45 container, checks `relget --version`, verifies both binaries and data files, and runs `desktop-file-validate` and `appstreamcli validate`; verify it passes against the built RPMs and fails when an expected file is removed.

## 4. First release

- [ ] 4.1 Confirm the workspace, spec, and metainfo versions are `0.1.0`, update the metainfo release date if needed, run the full test suite, and commit; verify `cargo test --all`, `cargo fmt --all -- --check`, and `cargo clippy --all-targets -- -D warnings` pass.
- [ ] 4.2 Push tag `v0.1.0` and verify the release workflow succeeds and the GitHub release contains both RPMs and `SHA256SUMS`.
- [ ] 4.3 Install the published RPMs on Fedora 45, run `relget --version`, launch the GUI, and verify the checksum instructions in the README work as written.

## Workflow follow-up

- Archive `add-rpm-release` and sync the `release-packaging` spec after CI and the first release are verified.
