# Design

## Context

See `proposal.md` - Why. The workspace already builds `relget` (no GTK linkage) and `relget-gui` (GTK4/libadwaita). Desktop integration lives in `data/`, and CI runs tests in `fedora:latest` but never produces an installable artifact. Fedora 45 x86_64 is the chosen baseline.

The GUI escalates through `pkexec`, so the package needs `polkit` (which provides `pkexec`) but no custom polkit policy or helper.

## Goals / Non-Goals

**Goals:**

- One source RPM producing separate `relget` and `relget-gui` binary packages.
- Tag-driven, repeatable GitHub release with validated RPMs and checksums.
- Standard Fedora install layout and metadata.

**Non-Goals:**

- Fedora repositories, COPR, or other distribution channels.
- RPM signing, aarch64, or multi-release matrices.
- Vendored dependencies or offline builds.
- Automatic version bumping or changelog generation.

## Decisions

### Single spec file with two subpackages

Create `packaging/relget.spec` with a main `relget` package and a `relget-gui` subpackage.

- `relget` installs `/usr/bin/relget` and requires `dnf5`, `rpm`, and `sudo`.
- `relget-gui` installs `/usr/bin/relget-gui`, the desktop entry, the hicolor icon, and the metainfo file. It requires `gtk4`, `libadwaita`, `polkit`, `dnf5`, and `rpm`.
- `relget-gui` does **not** require `relget`; both binaries embed `relget-core`, so a GUI-only install is valid.
- The license file is installed in both packages; the README lives in the main package with `%doc`.

Alternative: one package with both binaries. Rejected because servers and CLI-only users would unnecessarily install GTK4 and libadwaita.

### Build with cargo, not rust-packaging macros

The spec runs `cargo build --release --locked` in `%build` with `BuildRequires: cargo rust gcc make gtk4-devel libadwaita-devel`.

Alternative: Fedora's `rust-packaging` macros with a vendored crate tarball. Rejected for the first release: it adds vendor-tarball plumbing that only pays off for Fedora/COPR submission, which is out of scope. The trade-off is that the build needs network access to fetch crates; `Cargo.lock` plus `--locked` keeps dependency versions fixed. If Relget later targets COPR, switch to vendored sources then.

### Tag-driven GitHub Actions workflow

Add `.github/workflows/release.yml`, triggered by `push` on tags matching `v*`, with `contents: write` permission and a `fedora:45` container.

Steps:

1. Install build and validation tools (`cargo rust gcc make rpm-build dnf5 rpm gtk4-devel libadwaita-devel appstream desktop-file-utils`).
2. Verify tag, Cargo workspace version, and spec version agree.
3. Create `relget-<version>.tar.gz` with `git archive --prefix=relget-<version>/`.
4. Build with `rpmbuild -ba packaging/relget.spec`.
5. Install both RPMs in the clean container and run the validation checks.
6. Write `SHA256SUMS` and attach the RPMs plus checksums to the GitHub release.

Use `softprops/action-gh-release` to create or update the release for the tag.

### Validation gate inside the same container

Before publishing:

- `dnf install -y dist/x86_64/*.rpm`
- `relget --version` matches the tag version
- `/usr/bin/relget-gui` and the desktop, icon, and metainfo files exist
- `desktop-file-validate` on the installed desktop entry
- `appstreamcli validate` on the installed metainfo file

The container is disposable, so installing locally does not hide missing dependencies.

### Package metadata

Set `%global debug_package %{nil}`; Rust release binaries do not benefit from a debuginfo subpackage here. Use `ExclusiveArch: x86_64` and `Release: 1%{?dist}` for `fc45` naming.

Fix `data/io.github.sobatlinux.Relget.metainfo.xml`:

- Replace deprecated `developer_name` with `<developer id="io.github.sobatlinux"><name>SobatLinux</name></developer>`.
- Add `<url type="bugtracker">https://github.com/sobatlinux/relget/issues</url>`.
- Keep the canonical `System;PackageManager;` desktop categories; adding `Settings` would introduce a second main category and a stronger validation hint.

### Unsigned first release

Build unsigned RPMs and publish `SHA256SUMS`. Document in README and release notes that the packages are unsigned and how to verify them. Keep artifact names stable so signing can be added later without renaming.

## Risks / Trade-offs

- **Fedora 45 only excludes older users.** → Document the baseline and revisit a build matrix after the first release.
- **Unsigned RPMs trigger dnf warnings.** → Publish checksums and a clear note; signing is a follow-up.
- **Network fetch during the RPM build reduces reproducibility.** → `Cargo.lock` and `--locked`; vendor later if COPR is pursued.
- **Building as root in the container.** → The container is disposable and never reused; artifacts are copied out.
- **Missing AppStream screenshots produce info-level validation output.** → Accept infos for 0.1.0; treat errors as blocking.
- **GUI built against Fedora 45 GTK.** → The package is intentionally scoped to Fedora 45.

## Migration Plan

No data or runtime migration. Release `v0.1.0` manually after the workflow lands, then verify the attached assets install on a Fedora 45 machine.
