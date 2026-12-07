# Spec Delta

## MODIFIED Requirements

### Requirement: Select the release to track
The system SHALL choose the newest non-prerelease release by publication time by default. When prereleases are enabled it SHALL choose the newest release including prereleases. When an exact tag is configured it SHALL select that release instead, and SHALL still require prereleases to be enabled if the tagged release is a prerelease. Drafts SHALL never be selected.

#### Scenario: Stable selection
- **WHEN** a repository publishes stable and prerelease versions
- **THEN** the default selection is the newest stable release

#### Scenario: Prerelease enabled
- **WHEN** prereleases are enabled for the app
- **THEN** the newest non-draft release is selected even if it is a prerelease

#### Scenario: Exact tag selected
- **WHEN** the app has the tag `auth-v4` and that release exists
- **THEN** `auth-v4` is selected instead of the newest release

#### Scenario: Tagged prerelease requires opt-in
- **WHEN** the selected tag is a prerelease and prereleases are disabled
- **THEN** the system reports that the tag is a prerelease and asks for prereleases to be enabled

#### Scenario: Tag not found
- **WHEN** the app has an exact tag and GitHub has no release with that tag
- **THEN** the system reports a tag-not-found error and selects nothing

## ADDED Requirements

### Requirement: Fetch an exact release tag
The system SHALL fetch a configured exact tag from `GET /repos/{owner}/{repo}/releases/tags/{tag}` instead of the releases list, URL-encoding the tag. It SHALL cache the returned release with its HTTP validator and use conditional requests on later checks.

#### Scenario: Fetch by tag
- **WHEN** an app has an exact tag
- **THEN** only that release is fetched and normalized

#### Scenario: Tag contains a slash
- **WHEN** the tag is `feature/auth`
- **THEN** the tag is encoded as a single path segment in the request

#### Scenario: Unchanged tagged release
- **WHEN** the tag response is still current and the server returns not-modified
- **THEN** the cached tagged release is reused

#### Scenario: Tag missing
- **WHEN** the tag endpoint returns not found
- **THEN** the system reports a precise missing-tag error without treating it as a rate limit
