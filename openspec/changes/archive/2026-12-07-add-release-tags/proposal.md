# Proposal

## Why

Some repositories publish releases for several components under different tags (for example `ente/ente` with `auth-v4`) rather than one latest release. relget currently always selects the newest eligible release, so it cannot target those tags. GitHub's release search even exposes `tag:` filtering, which is what prompted this request.

## What Changes

- Add an optional tag selector (exact, or a prefix ending in `*`) to the per-application policy.
- Accept tagged identities as `github:owner/repo#tag` (and `owner/repo#tag`), plus `--tag <tag>` on `add`/`install`.
- Allow multiple tags from the same repository to be tracked independently.
- If an exact tag is set, fetch it from the releases-by-tag endpoint. If the selector ends in `*`, scan GitHub release pages for tags starting with that prefix and choose the newest eligible match.
- Keep the prerelease rule: a tagged match still requires `--prerelease`/GUI prereleases when that release is marked prerelease.
- Persist the tag with a small database migration.
- Show the tag in the CLI output, GUI add dialog, detail page, and sidebar identity.
- Add tests for exact and prefix selectors, duplicate handling, missing tags, prerelease tags, and the GUI flow.

Out of scope: arbitrary glob patterns, tag removal from an existing app, and multiple tags sharing a single package record. A selector may be a full exact tag or a prefix ending in `*`.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `app-registry`: tagged identities, multiple tags per repository, duplicate rules, and persisted tag policy.
- `release-sources`: fetching and selecting an exact tag or trailing-`*` prefix, including not-found and prerelease cases.
- `gui-application`: Release Tag input, tagged detail/sidebar display, and tag-aware add/install.

## Impact

- `relget-core`: `SelectionPolicy`, app identity/parsing, state schema v3, GitHub client, release selection.
- `relget-cli`: `--tag` and tagged targets for `add`/`install`/lookup.
- `relget-gui` and `relget-gui-tests`: add-source form, row/detail display, E2E.
- Existing untagged apps keep their current IDs and behavior.
