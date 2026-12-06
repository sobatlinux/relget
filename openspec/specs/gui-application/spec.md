# gui-application Specification

## Purpose

Native libadwaita desktop frontend over the shared relget core for managing tracked applications and package operations.

## Requirements

### Requirement: Show tracked applications
The system SHALL show every tracked application with its source, upstream version, installed version, and status, and SHALL show an empty state when none are tracked.

#### Scenario: Populated list
- **WHEN** the user opens the application with tracked apps
- **THEN** each app appears with its source, upstream and installed versions, and status

#### Scenario: Empty state
- **WHEN** no apps are tracked
- **THEN** the window shows an empty state with an add action

#### Scenario: Status values
- **WHEN** an app is up to date, has an update, is not installed, or has unknown state
- **THEN** the row shows the corresponding status

### Requirement: Add a source
The system SHALL provide a dialog accepting a GitHub source, an optional asset override, and a prerelease option. It SHALL report validation and duplicate errors inline and SHALL refresh the list after a successful add.

#### Scenario: Valid source added
- **WHEN** the user submits a valid GitHub source
- **THEN** the app is added and appears in the list

#### Scenario: Invalid source rejected
- **WHEN** the user submits a malformed source
- **THEN** the dialog shows a validation error and adds nothing

#### Scenario: Duplicate rejected
- **WHEN** the user submits a source that is already tracked
- **THEN** the dialog reports that it is already tracked

### Requirement: Check applications
The system SHALL let the user check one application or all applications and update the displayed status without blocking the window.

#### Scenario: Check all
- **WHEN** the user starts a check for all apps
- **THEN** the rows update as each app is checked

#### Scenario: Check one
- **WHEN** the user checks a single app
- **THEN** only that row's state is refreshed

#### Scenario: Check error
- **WHEN** a check fails for an app
- **THEN** the app's error is shown without discarding other results

### Requirement: Prepare, confirm, and execute installs
The system SHALL resolve and download the candidate, show the package, EVR, verification warnings, and transaction preview, require confirmation, and then execute the installation while reporting progress.

#### Scenario: Plan preview
- **WHEN** the user starts an install or upgrade
- **THEN** the plan is shown with package, EVR, verification warnings, and the dnf preview

#### Scenario: Confirmation cancelled
- **WHEN** the user cancels the plan dialog
- **THEN** no package operation runs and tracking is unchanged

#### Scenario: Install succeeds
- **WHEN** the user confirms the plan
- **THEN** the package is installed, the app is refreshed, and the recorded version is updated

#### Scenario: Install fails
- **WHEN** the package operation fails
- **THEN** an error is shown and the app remains tracked

### Requirement: Remove with confirmation
The system SHALL require confirmation before removing a package and SHALL forget the application only after a successful removal.

#### Scenario: Removal confirmed
- **WHEN** the user confirms removal
- **THEN** the package is removed and the app is forgotten

#### Scenario: Removal cancelled
- **WHEN** the user cancels removal
- **THEN** the package and tracking are unchanged

#### Scenario: Removal fails
- **WHEN** dnf5 fails to remove the package
- **THEN** the app remains tracked and the error is shown

### Requirement: Show progress without freezing
The system SHALL display download progress and streamed transaction output while operations run off the UI thread, and the window SHALL remain responsive.

#### Scenario: Download progress
- **WHEN** an asset downloads
- **THEN** the UI shows bytes or a percentage until completion

#### Scenario: Transaction output
- **WHEN** dnf5 runs
- **THEN** its output appears in the progress view as it streams

#### Scenario: UI stays responsive
- **WHEN** a long operation is running
- **THEN** the window can still be redrawn and the operation can be observed
