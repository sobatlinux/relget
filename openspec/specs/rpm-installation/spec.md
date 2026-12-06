# rpm-installation Specification

## Purpose

Applies and inspects RPM package changes on traditional Fedora through dnf5, so the system package database remains authoritative for files, dependencies, and removal.

## Requirements

### Requirement: Require a supported host
The system SHALL verify before any download or package change that the host is traditional Fedora with `dnf5` and `rpm` available. It SHALL refuse RPM-OSTree/Atomic systems and other distributions with an actionable message.

#### Scenario: Supported Fedora host
- **WHEN** the host is traditional Fedora with dnf5 and rpm
- **THEN** the system proceeds with resolution and installation

#### Scenario: Immutable or non-Fedora host
- **WHEN** the host is RPM-OSTree/Atomic or not Fedora
- **THEN** the system exits non-zero with an explanation and makes no changes

### Requirement: Preview the transaction before changing the system
The system SHALL produce an install plan for a local RPM that includes the package name, version, architecture, signature and checksum status, dependencies to be installed, and any packages that would be upgraded, removed, or conflict. The preview SHALL not change the system.

#### Scenario: Show a plan
- **WHEN** the user requests installation of a resolved RPM
- **THEN** the system displays the plan and waits for confirmation

#### Scenario: Missing dependency
- **WHEN** the package requires a dependency that no enabled repository provides
- **THEN** the preview reports the unresolvable dependency and the install does not proceed

### Requirement: Confirm before any root-level change
The system SHALL require explicit confirmation before installing, upgrading, or removing a package, and SHALL allow a non-interactive override for scripts. Declining SHALL leave the system unchanged.

#### Scenario: User declines
- **WHEN** the user declines the confirmation prompt
- **THEN** no package operation runs and the tracked state is unchanged

### Requirement: Install a local RPM through dnf5
The system SHALL run as the invoking user and escalate only the package-manager operation. On confirmation it SHALL install the RPM through `dnf5`, record the resulting package name, version, and transaction identifier on success, and record nothing on failure while surfacing the package manager's error output.

#### Scenario: Successful install
- **WHEN** the user confirms a valid RPM
- **THEN** dnf5 installs it, the package identity is recorded, and the app is reported as installed

#### Scenario: Package manager failure
- **WHEN** dnf5 fails during the transaction
- **THEN** the system reports the failure, does not record an installation, and leaves tracking intact

### Requirement: Read installed state and compare with RPM version rules
The system SHALL query the installed package for its name and epoch, version, and release, and SHALL compare versions using RPM version ordering rather than semantic versioning.

#### Scenario: Compare a candidate version
- **WHEN** the selected upstream package version is compared with the installed version
- **THEN** the result follows RPM ordering, including epoch and release handling

### Requirement: Report no update when the candidate is not newer
The system SHALL treat an application as up to date when the selected package version is equal to or not newer than the installed version under RPM ordering, and SHALL not reinstall it.

#### Scenario: Same version
- **WHEN** the selected release resolves to the installed package version
- **THEN** `check` reports no update and `upgrade` performs no installation

### Requirement: Upgrade an installed application
The system SHALL upgrade an installed application by resolving the tracked release, previewing the transaction, and installing the newer package through dnf5 under the same confirmation and failure rules as a first install.

#### Scenario: Newer release available
- **WHEN** the tracked release resolves to a package newer than the installed version
- **THEN** the system previews and, on confirmation, installs the upgrade and updates the recorded version

### Requirement: Uninstall through dnf5
The system SHALL uninstall a tracked package through `dnf5` by package name after confirmation, and SHALL forget the application only after the package is removed successfully.

#### Scenario: Successful removal
- **WHEN** the user confirms removal of an installed app
- **THEN** dnf5 removes the package and the app is forgotten

#### Scenario: Removal failure
- **WHEN** dnf5 fails to remove the package
- **THEN** the system reports the failure and keeps the app tracked

### Requirement: Report verification status without importing keys
The system SHALL report checksum availability and the result of RPM signature checking, and SHALL NOT import signing keys automatically. An unsigned or unknown-key package SHALL be shown as a warning in the plan.

#### Scenario: Unsigned package
- **WHEN** the resolved RPM has no verifiable signature
- **THEN** the plan shows a warning and the system does not import a key

### Requirement: Install a source in one step
The system SHALL accept a GitHub source or an already-tracked application and ensure the latest compatible RPM is installed. A newly added source SHALL remain tracked only when the install completes or the package is already up to date; a declined or failed first install SHALL remove the newly added tracking.

#### Scenario: New source installs successfully
- **WHEN** the user runs `relget install github:owner/repo` and confirms
- **THEN** the application is tracked and the package is installed

#### Scenario: Declined first install is rolled back
- **WHEN** the user declines confirmation for a newly added source
- **THEN** the application is removed from the catalog and no package is installed

#### Scenario: Failed first install is rolled back
- **WHEN** resolution, download, or dnf5 fails for a newly added source
- **THEN** the application is removed from the catalog and no package is changed

#### Scenario: Existing tracking survives a failure
- **WHEN** install fails for an application that was already tracked
- **THEN** the application remains tracked for a retry

#### Scenario: Already up to date
- **WHEN** the resolved package is not newer than the installed version
- **THEN** the system reports it is up to date and performs no installation

### Requirement: Compare the exact candidate RPM version
The system SHALL compare the installed package EVR with the candidate RPM's EVR read from the asset header when header metadata is available. When header metadata is unavailable, it SHALL fall back to the release tag and warn that the comparison is approximate. Header metadata SHALL NOT replace full-file checksum or signature verification before installation.

#### Scenario: Tag differs from the package version
- **WHEN** the release tag differs from the RPM version and header metadata is available
- **THEN** the update decision uses the RPM EVR, not the tag

#### Scenario: Newer candidate
- **WHEN** the candidate RPM EVR is newer than the installed EVR
- **THEN** `check` reports an update available

#### Scenario: Equal candidate
- **WHEN** the candidate RPM EVR equals the installed EVR
- **THEN** `check` reports up to date even if the release tag differs

#### Scenario: Header metadata unavailable
- **WHEN** the candidate header cannot be read
- **THEN** the system falls back to tag comparison and warns that the result is approximate

#### Scenario: Install still verifies the full file
- **WHEN** the user installs a package whose header was read from a prefix
- **THEN** the full file's checksum and signature are still verified before installation

### Requirement: Support polkit escalation for GUI frontends
The system SHALL support a `pkexec`/polkit escalation path in addition to sudo. The CLI SHALL continue to use sudo and refuse to run as root before escalating; the GUI SHALL use pkexec and SHALL NOT prompt for or store a password.

#### Scenario: CLI uses sudo
- **WHEN** the CLI performs a package change
- **THEN** it escalates through sudo as before

#### Scenario: GUI uses pkexec
- **WHEN** the GUI performs a package change
- **THEN** it invokes dnf5 through pkexec and the system polkit agent collects authorization

#### Scenario: No password is passed
- **WHEN** a GUI operation escalates
- **THEN** no password is placed in the command line, environment, or application state

#### Scenario: Authorization cancelled
- **WHEN** the user cancels the polkit prompt
- **THEN** the operation fails with an error and no state is recorded

#### Scenario: Root guard remains for sudo
- **WHEN** the CLI is run as root
- **THEN** it still refuses to escalate through sudo
