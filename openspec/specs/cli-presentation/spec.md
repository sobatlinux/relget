# cli-presentation Specification

## Purpose

Human-readable CLI results use aligned, borderless columns and consistent field blocks so users can scan package state and command outcomes quickly, while JSON stays stable for scripts.

## Requirements

### Requirement: Present multi-row results as aligned tables
The system SHALL render multi-row human output as borderless tables with a header row, content-sized columns, and a small fixed gap between columns. It SHALL use friendly application names and SHALL show an empty state when there are no rows.

#### Scenario: List table
- **WHEN** the user runs `relget list`
- **THEN** applications appear under APPLICATION, STATUS, UPSTREAM, INSTALLED, and CHECKED with aligned columns

#### Scenario: Check table
- **WHEN** the user runs `relget check`
- **THEN** results appear under APPLICATION, STATUS, UPSTREAM, INSTALLED, and ASSET with aligned columns

#### Scenario: Upgrade table
- **WHEN** `relget upgrade` processes one or more applications
- **THEN** completed outcomes appear under APPLICATION, ACTION, PACKAGE, VERSION, and TRANSACTION

#### Scenario: No rows
- **WHEN** there are no applications to show
- **THEN** the command prints a clear empty-state message instead of an empty header

### Requirement: Present single-record results as aligned fields
The system SHALL render single-record human results as aligned `Label  Value` blocks with consistent labels, and SHALL include the application, action or status, package, version, and transaction when available.

#### Scenario: Add result
- **WHEN** `relget add` succeeds
- **THEN** it prints the application and tracking status, followed by the suggested next commands

#### Scenario: Install result
- **WHEN** `relget install` finishes
- **THEN** it prints the application, action, package, version, and transaction when known

#### Scenario: Resolve result
- **WHEN** `relget resolve` succeeds
- **THEN** it prints application, release, asset, URL, size, and digest fields with aligned labels

#### Scenario: Remove or untrack result
- **WHEN** `relget remove` or `relget untrack` succeeds
- **THEN** it prints the application, action, package, and transaction or “left installed” as applicable

#### Scenario: Cache result
- **WHEN** `relget cache list` or `relget cache clean` runs
- **THEN** it prints the action, file count, and total size

### Requirement: Use color only for interactive human output
The system SHALL use color only when stdout is a terminal, `NO_COLOR` is unset, and the terminal is not dumb. Piped or redirected human output SHALL be plain. JSON output SHALL remain unchanged and SHALL never contain table padding or ANSI escapes.

#### Scenario: Interactive terminal
- **WHEN** the user runs a human command in a capable terminal
- **THEN** headers are emphasized and status/action cells use the corresponding color

#### Scenario: Piped output
- **WHEN** stdout is not a terminal
- **THEN** the same tables and fields are printed without ANSI escapes

#### Scenario: NO_COLOR
- **WHEN** `NO_COLOR` is set
- **THEN** output is plain even in a terminal

#### Scenario: JSON mode
- **WHEN** `--json` is used
- **THEN** stdout contains only the existing JSON document

### Requirement: Show no-op and empty states clearly
The system SHALL use explicit human-readable states for no tracked applications, already-up-to-date results, skipped operations, and an empty cache rather than printing blank or ambiguous output.

#### Scenario: No tracked applications
- **WHEN** a command has no applications to act on
- **THEN** it prints a clear message and exits successfully where appropriate

#### Scenario: Already up to date
- **WHEN** an install resolves to an already-installed version
- **THEN** the result reports “up to date” without a transaction

#### Scenario: User declines
- **WHEN** the user declines a confirmation
- **THEN** the result reports “skipped” and no package change

#### Scenario: Empty cache
- **WHEN** the cache has no files
- **THEN** the cache result shows zero files and zero bytes
