<p align="center">
  <img src="data/io.github.sobatlinux.Relget.svg" width="96" alt="Relget icon">
</p>

<h1 align="center">Relget</h1>

<p align="center">
  <a href="https://github.com/sobatlinux/relget/actions/workflows/ci.yml">
    <img src="https://github.com/sobatlinux/relget/actions/workflows/ci.yml/badge.svg" alt="CI">
  </a>
</p>

Track upstream GitHub releases and install or update the matching **Fedora RPM** through `dnf5`, while letting RPM keep ownership of the package.

Think "Obtainium for Linux", starting narrow: **GitHub releases + traditional Fedora RPMs**.

## Status

Working CLI: `add`, `install`, `list`, `resolve`, `check`, `upgrade`, `remove`, `untrack`, `cache`.

Native GTK4/libadwaita GUI: adaptive application list and detail view, add/check, plan preview, install/upgrade/remove, progress, and polkit-based authorization.

`check` reads a bounded RPM header prefix, so it can recognize packages installed outside relget and compare the exact RPM EVR instead of the release tag.

Downloads and `dnf5` transactions stream progress to stderr. `install`, `upgrade`, `remove`, and `cache` support `--json` for scripting, and `relget cache` manages downloaded files.

Not implemented yet: AppImage, Flatpak, `.deb`, PackageKit, other release sources, background update checks.

## Requirements

- **Fedora 45 x86_64** for the published RPMs (traditional Workstation/Server, not RPM-OSTree/Atomic). Source builds may work on other releases, but release artifacts target Fedora 45 x86_64.
- `dnf5` and `rpm`
- `sudo` for CLI install/remove, or **polkit** for the GUI — relget never handles a password
- Network access to GitHub (`GITHUB_TOKEN` is optional but recommended for rate limits)
- GTK4 and libadwaita development packages to build the GUI: `gtk4-devel libadwaita-devel`

## Install

Prebuilt RPMs are attached to GitHub Releases under `relget-<version>-1.fc45.x86_64.rpm` and `relget-gui-<version>-1.fc45.x86_64.rpm`.

Download both RPMs and `SHA256SUMS` into the same directory, verify the checksums, then install:

```sh
sha256sum -c SHA256SUMS
sudo dnf install ./relget-*.rpm ./relget-gui-*.rpm
```

Install only the CLI:

```sh
sudo dnf install ./relget-[0-9]*.rpm
```

Install only the desktop GUI:

```sh
sudo dnf install ./relget-gui-*.rpm
```

The RPMs are currently **unsigned**, so `dnf` may report that OpenPGP checks were skipped. Verify `SHA256SUMS` before installing.

## Build

```sh
cargo build --release
./target/release/relget --help
```

Install the CLI:

```sh
cargo install --path crates/relget-cli
```

Build and run the native GUI:

```sh
cargo run -p relget-gui
```

The GUI uses the system polkit agent (`pkexec`) for install/remove. While the
polkit agent prompts, the install dialog shows a waiting-for-authorization
state. The prompt wording belongs to the system polkit agent, not relget.
Desktop integration files are in `data/` (`io.github.sobatlinux.Relget.desktop`,
icon, metainfo). Flatpak is not supported.

The window is an adaptive master-detail layout: the application list and
search live in the sidebar, and the selected application opens a detail page
with its status, source, package, upstream/installed/candidate versions, and
last check. Sidebar rows use one text column: the source name on top and a
`Status (version)` summary below, for example `Up to date (9.3.8)` or
`Update available (9.4.0)`. Install or Update is the primary action; Check for
Updates, Copy Source, Stop Tracking, and Remove Application are in a Manage
group on the detail page. Stop Tracking keeps the installed package; Remove
Application uninstalls it and stops tracking. On narrow windows the detail page
is pushed over the list with back navigation. Check warnings appear in a
dismissible banner, and progress for downloads and `dnf5` runs is shown in a
single install dialog with expandable transaction preview and log sections.

The `+` button opens **Install Application**. **Install** is the primary
action: it adds the repository if needed and goes straight to the install plan,
without a separate check. **Track Only** adds the repository without
installing. A source added only for an install is removed again if the install
fails, is already up to date, or is cancelled before confirmation.

The dialog also accepts an optional **Release Tag**. It is exact by default; a
trailing `*` means “newest tag with this prefix.” The same repository can be
tracked more than once, for example `ente/ente#auth-v4*` and
`ente/ente#photos-v1*`. An exact tag selector still respects the prerelease
option.

The primary menu has Check All, Keyboard Shortcuts, About, and Quit. Keyboard
shortcuts:

| Action | Shortcut |
|---|---|
| Install or track application | `Ctrl+N` |
| Search | `Ctrl+F` |
| Check all | `Ctrl+R` |
| Check selected | `Ctrl+Shift+R` |
| Copy source | `Ctrl+Shift+C` |
| Remove selected | `Ctrl+Shift+Delete` |
| Keyboard shortcuts | `Ctrl+?` |
| Quit | `Ctrl+Q` |

## Usage

```sh
# Track a repository. This does not install anything.
relget add github:cli/cli

# Track a component prefix: the newest auth-v4.* release. Quote the target
# because `#` starts a shell comment. Multiple selectors are separate apps.
relget add 'github:ente/ente#auth-v4*'
relget add 'github:ente/ente#photos-v1*'

# Pin an exact tag instead:
relget add 'github:ente/ente#auth-v4.4.27'

# The same selector can be supplied separately:
relget add github:ente/ente --tag 'auth-v4*'

# Add a source if needed, then install or upgrade it in one step.
# If you decline or the install fails, a newly added source is removed again.
relget install github:cli/cli
relget install 'github:ente/ente#auth-v4*'

# JSON for scripting: stdout is one JSON document; prompts/progress go to stderr.
relget install github:cli/cli --json --yes

# Show the release and RPM asset that would be used. Nothing is downloaded.
relget resolve cli/cli

# Compare the tracked upstream release with what RPM has installed.
# Reads a small RPM header prefix to detect manual installs and exact versions.
relget check
relget list

# Install or upgrade. Installs if the package is not present yet.
relget upgrade cli/cli

# Uninstall through dnf5, then forget the app.
relget remove cli/cli

# Stop tracking without touching the installed package.
relget untrack cli/cli

# Inspect or reclaim downloaded RPMs. Installed packages are never touched.
relget cache list
relget cache clean
```

`list`, `resolve`, `check`, `install`, `upgrade`, `remove`, and `cache` support `--json`.

Human output uses borderless, content-sized columns. `list`, `check`, and
`upgrade` print a table with an uppercase header row:

```text
APPLICATION           STATUS      UPSTREAM      INSTALLED  CHECKED
cli/cli               up to date  2.63.2        2.63.2-1   2026-12-07 02:03Z
ente/ente#auth-v4*    up to date  auth-v4.4.27  4.4.27-1   2026-12-07 02:09Z
```

Single-result commands (`add`, `install`, `resolve`, `remove`, `untrack`, and
`cache`) print an aligned `Label  Value` block instead:

```text
Application  ente/ente#auth-v4*
Release      auth-v4.4.27 (2026-11-19T05:30:35Z)
Asset        ente-auth-v4.4.27-x86_64.rpm
URL          https://github.com/ente/ente/releases/download/auth-v4.4.27/ente-auth-v4.4.27-x86_64.rpm
Size         26.4 MiB
Digest       published
```

Status and action cells are colored only when stdout is a terminal. Piped or
redirected output is plain, `NO_COLOR` disables color, and `--json` output is
unchanged: one JSON document, with no tables or ANSI escapes.

Selecting a different asset or allowing prereleases:

```sh
relget add github:owner/repo --asset 'x86_64\.rpm$' --prerelease
```

## How it works

1. Read the tracked GitHub repository's releases.
2. Pick the newest stable release by publication date (or the newest release when prereleases are enabled).
3. Pick the `.rpm` asset that matches the host architecture, rejecting source, debug, and foreign-distribution builds.
4. Read the RPM header from a bounded prefix (`Range` request) to get the package name, EVR, and architecture. This detects packages installed outside relget and makes `check` compare the exact RPM version. The metadata is cached per asset.
5. Download the full RPM only when installing, compare the SHA-256 with the digest GitHub publishes when present, and report `rpm --checksig`. Download progress is streamed to stderr.
6. Show the `dnf5` transaction preview and ask for confirmation.
7. Run `dnf5 install` (or `dnf5 remove`) while streaming its output. RPM owns the files, dependencies, and removal; relget records only the upstream/installed version mapping.

## Trust model

- Downloads use the HTTPS URL GitHub publishes.
- Header metadata is **advisory**. It is used for discovery and version comparison, but the full file is still checksum- and signature-checked before installation.
- If the release asset has a **published digest**, the local SHA-256 must match or the install is refused.
- `rpm --checksig` is reported. An unsigned package or an unimported `NOKEY` is a **warning**, not a hard block.
- relget **never imports signing keys**.
- `dnf5` is invoked with `--setopt=localpkg_gpgcheck=0` for local files so it cannot prompt to import a key behind relget's back; signature reporting is relget's job.
- Installing a vendor RPM runs its maintainer scripts as root. You are trusting the vendor's release.

## Known limitations

- **No rollback.** The downloaded RPM is kept in the cache and the dnf transaction id is reported, but there is no automatic revert.
- A later **distro repo update can supersede** the vendor package. relget surfaces drift in `list`/`check` but does not hold packages.
- Only GitHub + RPM are supported. AppImage, Flatpak, `.deb`, and background timers are out of scope for this MVP.
- **RPM-OSTree/Atomic hosts are refused** before any download or change.
- If the RPM header cannot be read (network, unusual header size, or an unsupported asset), `check` falls back to the release tag and warns that the comparison is approximate. An app with no known package name is reported as `unknown` rather than `not installed`.
- Asset selection is heuristic; use `--asset` when a release has several plausible RPMs.
- Downloads are not resumable, and the cache has no automatic retention policy; use `relget cache clean` to reclaim space.
- Progress is rendered on stderr. In `--json` mode it is suppressed so stdout stays machine-readable.

## Development

```sh
cargo fmt --all -- --check
cargo clippy --all-targets -- -D warnings
cargo test
```

CI runs formatting and clippy, plus the test suite on a Fedora container with `dnf5` and `rpm`.

### Headless GUI test

The excluded `crates/relget-gui-tests` crate drives the real GUI with
[WayDriver](https://waydriver.io) in a headless Mutter session. It uses a mock
GitHub server and a fake `dnf5`, so it never changes host packages.

```sh
cargo build -p relget-gui
cargo run --manifest-path crates/relget-gui-tests/Cargo.toml
```

To exercise the real tracked state read-only, the `real_check` binary opens the
normal relget data directory, selects the tracked EuroOffice entry, and runs a
check. It does not install or remove packages:

```sh
cargo run --manifest-path crates/relget-gui-tests/Cargo.toml --bin real_check
```

It needs Mutter, PipeWire, WirePlumber, AT-SPI, D-Bus, and the GStreamer
PipeWire plugin. On Fedora:

```sh
sudo dnf install gstreamer1-devel gstreamer1-plugins-base-devel \
  gstreamer1-plugins-base gstreamer1-plugins-good pipewire-gstreamer \
  mutter pipewire wireplumber at-spi2-core dbus
```

Behavior contracts live in `openspec/specs/`; active and archived change plans live in `openspec/changes/`.

## AI assistance

Relget was developed with assistance from AI coding tools, including code
generation, review, and documentation. The maintainer reviews and tests every
change; AI output is not treated as authoritative.

## License

MIT. See [LICENSE](LICENSE).
