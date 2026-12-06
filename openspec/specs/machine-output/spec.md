# machine-output Specification

## Purpose

Provides stable JSON output for commands that change state so scripts can consume results without parsing human text.

## Requirements

### Requirement: JSON for mutating commands
The system SHALL accept `--json` on `install`, `upgrade`, `remove`, and `cache` commands and SHALL write exactly one JSON document describing the result to stdout.

#### Scenario: Install result
- **WHEN** `install` succeeds in JSON mode
- **THEN** stdout contains one JSON object for the application

#### Scenario: Upgrade results
- **WHEN** `upgrade` processes one or more applications in JSON mode
- **THEN** stdout contains one JSON array of results

#### Scenario: Remove result
- **WHEN** `remove` succeeds in JSON mode
- **THEN** stdout contains one JSON object describing the removed package

#### Scenario: Cache result
- **WHEN** `cache list` or `cache clean` runs in JSON mode
- **THEN** stdout contains one JSON object describing the cache report

### Requirement: Keep stdout machine-readable
In JSON mode the system SHALL send prompts, progress, and diagnostics to stderr and SHALL NOT write non-JSON text to stdout.

#### Scenario: Prompt goes to stderr
- **WHEN** a JSON-mode command asks for confirmation
- **THEN** the prompt is written to stderr

#### Scenario: Progress stays off stdout
- **WHEN** a JSON-mode command downloads or installs
- **THEN** progress is suppressed or written to stderr

#### Scenario: Stdout parses
- **WHEN** the command completes successfully
- **THEN** stdout parses as one JSON document with no extra text

### Requirement: Stable mutation result fields
Each mutation result SHALL include the application identifier, action or status, package name, EVR when known, and transaction identifier when available.

#### Scenario: Successful result fields
- **WHEN** a mutation result is produced
- **THEN** it includes the application id, action, package, and EVR of the installed or removed package

#### Scenario: Unknown values are null
- **WHEN** a field such as the transaction identifier is unavailable
- **THEN** the field is present with a null value

### Requirement: Failure output
On failure the system SHALL exit non-zero and report the error on stderr. A failed single-application command SHALL NOT write a partial JSON document; a partially successful multi-application upgrade SHALL emit a valid JSON array of completed outcomes and still exit non-zero.

#### Scenario: Single failure keeps stdout empty
- **WHEN** a single-application JSON command fails
- **THEN** stdout contains no JSON document and the error is on stderr

#### Scenario: Partial upgrade is still valid JSON
- **WHEN** one application fails during a multi-application JSON upgrade
- **THEN** stdout contains a valid array of completed outcomes and the command exits non-zero
