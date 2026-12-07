# Tasks

## 1. Identity and state

- [x] 1.1 Add `tag` to `SelectionPolicy`, add `parse_app_ref`/app-identity helpers, and include the selector in new app ids; verify untagged ids are unchanged and prefix tags/`#` tags parse.
- [x] 1.2 Add `find_app_by_source_and_tag` and allow the same source with different selectors while rejecting duplicate source+selector adds; verify with unit tests.
- [x] 1.3 Migrate the database to schema v3 with a `tag` column and persist/load it; verify a v2 database upgrades and a tagged policy survives restart.

## 2. Upstream and selection

- [x] 2.1 Keep the exact tag endpoint and add `GitHubClient::fetch_release_prefix` with bounded release-page scanning, page-1 conditional requests, and a precise missing-selector error; verify exact, first-page, and later-page matches.
- [x] 2.2 Make `Operations` use the exact endpoint for exact selectors and the prefix scan for trailing-`*` selectors; make `select_release` pin exact tags or choose the newest prefix match while enforcing prerelease and draft rules; verify exact, prefix, missing, prerelease, and draft cases.
- [x] 2.3 Ensure the per-app release cache/ETag stores matched selector releases correctly and verify a page-1 304 reuses it.

## 3. CLI

- [x] 3.1 Add `--tag` to `add` and `install`, support inline `owner/repo#tag`, and resolve an existing tagged app for install; verify exact and prefix selectors with `add`, `install`, `resolve`, `check`, and `remove`.
- [x] 3.2 Update CLI help and JSON/text output so tagged apps are identifiable; verify the command examples in help and README.

## 4. GUI and E2E

- [x] 4.1 Add the Release Tag field to Install Application and make `find_or_add` tag-aware; verify tagged Install, Track Only, duplicate, and different-tag flows.
- [x] 4.2 Show the tag in the detail Overview and sidebar identity; verify tagged and untagged apps from the same repository are distinguishable.
- [x] 4.3 Extend the mock GitHub server and WayDriver E2E with a tagged release page (`auth-v4.4.27`), then verify selector install/check/remove and screenshots.

## 5. Docs and integration

- [x] 5.1 Update the README for `#selector`, `--tag`, prefix matching, multiple selectors per repo, quoting, and the GUI field; verify the documented commands run.
- [x] 5.2 Run formatting, clippy, workspace tests, the E2E, `openspec validate "add-release-tags" --strict`, and the real read-only check; verify all pass.
- [x] 5.3 Push and verify both CI jobs.

## Workflow follow-up

- Archive `add-release-tags` and sync the `app-registry`, `release-sources`, and `gui-application` specs after CI is green and the user confirms.
