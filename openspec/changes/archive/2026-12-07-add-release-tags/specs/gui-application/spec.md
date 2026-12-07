# Spec Delta

## MODIFIED Requirements

### Requirement: Show tracked applications
The system SHALL show every tracked application in a selectable list with its source and tag when present, plus a single summary line containing its status and the version relevant to that status, and SHALL show an empty state when none are tracked. Selecting an application SHALL show its detail view with upstream and installed versions.

#### Scenario: Populated list
- **WHEN** the user opens the application with tracked apps
- **THEN** each app appears with its source and a single status-and-version summary

#### Scenario: Tagged app identity
- **WHEN** an app is tracked with a release tag
- **THEN** the list shows `owner/repo#tag` so it is distinct from other tags of the same repository

#### Scenario: Up-to-date summary
- **WHEN** an app is up to date
- **THEN** the summary reads "Up to date" with the installed version

#### Scenario: Update summary
- **WHEN** an update is available
- **THEN** the summary reads "Update available" with the new upstream version

#### Scenario: Not-installed summary
- **WHEN** the app is not installed
- **THEN** the summary reads "Not installed" with the candidate version

#### Scenario: Unknown summary
- **WHEN** the app's state is unknown
- **THEN** the summary reads "Unknown", including the upstream version when it is known

#### Scenario: Empty state
- **WHEN** no apps are tracked
- **THEN** the window shows an empty state with an install action

#### Scenario: Status values
- **WHEN** an app is up to date, has an update, is not installed, or has unknown state
- **THEN** the summary uses the corresponding status

#### Scenario: Select an application
- **WHEN** the user selects an application in the list
- **THEN** the detail view for that application is shown

### Requirement: Add a source
The system SHALL provide an Install Application dialog accepting a GitHub source, an optional tag selector (exact, or a prefix ending in `*`), an optional asset override, and a prerelease option. Install SHALL be the primary and default action; Track Only SHALL be the secondary action. It SHALL report validation and duplicate errors inline and SHALL refresh the list after a successful add.

#### Scenario: Valid source added
- **WHEN** the user submits a valid GitHub source with Install or Track Only
- **THEN** the app is added and the requested install or tracking action starts

#### Scenario: Tagged source added
- **WHEN** the user enters a release tag selector with the source
- **THEN** the app is tracked as `owner/repo#selector` and uses the exact or newest matching release

#### Scenario: Invalid source rejected
- **WHEN** the user submits a malformed source
- **THEN** the dialog shows a validation error and adds nothing

#### Scenario: Duplicate rejected
- **WHEN** the user submits a source and tag that are already tracked with Track Only
- **THEN** the dialog reports that it is already tracked

#### Scenario: Same source with another tag
- **WHEN** the user submits a source that is tracked under a different tag
- **THEN** the dialog adds a separate tagged application

#### Scenario: Existing source reused for Install
- **WHEN** the user submits a source and tag that are already tracked with Install
- **THEN** the system uses the existing tracking instead of reporting a duplicate

#### Scenario: Cancel add
- **WHEN** the user cancels the add dialog
- **THEN** no source is added and the list is unchanged

### Requirement: Show application details
The system SHALL show for the selected application its source, release tag when configured, package name, upstream version, installed version, candidate EVR, last-checked time, and status, and SHALL label missing values as unknown or not installed.

#### Scenario: Fully detected application
- **WHEN** source, package, versions, and last-check time are known
- **THEN** the detail view shows each value

#### Scenario: Tagged application details
- **WHEN** the application has a tag selector
- **THEN** the detail view shows that tag

#### Scenario: Not installed
- **WHEN** the candidate package is not installed
- **THEN** the installed version is shown as not installed

#### Scenario: Never checked
- **WHEN** the application has never been checked
- **THEN** the last-checked value is shown as unknown

### Requirement: Install directly from the add flow
The add dialog SHALL offer Install as the primary action. Install SHALL add the source if it is not tracked, then resolve, download, and show the plan without requiring a separate check. A newly added source SHALL be removed if the install fails, is already up to date, or is cancelled before confirmation; an already-tracked source SHALL remain.

#### Scenario: New source installs directly
- **WHEN** the user enters a new GitHub source and chooses Install
- **THEN** the plan is prepared and shown without a separate check step

#### Scenario: Tagged source installs directly
- **WHEN** the user enters a source and release tag and chooses Install
- **THEN** the plan is prepared from that tag selector without a separate check step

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
