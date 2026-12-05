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
