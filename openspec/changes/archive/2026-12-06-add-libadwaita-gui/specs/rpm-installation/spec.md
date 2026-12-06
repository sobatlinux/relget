# Spec Delta

## ADDED Requirements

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
