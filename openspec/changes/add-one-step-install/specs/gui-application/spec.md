# Spec Delta

## MODIFIED Requirements

### Requirement: Add a source
The system SHALL provide an Install Application dialog accepting a GitHub source, an optional asset override, and a prerelease option. Install SHALL be the primary and default action; Track Only SHALL be the secondary action. It SHALL report validation and duplicate errors inline and SHALL refresh the list after a successful add.

#### Scenario: Valid source added
- **WHEN** the user submits a valid GitHub source with Install or Track Only
- **THEN** the app is added and the requested install or tracking action starts

#### Scenario: Invalid source rejected
- **WHEN** the user submits a malformed source
- **THEN** the dialog shows a validation error and adds nothing

#### Scenario: Duplicate rejected
- **WHEN** the user submits a source that is already tracked with Track Only
- **THEN** the dialog reports that it is already tracked

#### Scenario: Existing source reused for Install
- **WHEN** the user submits a source that is already tracked with Install
- **THEN** the system uses the existing tracking instead of reporting a duplicate

#### Scenario: Cancel add
- **WHEN** the user cancels the add dialog
- **THEN** no source is added and the list is unchanged

### Requirement: Prepare, confirm, and execute installs
The system SHALL resolve and download the candidate, show the package, EVR, verification warnings, and transaction preview, require confirmation, and then execute the installation while reporting progress. The plan SHALL remain visible for inspection until the user confirms or cancels.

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

#### Scenario: Already up to date
- **WHEN** the resolved package is not newer than the installed version
- **THEN** the system reports it is up to date and performs no installation

### Requirement: Act on an application from its detail view
The system SHALL expose Install or Update as the primary action in the application detail view, and SHALL expose Check for Updates, Copy Source, Stop Tracking, and Remove Application in a Manage group. Stop Tracking SHALL keep the package installed; Remove Application SHALL uninstall it and keep its confirmation.

#### Scenario: Primary action reflects status
- **WHEN** the application is not installed or has an update
- **THEN** the primary action offers Install or Update respectively

#### Scenario: Up-to-date application
- **WHEN** the application is up to date
- **THEN** the primary action is disabled or hidden

#### Scenario: Check from detail
- **WHEN** the user chooses Check for Updates from the Manage group
- **THEN** only that application is checked and its detail refreshes

#### Scenario: Copy source
- **WHEN** the user chooses Copy Source from the Manage group
- **THEN** the application's source identifier is copied to the clipboard

#### Scenario: Stop tracking from detail
- **WHEN** the user chooses Stop Tracking from the Manage group
- **THEN** a confirmation is shown before tracking is removed

#### Scenario: Remove from detail
- **WHEN** the user chooses Remove Application from the Manage group
- **THEN** the removal confirmation is shown before any package change

## ADDED Requirements

### Requirement: Install directly from the add flow
The add dialog SHALL offer Install as the primary action. Install SHALL add the source if it is not tracked, then resolve, download, and show the plan without requiring a separate check. A newly added source SHALL be removed if the install fails, is already up to date, or is cancelled before confirmation; an already-tracked source SHALL remain.

#### Scenario: New source installs directly
- **WHEN** the user enters a new GitHub source and chooses Install
- **THEN** the plan is prepared and shown without a separate check step

#### Scenario: Existing tracked source
- **WHEN** the user chooses Install for an already-tracked source
- **THEN** the existing app is used and the plan is prepared

#### Scenario: New source failure
- **WHEN** installing a newly added source fails before or during the package change
- **THEN** the error is shown and the new source is removed from tracking

#### Scenario: New source already up to date
- **WHEN** a newly added source resolves to a package that is already up to date
- **THEN** the system reports it and removes the new source from tracking

#### Scenario: New source cancelled
- **WHEN** the user cancels the plan for a newly added source before confirming
- **THEN** no package operation runs and the new source is removed from tracking

### Requirement: Stop tracking without removing the package
The system SHALL let the user stop tracking an application without uninstalling its package, after confirmation. The installed package SHALL remain installed and the application SHALL be removed from the tracked list.

#### Scenario: Stop tracking confirmed
- **WHEN** the user confirms Stop Tracking
- **THEN** the application is removed from the list and its package remains installed

#### Scenario: Stop tracking cancelled
- **WHEN** the user cancels Stop Tracking
- **THEN** tracking and the package are unchanged

#### Scenario: Tracked-only application
- **WHEN** the user stops tracking an application that has no recorded package
- **THEN** only the tracking entry is removed

### Requirement: Explain system authorization waits
The system SHALL show a waiting-for-authorization state while a privileged operation awaits the system polkit agent, and SHALL explain that the prompt is system-owned and that relget never handles the password. It SHALL NOT attempt to replace or customize the system prompt. When dnf output begins, the state SHALL switch to Installing or Removing. The removal dialog SHALL NOT show an empty package summary.

#### Scenario: Install waits for authorization
- **WHEN** the user confirms an install and the system is waiting for authorization
- **THEN** the dialog shows "Waiting for system authorization…" with a password hint

#### Scenario: Removal waits for authorization
- **WHEN** the user confirms a removal and the system is waiting for authorization
- **THEN** the dialog shows the same authorization hint and no empty Package group

#### Scenario: Authorization completes
- **WHEN** dnf starts producing output
- **THEN** the step changes to Installing or Removing

#### Scenario: System-owned prompt
- **WHEN** the system polkit agent prompts for authentication
- **THEN** relget leaves the system prompt unchanged and does not read or store the password
