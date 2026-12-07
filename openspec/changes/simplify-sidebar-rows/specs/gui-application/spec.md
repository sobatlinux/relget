# Spec Delta

## MODIFIED Requirements

### Requirement: Show tracked applications
The system SHALL show every tracked application in a selectable list with its source and a single summary line containing its status and the version relevant to that status, and SHALL show an empty state when none are tracked. Selecting an application SHALL show its detail view with upstream and installed versions.

#### Scenario: Populated list
- **WHEN** the user opens the application with tracked apps
- **THEN** each app appears with its source and a single status-and-version summary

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
