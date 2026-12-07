# release-packaging Specification

## Purpose

Builds and publishes installable Relget RPMs from release tags so Fedora users can install the CLI and GUI without a Rust or GTK development toolchain.

## Requirements

### Requirement: Build installable RPMs from a release tag
The system SHALL build one source RPM from each `v*` release tag. The build SHALL produce a `relget` CLI package and a `relget-gui` package, both carrying the tag version. The CLI package SHALL install `/usr/bin/relget`. The GUI package SHALL install `/usr/bin/relget-gui`, the desktop entry, the hicolor app icon, and the AppStream metadata. License and README files SHALL be installed.

#### Scenario: Tagged build produces both packages
- **WHEN** the release workflow builds tag `v0.1.0`
- **THEN** it produces `relget-0.1.0-1.fc45.x86_64.rpm` and `relget-gui-0.1.0-1.fc45.x86_64.rpm`

#### Scenario: GUI package carries desktop integration
- **WHEN** `relget-gui` is installed
- **THEN** `/usr/bin/relget-gui`, the desktop entry, the hicolor icon, and the AppStream file exist in their standard system locations

### Requirement: Target Fedora 45 on x86_64
Packages SHALL be built against Fedora 45 and SHALL declare support for Fedora 45 on x86_64 only. The release SHALL NOT claim support for earlier Fedora releases or other architectures.

#### Scenario: Install on the supported host
- **WHEN** a user installs the RPM on Fedora 45 x86_64
- **THEN** both packages install without unresolved dependencies and `relget --version` reports the release version

#### Scenario: Unsupported host is not advertised
- **WHEN** release notes list system requirements
- **THEN** they name Fedora 45 x86_64 and do not claim earlier Fedora or other architectures

### Requirement: Reject version mismatches before publishing
The release workflow SHALL require the tag, the Cargo workspace version, and the RPM spec version to match. A mismatch SHALL fail the workflow before any release asset is published.

#### Scenario: Matching versions proceed
- **WHEN** tag `v0.1.0`, Cargo version `0.1.0`, and spec version `0.1.0` agree
- **THEN** the build continues

#### Scenario: Mismatched versions fail
- **WHEN** the tag version differs from the Cargo or spec version
- **THEN** the workflow fails before publishing any asset

### Requirement: Validate packages before publishing
Before publishing, the workflow SHALL install the built RPMs in a clean Fedora 45 environment, run `relget --version`, validate the desktop entry and AppStream metadata, and verify that both binaries and all data files are present. Any failure SHALL block the release.

#### Scenario: Valid packages pass validation
- **WHEN** both RPMs install and the validation commands succeed
- **THEN** the workflow proceeds to publish

#### Scenario: Broken package blocks release
- **WHEN** an RPM fails to install or a validation command fails
- **THEN** no release assets are published

### Requirement: Publish RPMs and checksums on the GitHub release
On success, the workflow SHALL attach both RPMs and a `SHA256SUMS` file to the GitHub release for the tag. It SHALL NOT publish to Fedora repositories, COPR, or other distribution channels.

#### Scenario: Assets are attached
- **WHEN** the release workflow succeeds for `v0.1.0`
- **THEN** the GitHub release contains both RPMs and `SHA256SUMS`

#### Scenario: No external channel
- **WHEN** a release is published
- **THEN** no Fedora repository, COPR project, or other package channel is updated

### Requirement: Disclose unsigned packages
While the RPMs are unsigned, the release notes and README SHALL identify them as unsigned and SHALL explain how to verify `SHA256SUMS`. Signing MAY be added later without renaming the packages.

#### Scenario: Unsigned release is disclosed
- **WHEN** a user reads the release notes or README for an unsigned build
- **THEN** they are told the RPMs are unsigned and how to verify their checksums

### Requirement: Install valid project metadata
The installed AppStream metadata SHALL validate successfully and SHALL identify the application as Relget by SobatLinux, with homepage, bug tracker, and MIT license information.

#### Scenario: AppStream validation succeeds
- **WHEN** `appstreamcli validate` runs against the installed metainfo file
- **THEN** validation succeeds without errors

#### Scenario: Identity is present
- **WHEN** the AppStream metadata is read
- **THEN** it names Relget, SobatLinux, the project homepage, the issue tracker, and the MIT license
