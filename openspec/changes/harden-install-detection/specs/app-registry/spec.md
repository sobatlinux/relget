# Spec Delta

## ADDED Requirements

### Requirement: Recognize packages installed outside relget
The system SHALL discover the package name from the selected RPM header when a tracked application has no recorded package name, query the RPM database for that package, and report an installed version when present. The discovered package name SHALL be persisted for later commands.

#### Scenario: Manually installed package
- **WHEN** the user checks an app whose package was installed outside relget
- **THEN** the system discovers the package name, reports the installed version, and does not claim it is not installed

#### Scenario: Package is not installed
- **WHEN** the discovered package name is not present in the RPM database
- **THEN** the system reports the app as not installed

#### Scenario: Package name is persisted
- **WHEN** the system discovers a package name
- **THEN** later `list` and `check` calls use the stored name without rediscovering it

#### Scenario: Metadata is unavailable
- **WHEN** the RPM header cannot be read and the app has no recorded package name
- **THEN** the system reports the installation state as unknown rather than not installed

## MODIFIED Requirements

### Requirement: List tracked applications and their state
The system SHALL list every tracked application with its identifier, upstream source, last known upstream version, installed package version when present, and last check time. When the installation state cannot be determined, it SHALL report it as unknown.

#### Scenario: List mixed installation state
- **WHEN** the user runs `relget list`
- **THEN** every tracked app appears with its upstream version, an installed version, "not installed", or "unknown", and its last check time

#### Scenario: Unknown installation state
- **WHEN** the user lists an app whose package identity has not been discovered
- **THEN** the app is shown as "unknown" rather than "not installed"
