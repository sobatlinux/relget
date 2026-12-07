# Spec Delta

## MODIFIED Requirements

### Requirement: Select the release to track
The system SHALL choose the newest non-prerelease release by publication time by default. When prereleases are enabled it SHALL choose the newest release including prereleases. When a tag selector is configured it SHALL select that exact tag. When the selector ends with `*` it SHALL select the newest eligible release whose tag starts with the text before the `*`. An exact or prefixed release that is a prerelease SHALL still require prereleases to be enabled. Drafts SHALL never be selected.

#### Scenario: Stable selection
- **WHEN** a repository publishes stable and prerelease versions
- **THEN** the default selection is the newest stable release

#### Scenario: Prerelease enabled
- **WHEN** prereleases are enabled for the app
- **THEN** the newest non-draft release is selected even if it is a prerelease

#### Scenario: Exact tag selected
- **WHEN** the app has the selector `auth-v4.4.27`
- **THEN** that exact release is selected even if newer tags exist

#### Scenario: Prefix selects the newest match
- **WHEN** the app has the selector `auth-v4*` and tags are `auth-v4.4.26` and `auth-v4.4.27`
- **THEN** `auth-v4.4.27` is selected

#### Scenario: Prefix with prerelease requires opt-in
- **WHEN** the only matching tag is a prerelease and prereleases are disabled
- **THEN** the system reports that the match is a prerelease and asks for prereleases to be enabled

#### Scenario: Tag not found
- **WHEN** no release tag matches the exact selector or the prefix
- **THEN** the system reports a tag-not-found error and selects nothing

## ADDED Requirements

### Requirement: Fetch a tag selector
The system SHALL use the GitHub releases-by-tag endpoint for an exact selector. For a selector ending in `*`, it SHALL scan GitHub release pages for tags starting with the prefix, starting at page 1 with a bounded number of pages, and SHALL use the first page's HTTP validator for conditional requests.

#### Scenario: Exact tag fetch
- **WHEN** the selector has no trailing `*`
- **THEN** only the release with that exact tag is fetched

#### Scenario: Prefix on the first page
- **WHEN** the prefix matches releases on the first release page
- **THEN** those releases are returned without fetching more pages

#### Scenario: Prefix on a later page
- **WHEN** the first page has no matching tag and a later page does
- **THEN** the system fetches pages until it finds matches or reaches the page limit

#### Scenario: Unchanged prefix selection
- **WHEN** the first page is unchanged and the server returns not-modified
- **THEN** the cached matched releases are reused

#### Scenario: Selector missing
- **WHEN** no page within the limit has a tag matching the exact selector or prefix
- **THEN** the system reports a precise missing-tag-selector error without treating it as a rate limit
