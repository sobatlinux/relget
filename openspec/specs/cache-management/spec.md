# cache-management Specification

## Purpose

Lets users inspect and reclaim disk space used by downloaded RPMs without touching installed packages or the RPM database.

## Requirements

### Requirement: Inspect the cache
The system SHALL report the number of cached RPM and partial-download files and their total size without network access.

#### Scenario: Populated cache
- **WHEN** the user inspects a cache containing files
- **THEN** the system reports the file count and total size

#### Scenario: Empty cache
- **WHEN** the user inspects an empty cache
- **THEN** the system reports zero files and zero bytes

### Requirement: Clean the cache
The system SHALL remove cached RPM and partial-download files inside the cache directory, report the number of files and bytes freed, and SHALL NOT modify the RPM database or installed packages.

#### Scenario: Files removed
- **WHEN** the user cleans a populated cache
- **THEN** the cached files are removed and the freed count and size are reported

#### Scenario: Installed packages remain
- **WHEN** the cache is cleaned
- **THEN** installed packages and the RPM database are unchanged

#### Scenario: Empty cache is clean
- **WHEN** the user cleans an empty cache
- **THEN** the system reports zero files and zero bytes removed

### Requirement: Restrict deletion to the cache directory
The system SHALL delete only regular files directly inside the cache directory and SHALL NOT follow symlinks or delete entries outside it.

#### Scenario: Symlink is ignored
- **WHEN** the cache contains a symlink
- **THEN** the symlink target is not followed or deleted

#### Scenario: Subdirectory is not traversed
- **WHEN** the cache contains a subdirectory
- **THEN** the system does not recursively delete its contents

#### Scenario: Foreign paths are untouched
- **WHEN** cleaning runs
- **THEN** only entries resolved inside the cache directory are removed
