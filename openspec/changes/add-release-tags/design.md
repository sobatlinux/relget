# Design

## Context

See `proposal.md` - Why. Releases are normalized to `Release { tag, name, published_at, prerelease, assets }`. `SelectionPolicy` currently holds `prereleases`, `asset_override`, and `strategy`. The app id is `github:owner/repo`, and `State::find_app_by_source` prevents a second record for the same repository.

Monorepos such as `ente/ente` publish component tags like `auth-v4.4.27`, `photos-v1.3.71`, and `locker-v1.0.13`. GitHub's releases search `tag:auth-v4` matches the component prefix. A literal `auth-v4` tag usually does not exist, while a full tag such as `auth-v4.4.27` does. The selector therefore needs two explicit modes: exact tag and trailing-`*` prefix.

## Goals / Non-Goals

**Goals:**

- Track an exact tag or a trailing-`*` prefix per app, with multiple selectors per repository.
- Keep untagged apps and their ids unchanged.
- Use the exact tag endpoint for pins and bounded release-page scanning for prefixes, with conditional requests and caching.
- Expose the selector and selected version in CLI, GUI, state, and output.

**Non-Goals:**

- General glob/regex patterns beyond a single trailing `*`.
- Changing an existing app's selector in place; untrack and re-add.
- Multiple selectors sharing one install record.
- Changing asset selection or RPM installation.

## Decisions

### Identity: `github:owner/repo#selector`

The source remains `SourceConfig::GitHub { owner, repo }`. The selector lives in `SelectionPolicy.tag: Option<String>`. The app id is:

```
tag = None        -> github:owner/repo
tag = Some(tag)   -> github:owner/repo#tag
tag = Some(auth*) -> github:owner/repo#auth*
```

This lets the same repository be tracked once per selector. Untagged apps keep their current ids and behavior. A selector containing `#` or `/` is still part of the identity; inline parsing splits only on the first `#`, so `owner/repo#feature/x` yields selector `feature/x`.

`parse_app_ref` accepts:

- `owner/repo`
- `owner/repo#selector`
- `github:owner/repo#selector`
- `https://github.com/owner/repo#selector`

`--tag` and the GUI field are the alternative to inline syntax. If both are present and differ, the operation fails with a usage error. If only one is present, it is used.

### Selector grammar

- No `*` → exact tag.
- A single trailing `*` → prefix match. `auth-v4*` matches `auth-v4.4.27` and `auth-v4.4.26`.
- `*` anywhere else, multiple `*`, or `*` with an empty prefix → usage error.
- Git ref names cannot contain `*`, so a literal tag can never collide with the wildcard.

Validation lives in `validate_tag_selector`, called by `Operations::add_source` (which covers inline targets, `--tag`, and the GUI field).

### Duplicate rules

Add/check duplicate by source + selector:

- untagged duplicate → error
- same source + same selector → error
- same source + different selector → allowed, including `auth-v4*` and `auth-v4.4.27` side by side

`State` gains `find_app_by_source_and_tag(source, tag)`. `find_app` tries the exact id/`github:` prefix first, then parses the target and looks up source + selector. `owner/repo` with only tagged apps is ambiguous and returns no match, so the user must supply `#selector`.

### Fetching: exact endpoint vs prefix scan

`Operations::fetch_releases` chooses by selector syntax:

**Exact selector (no `*`):**

- `GitHubClient::fetch_release_by_tag` calls `/repos/{owner}/{repo}/releases/tags/{tag}`.
- URL-encode the tag as one path segment.
- Send `If-None-Match`; a `304` reuses the cached release.
- A `404` becomes a precise `release tag … was not found` error.
- Return one normalized release with its ETag.

**Prefix selector (`auth-v4*`):**

- `GitHubClient::fetch_release_prefix` fetches page 1 with `per_page=100` and `If-None-Match`.
- A `304` reuses the cached matched releases.
- Filter tags starting with `auth-v4`.
- If page 1 has matches, return them with page 1's ETag.
- Otherwise fetch pages 2..=`MAX_PAGES` (100 per page, no conditional) until a page has matches.
- Return the matching releases with page 1's ETag, or a precise missing-selector error.

The releases list is newest-first, so the first page containing matches has the newest candidates. `select_release` picks the newest by publication time. The state cache stores the matched releases and the page-1 ETag under the app id; each selector has its own app id/cache.

### Tag-selector selection

`select_release` when `policy.tag` is set:

- **Exact:** find the release whose tag equals the selector. Reject drafts. If it is a prerelease and prereleases are disabled, return a precise error.
- **Prefix:** collect releases whose tag starts with the prefix. Reject drafts. If no eligible release remains and any match was a prerelease, return a precise "enable prereleases" error. Otherwise select the newest by publication time, tie-broken by tag.
- If no release matches, return a precise not-found error.

The default newest-by-date behavior is unchanged when no selector is set.

### State migration

Bump `SCHEMA_VERSION` to 3. Migration:

```sql
ALTER TABLE apps ADD COLUMN tag TEXT;
```

Existing rows get `NULL` and keep their ids. `APP_COLUMNS`, insert/update, and `app_from_row` carry the selector. `find_app_by_source` becomes `find_app_by_source_and_tag` with `tag IS ?3` semantics so `NULL` matches untagged rows.

### CLI

- Add `--tag <selector>` to `add` and `install`.
- `add` builds the policy with the selector; inline `#selector` is merged by `Operations::add_source`.
- `install` builds a lookup target with the selector when `--tag` is supplied (`target#selector`) before `find_app`, so an existing tagged app is reused; otherwise it adds a new tagged app.
- Help text documents inline `owner/repo#selector`, `--tag`, and the trailing-`*` prefix; tagged targets must be shell-quoted.
- `list`/`resolve`/`check`/`remove` accept `#selector` through `find_app`.

### GUI

- Add a **Release Tag** `AdwEntryRow` (optional) to Install Application. Tooltip: “Exact tag, or a prefix ending in * (for example auth-v4*)”.
- `find_or_add` tries the plain target first, then the target with `#selector`; duplicate checks include the selector.
- The detail Overview adds a **Release Tag** row (`none` when untagged).
- The sidebar title is `source.slug()` plus `#selector` when present, so multiple selectors are distinguishable.
- The add/install E2E uses a mock release page containing `auth-v4.4.27` and a selector `auth-v4*`, and verifies the selected release.

## Risks / Trade-offs

- **Prefix `v1*` also matches `v10`.** → Users can write `v1.*` for a tighter prefix or a full tag to pin; the selector rules are explicit.
- **Exact tags that look like prefixes still pin exactly.** → Only a trailing `*` opts into prefix behavior.
- **Selectors containing `#`.** → Inline parsing splits only the first `#` after the repository; `--tag`/GUI field is unambiguous.
- **Ambiguous `owner/repo` when only tagged apps exist.** → Require `#selector`; return a clear no-match error.
- **Existing app policy cannot be retagged.** → Untrack and re-add; a future change can add an update policy command.
- **Prefix scan rate limit.** → Bounded pages (10 × 100 releases) and page-1 conditional requests; a missing selector reports a precise error.
- **DB migration.** → Additive `tag TEXT` column; existing rows remain untagged. Tests cover v2 → v3.

## Migration Plan

- Additive schema migration; no data rewrite.
- Existing untagged apps keep working and keep their ids.
- Rollback removes the selector from new selections; the extra column is harmless.
- Verify with unit tests, exact-endpoint and page-scan mocks, CLI integration tests, the WayDriver E2E, and the real read-only check.
