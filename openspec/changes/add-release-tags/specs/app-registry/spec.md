# Spec Delta

## MODIFIED Requirements

### Requirement: Add applications from a GitHub repository
The system SHALL accept a GitHub repository reference (`owner/repo`, a github.com URL, or a `#tag` suffix) and an optional exact release tag, validate that both owner and repository are present, and store a new tracked application with a stable identifier. The identifier SHALL include the tag when one is configured, so the same repository can be tracked once per tag. The system SHALL reject malformed references and duplicates for the same source and tag without changing state.

#### Scenario: Add a valid repository
- **WHEN** the user runs `relget add github:owner/repo`
- **THEN** the system stores the app with a stable id and GitHub source, and reports it as tracked

#### Scenario: Add a tagged repository
- **WHEN** the user runs `relget add github:owner/repo#auth-v4`
- **THEN** the system stores the app with an id containing `#auth-v4` and the exact tag policy

#### Scenario: Same repository, different tags
- **WHEN** the user adds `owner/repo#auth-v4` and then `owner/repo#photos-v1`
- **THEN** the system stores two independent applications

#### Scenario: Reject a duplicate
- **WHEN** the user adds a repository and tag that are already tracked
- **THEN** the system reports that it is already tracked and does not create a second record

#### Scenario: Reject a malformed reference
- **WHEN** the user provides input that lacks an owner or repository
- **THEN** the system exits non-zero with a validation message and stores nothing

### Requirement: Persist per-application selection policy
The system SHALL persist, per application, an optional exact release tag, an optional asset override, whether prereleases are allowed, and the release-selection strategy. Defaults SHALL be no tag, no asset override, prereleases disallowed, and newest non-prerelease release.

#### Scenario: Defaults applied on add
- **WHEN** an application is added without selection options
- **THEN** no tag or asset override is stored and prereleases are disallowed

#### Scenario: Policy survives restart
- **WHEN** the user sets a tag, asset override, or prereleases and later lists the app
- **THEN** the stored policy is shown for that app

#### Scenario: Tagged policy survives restart
- **WHEN** an app is added with `#auth-v4` and the database is reopened
- **THEN** the app still selects the `auth-v4` release
