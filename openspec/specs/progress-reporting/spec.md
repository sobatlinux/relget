# progress-reporting Specification

## Purpose

Reports download and package-manager progress through a caller-provided sink so the CLI can stream it and a future GUI can consume the same events.

## Requirements

### Requirement: Report download progress
The system SHALL report bytes downloaded and the total size when known during asset downloads, and SHALL report completion. An unknown total SHALL NOT prevent progress reporting.

#### Scenario: Known total
- **WHEN** an asset with a known size is downloaded
- **THEN** the sink receives increasing byte counts and the total size

#### Scenario: Unknown total
- **WHEN** the total size is unknown
- **THEN** the sink still receives byte counts as data arrives

#### Scenario: Completion
- **WHEN** the download finishes
- **THEN** the sink receives a final completion update

### Requirement: Stream transaction output
The system SHALL forward package-manager output lines through the same sink while retaining enough output to detect failure and the dnf transaction identifier.

#### Scenario: Install streams output
- **WHEN** `dnf5` installs a package
- **THEN** its output lines are delivered while the command is still running

#### Scenario: Failure detail is retained
- **WHEN** `dnf5` exits non-zero
- **THEN** the failure detail remains available to surface to the user

#### Scenario: Transaction identifier is retained
- **WHEN** `dnf5` prints a transaction identifier
- **THEN** it is retained for installation recording

### Requirement: Deliver progress through a caller-provided sink
The system SHALL deliver progress to a caller-provided sink and SHALL NOT write progress directly to stdout. A no-op sink SHALL be valid.

#### Scenario: Custom sink receives events
- **WHEN** a caller supplies a progress sink
- **THEN** it receives download and transaction events

#### Scenario: No-op sink still works
- **WHEN** the caller supplies a no-op sink
- **THEN** the operation completes normally

#### Scenario: Core keeps stdout clean
- **WHEN** progress is emitted
- **THEN** the core writes no progress text to stdout
