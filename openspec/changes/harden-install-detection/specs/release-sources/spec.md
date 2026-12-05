# Spec Delta

## ADDED Requirements

### Requirement: Read RPM header metadata without downloading the payload
The system SHALL read package name, epoch, version, release, and architecture from the leading bytes of a selected RPM asset, using an HTTP range request where supported and a bounded read otherwise. The read SHALL NOT require downloading the full asset.

#### Scenario: Read a bounded prefix
- **WHEN** the system needs metadata for a selected RPM asset
- **THEN** it requests only the leading bytes and parses RPM metadata from the prefix

#### Scenario: Server ignores the range request
- **WHEN** the asset server returns the full body instead of the requested range
- **THEN** the system stops reading at the configured prefix limit and closes the response

#### Scenario: Prefix cannot be parsed
- **WHEN** the prefix is not a valid RPM header or is too small
- **THEN** the system reports that package metadata is unavailable and does not treat the prefix as downloaded content

#### Scenario: Cache hit
- **WHEN** header metadata for the selected asset is already cached
- **THEN** the system reuses it without another network request
