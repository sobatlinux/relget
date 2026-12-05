# release-sources Specification

## Purpose

Resolves a GitHub repository into normalized releases and assets, caches upstream responses, and selects the release and Fedora RPM artifact that match the host and the app's policy.

## Requirements

### Requirement: Fetch and normalize GitHub releases
The system SHALL fetch releases for a tracked GitHub repository and normalize each release to a tag, display name, publication time, draft flag, prerelease flag, and a list of assets with name, download URL, size, and any published digest. Drafts SHALL be excluded from selection.

#### Scenario: Normalize a release
- **WHEN** a GitHub repository returns releases with assets
- **THEN** each non-draft release is available with its version, date, prerelease flag, and asset metadata

#### Scenario: Repository has no releases
- **WHEN** the repository has no eligible releases
- **THEN** the system reports that no releases were found and does not select an asset

### Requirement: Cache upstream responses with conditional requests
The system SHALL store the HTTP validator for each fetched repository and send a conditional request on the next check. A not-modified response SHALL reuse the cached releases without treating it as a rate-limit failure.

#### Scenario: Unchanged upstream
- **WHEN** a cached response is still current and the server returns not-modified
- **THEN** the system reuses cached releases and does not consume a fresh rate-limit unit

#### Scenario: Rate limit reached
- **WHEN** GitHub reports that the request limit is exhausted
- **THEN** the system reports a distinct rate-limit error, suggests authenticating, and keeps the cached releases available

### Requirement: Select the release to track
The system SHALL choose the newest non-prerelease release by publication time by default. When prereleases are enabled it SHALL choose the newest release including prereleases. Drafts SHALL never be selected.

#### Scenario: Stable selection
- **WHEN** a repository publishes stable and prerelease versions
- **THEN** the default selection is the newest stable release

#### Scenario: Prerelease enabled
- **WHEN** prereleases are enabled for the app
- **THEN** the newest non-draft release is selected even if it is a prerelease

### Requirement: Select a Fedora-compatible RPM asset
The system SHALL restrict candidates to `.rpm` assets whose architecture matches the host (`x86_64`, `aarch64`, or `noarch`). It SHALL reject source packages, debug packages, and assets marked for a foreign distribution unless the user sets an override. When several candidates remain, the choice SHALL be deterministic and stable across runs.

#### Scenario: Choose the host architecture
- **WHEN** a release contains x86_64, aarch64, and src RPMs and the host is x86_64
- **THEN** only the x86_64 RPM is considered and it is selected

#### Scenario: Reject foreign distribution builds
- **WHEN** the only RPM candidates are marked for another distribution family
- **THEN** the system reports that no Fedora-compatible RPM was found and lists the rejected candidates

#### Scenario: Deterministic tie-break
- **WHEN** multiple assets match the host and policy
- **THEN** the selected asset is the same on every run

### Requirement: Honor an explicit asset override
The system SHALL apply a per-application asset override before heuristics. The override SHALL match exactly one asset; zero or multiple matches SHALL be an error that lists the available assets.

#### Scenario: Override matches one asset
- **WHEN** the user sets an override that matches exactly one asset
- **THEN** that asset is selected regardless of the default heuristics

#### Scenario: Override is ambiguous
- **WHEN** the override matches zero or more than one asset
- **THEN** the system fails with an explanation and the list of available asset names

### Requirement: Explain a resolution without installing
The system SHALL provide a resolution report showing the selected release, selected asset, download URL, size, and whether a digest and signature are published, without downloading or installing anything.

#### Scenario: Dry-run resolution
- **WHEN** the user requests resolution for a tracked app
- **THEN** the system prints the chosen release and asset details and makes no system changes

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
