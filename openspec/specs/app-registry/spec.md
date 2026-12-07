# app-registry Specification

## Purpose

Maintains the user's catalog of tracked upstream applications and the per-app policy used to resolve releases, so repeatable commands act on stable identities rather than ad-hoc URLs.

## Requirements

### Requirement: Add applications from a GitHub repository
The system SHALL accept a GitHub repository reference with an optional tag selector and store a tracked application with a stable identifier. The identifier SHALL include the selector when configured, allowing one record per source and selector. Malformed references and duplicates for the same source and selector SHALL be rejected without changing state.

#### Scenario: Add a valid repository
- **WHEN** the user runs `relget add github:owner/repo`
- **THEN** the system stores the app with a stable id and GitHub source, and reports it as tracked

#### Scenario: Add a tagged repository
- **WHEN** the user runs `relget add github:owner/repo#auth-v4`
- **THEN** the system stores the app with an id containing `#auth-v4` and the exact tag policy

#### Scenario: Add a prefix selector
- **WHEN** the user runs `relget add 'github:owner/repo#auth-v4*'`
- **THEN** the system stores the app with an id containing `#auth-v4*` and tracks the newest matching tag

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
The system SHALL persist, per application, an optional tag selector (exact, or a prefix ending in `*`), an optional asset override, whether prereleases are allowed, and the release-selection strategy. Defaults SHALL be no tag, no asset override, prereleases disallowed, and newest non-prerelease release.

#### Scenario: Defaults applied on add
- **WHEN** an application is added without selection options
- **THEN** no tag or asset override is stored and prereleases are disallowed

#### Scenario: Policy survives restart
- **WHEN** the user sets a tag, asset override, or prereleases and later lists the app
- **THEN** the stored policy is shown for that app

#### Scenario: Tagged policy survives restart
- **WHEN** an app is added with `#auth-v4` and the database is reopened
- **THEN** the app still selects the `auth-v4` release


### Requirement: List tracked applications and their state
The system SHALL list every tracked application with its identifier, upstream source, last known upstream version, installed package version when present, and last check time. When the installation state cannot be determined, it SHALL report it as unknown.

#### Scenario: List mixed installation state
- **WHEN** the user runs `relget list`
- **THEN** every tracked app appears with its upstream version, an installed version, "not installed", or "unknown", and its last check time

#### Scenario: Unknown installation state
- **WHEN** the user lists an app whose package identity has not been discovered
- **THEN** the app is shown as "unknown" rather than "not installed"


### Requirement: Forget an application without changing the system
The system SHALL remove an application from the catalog on request without uninstalling or otherwise modifying the installed package.

#### Scenario: Forget a tracked app
- **WHEN** the user forgets a tracked application
- **THEN** it no longer appears in `list` and the installed package is left untouched


### Requirement: Recognize packages installed outside relget
The system SHALL discover the package name from the selected RPM header when a tracked application has no recorded package name, query the RPM database for that package, and report an installed version when present. The discovered package name SHALL be persisted for later commands.

#### Scenario: Manually installed package
- **WHEN** the user checks an app whose package was installed outside relget
- **THEN** the system discovers the package name, reports the installed version, and does not claim it is not installed

#### Scenario: Package is not installed
- **WHEN** the discovered package name is not present in the RPM database
- **THEN** the system reports the app as not installed

#### Scenario: Package name is persisted
- **WHEN** the system discovers a package name
- **THEN** later `list` and `check` calls use the stored name without rediscovering it

#### Scenario: Metadata is unavailable
- **WHEN** the RPM header cannot be read and the app has no recorded package name
- **THEN** the system reports the installation state as unknown rather than not installed
