# gui-application Specification

## Purpose

Native libadwaita desktop frontend over the shared relget core for managing tracked applications and package operations.

## Requirements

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
The system SHALL display download progress and streamed transaction output while operations run off the UI thread, and the window SHALL remain responsive. Transaction output SHALL be available in a collapsible log without hiding the current step or progress.

#### Scenario: Download progress
- **WHEN** an asset downloads
- **THEN** the UI shows bytes or a percentage until completion

#### Scenario: Transaction output
- **WHEN** dnf5 runs
- **THEN** its output appears in the progress view as it streams

#### Scenario: UI stays responsive
- **WHEN** a long operation is running
- **THEN** the window can still be redrawn and the operation can be observed

#### Scenario: Log collapsed while working
- **WHEN** the user collapses the log during an operation
- **THEN** the current step and progress remain visible


### Requirement: Adaptive master-detail layout
The system SHALL use a two-pane master-detail layout when the window is wide enough and SHALL collapse to a single-page navigation layout when the window is narrow, keeping the selected application available.

#### Scenario: Wide window
- **WHEN** the window is at or above the layout breakpoint
- **THEN** the application list and the selected application's detail appear side by side

#### Scenario: Narrow window
- **WHEN** the window is below the layout breakpoint
- **THEN** the list and detail are shown as separate pages with back navigation

#### Scenario: Resize with a selection
- **WHEN** the user resizes the window across the breakpoint while an application is selected
- **THEN** the selection is preserved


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


### Requirement: Search applications
The system SHALL provide a search control that filters the tracked application list by application identifier, source, or package name, and SHALL show a no-results state when nothing matches.

#### Scenario: Matching results
- **WHEN** the user enters text that matches one or more applications
- **THEN** only matching applications remain in the list

#### Scenario: No results
- **WHEN** the entered text matches no application
- **THEN** a no-results state is shown

#### Scenario: Clear search
- **WHEN** the user clears the search text
- **THEN** the full application list is shown again


### Requirement: Application menu and About
The system SHALL provide a single application menu with Check All, Keyboard Shortcuts, About, and Quit, and SHALL show the application name, version, developer, and project links in About. The application menu SHALL be the only overflow menu in the main window.

#### Scenario: Menu actions
- **WHEN** the user opens the application menu
- **THEN** Check All, Keyboard Shortcuts, About, and Quit are available

#### Scenario: No second main menu
- **WHEN** an application is selected
- **THEN** the detail view uses action rows for its secondary actions and does not add another overflow menu

#### Scenario: About contents
- **WHEN** the user opens About
- **THEN** the application name, version, and project links are shown


### Requirement: Keyboard shortcuts
The system SHALL provide keyboard shortcuts for adding a source, focusing search, checking all applications, and quitting, and SHALL list them in a shortcuts dialog.

#### Scenario: Add shortcut
- **WHEN** the user presses the add shortcut
- **THEN** the add-source dialog opens

#### Scenario: Search shortcut
- **WHEN** the user presses the search shortcut
- **THEN** the search control is focused and shown

#### Scenario: Check all shortcut
- **WHEN** the user presses the check-all shortcut
- **THEN** all applications are checked

#### Scenario: Shortcuts dialog
- **WHEN** the user chooses Keyboard Shortcuts
- **THEN** the dialog lists the available shortcuts


### Requirement: Persistent warnings
The system SHALL show check warnings in a dismissible banner while keeping the affected application visible, SHALL show verification warnings in the install plan, and SHALL use transient notifications for one-off results.

#### Scenario: Check warning
- **WHEN** a check completes with a warning such as approximate version comparison
- **THEN** the warning appears in a dismissible banner and the row remains visible

#### Scenario: Verification warning
- **WHEN** the install plan has a checksum or signature warning
- **THEN** the warning is shown in the plan before the user confirms

#### Scenario: Dismiss warning
- **WHEN** the user dismisses the banner
- **THEN** the warning is hidden without changing application state

#### Scenario: Transient result
- **WHEN** an operation completes with a one-off result
- **THEN** the result is shown as a transient notification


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
