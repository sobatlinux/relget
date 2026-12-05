# Spec Delta

## ADDED Requirements

### Requirement: Compare the exact candidate RPM version
The system SHALL compare the installed package EVR with the candidate RPM's EVR read from the asset header when header metadata is available. When header metadata is unavailable, it SHALL fall back to the release tag and warn that the comparison is approximate. Header metadata SHALL NOT replace full-file checksum or signature verification before installation.

#### Scenario: Tag differs from the package version
- **WHEN** the release tag differs from the RPM version and header metadata is available
- **THEN** the update decision uses the RPM EVR, not the tag

#### Scenario: Newer candidate
- **WHEN** the candidate RPM EVR is newer than the installed EVR
- **THEN** `check` reports an update available

#### Scenario: Equal candidate
- **WHEN** the candidate RPM EVR equals the installed EVR
- **THEN** `check` reports up to date even if the release tag differs

#### Scenario: Header metadata unavailable
- **WHEN** the candidate header cannot be read
- **THEN** the system falls back to tag comparison and warns that the result is approximate

#### Scenario: Install still verifies the full file
- **WHEN** the user installs a package whose header was read from a prefix
- **THEN** the full file's checksum and signature are still verified before installation
