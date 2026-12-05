# relget

Track upstream GitHub releases and install or update the matching Fedora RPM through `dnf5`, while letting RPM keep ownership of the package.

Think "Obtainium for Linux", starting narrow: **GitHub releases + traditional Fedora RPMs**.

## Status

Early development. The design and task breakdown are complete in OpenSpec; implementation has not started.

## Scope (current)

- **Fedora 41+** (traditional Workstation/Server, `dnf5` + `rpm`)
- **GitHub releases** only
- **RPM** only
- System-owned installs: `rpm`/`dnf5` own files and dependencies; relget tracks upstream versions

Not yet: GUI, AppImage, Flatpak, `.deb`, PackageKit, other release sources, background updates, RPM-OSTree/Atomic, non-Fedora distros.

## Planning

The full proposal, design, specs, and tasks live in:

```
openspec/changes/add-fedora-rpm-mvp/
```

Key documents:

- `proposal.md` — why and what
- `design.md` — technical decisions (native `dnf5`, RPM EVR comparison, asset selection)
- `specs/` — behavior contracts for `app-registry`, `release-sources`, `rpm-installation`
- `tasks.md` — implementation checklist

## Development

The Cargo workspace is not scaffolded yet. Once it is:

```sh
cargo build --release
cargo test
```

## License

MIT. See [LICENSE](LICENSE).
