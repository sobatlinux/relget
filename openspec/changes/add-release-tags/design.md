# Design

## Context

See `proposal.md` - Why. Releases are normalized to `Release { tag, name, published_at, prerelease, assets }`. `SelectionPolicy` currently holds `prereleases`, `asset_override`, and `strategy`. The app id is `github:owner/repo`, and `State::find_app_by_source` prevents a second record for the same repository.

GitHub exposes `GET /repos/{owner}/{repo}/releases/tags/{tag}`, so an exact tag can be fetched directly instead of scanning the latest releases.

## Goals / Non-Goals

**Goals:**

- Track an exact release tag per app, with multiple tags per repository.
- Keep untagged apps and their ids unchanged.
- Use the tag endpoint, cache/conditional requests, and precise errors.
- Expose the tag in CLI, GUI, state, and output.

**Non-Goals:**

- Tag prefixes or patterns.
- Changing an existing app's tag in place; untrack and re-add.
- Multiple tags sharing one install record.
- Changing asset selection or RPM installation.

## Decisions

### Identity: `github:owner/repo#tag`

The source remains `SourceConfig::GitHub { owner, repo }`. The tag lives in `SelectionPolicy.tag: Option<String>`. The app id is:

```
tag = None  -> github:owner/repo
tag = Some  -> github:owner/repo#tag
```

This lets the same repository be tracked once per exact tag. Untagged apps keep their current ids and behavior. A tag containing `#` or `/` is still part of the identity; inline parsing splits only on the first `#`, so `owner/repo#feature/x` yields tag `feature/x`.

`parse_app_ref` accepts:

- `owner/repo`
- `owner/repo#tag`
- `github:owner/repo#tag`
- `https://github.com/owner/repo#tag`

`--tag` and the GUI field are the alternative to inline syntax. If both are present and differ, the operation fails with a usage error. If only one is present, it is used.

### Duplicate rules

Add/check duplicate by source + exact tag:

- untagged duplicate → error
- same source + same tag → error
- same source + different tag → allowed

`State` gains `find_app_by_source_and_tag(source, tag)`. `find_app` tries the exact id/`github:` prefix first, then parses the target and looks up source + tag. `owner/repo` with only tagged apps is ambiguous and returns no match, so the user must supply `#tag`.

### Fetching a tagged release

Add `GitHubClient::fetch_release_by_tag(source, tag, etag)`:

- Build the URL with `reqwest::Url` and push the tag as one path segment, so `/` becomes `%2F` and other characters are encoded.
- Send `Accept`, API version, auth, and `If-None-Match` like the releases list request.
- A `304` returns not-modified and the cached release is reused.
- A `404` becomes `RelgetError::Resolution("release tag `…` was not found for owner/repo")`.
- A successful response is a single release object; normalize it into a one-element list and return the ETag.

`Operations::fetch_releases` chooses the tag endpoint when `app.policy.tag` is `Some`; otherwise it keeps the list endpoint. The existing state cache stores the one release and ETag under the app id, so no schema change is needed for the cache.

### Exact-tag selection

`select_release` gets a fast path when `policy.tag` is set:

- find the release whose `tag` matches exactly;
- reject drafts;
- if it is a prerelease and `policy.prereleases` is false, return a precise error telling the user to enable prereleases;
- otherwise return it.

The default newest-by-date behavior is unchanged when no tag is set.

### State migration

Bump `SCHEMA_VERSION` to 3. Migration:

```sql
ALTER TABLE apps ADD COLUMN tag TEXT;
```

Existing rows get `NULL` and keep their ids. `APP_COLUMNS`, insert/update, and `app_from_row` carry the tag. `find_app_by_source` becomes `find_app_by_source_and_tag` with `tag IS ?3` semantics so `NULL` matches untagged rows.

### CLI

- Add `--tag <tag>` to `add` and `install`.
- `add` builds the policy with the tag; inline `#tag` is merged by `Operations::add_source`.
- `install` builds a lookup target with the tag when `--tag` is supplied (`target#tag`) before `find_app`, so an existing tagged app is reused; otherwise it adds a new tagged app.
- Help text documents inline `owner/repo#tag` and `--tag`.
- `list`/`resolve`/`check`/`remove` accept `#tag` through `find_app`.

### GUI

- Add a **Release Tag** `AdwEntryRow` (optional) to Install Application.
- `find_or_add` tries the plain target first, then the target with `#tag`; duplicate checks include the tag.
- The detail Overview adds a **Release Tag** row (`none` when untagged).
- The sidebar title is `source.slug()` plus `#tag` when present, so multiple tags are distinguishable.
- The add/install E2E uses the mock `releases/tags/{tag}` endpoint and verifies a tagged app plus an untagged app from the same repository.

## Risks / Trade-offs

- **Tags containing `/` or `#`.** → URL-encode path segments; inline parsing splits only the first `#` after the repository. `--tag`/GUI field is the unambiguous form.
- **Ambiguous `owner/repo` when only tagged apps exist.** → Require `#tag`; return a clear no-match error.
- **Existing app policy cannot be retagged.** → Untrack and re-add; a future change can add an update policy command.
- **Cache key and ETag.** → The cache remains keyed by app id, so each tagged app has its own release cache/ETag.
- **DB migration.** → Additive `tag TEXT` column; existing rows remain untagged. Tests cover v2 → v3.

## Migration Plan

- Additive schema migration; no data rewrite.
- Existing untagged apps keep working and keep their ids.
- Rollback removes the tag from new selections; the extra column is harmless.
- Verify with unit tests, a tag-endpoint mock, CLI integration tests, the WayDriver E2E, and the real read-only check.
