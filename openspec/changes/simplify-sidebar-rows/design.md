# Design

## Context

See `proposal.md` - Why. The sidebar row is currently built as an `AdwActionRow` with:

- title: source slug
- subtitle: `upstream <upstream> · installed <installed>`
- suffix: a right-aligned status label

The detail page already shows the full version breakdown, so the sidebar only needs a scannable summary.

## Goals / Non-Goals

**Goals:**

- One text column per row: title plus a single status/version subtitle.
- Keep status visible and pair it with the version that matters.
- Preserve selection, search, accessibility, and the detail page.

**Non-Goals:**

- Changing status computation or the detail page.
- Adding icons or extra metadata to the row.
- Changing the sidebar width or navigation model.

## Decisions

### Single-column row summary

Row structure:

```
owner/repo
Up to date (9.3.8)
```

- Title: `source.slug()`.
- Subtitle: `format!("{status} ({version})")`.
- No suffix status label.

The subtitle uses title case for the status because it starts a sentence:
`Up to date`, `Update available`, `Not installed`, `Unknown`.

### Version selection

| Status | Version shown |
|---|---|
| Up to date | installed version |
| Update available | upstream version |
| Not installed | candidate EVR if available, otherwise upstream |
| Unknown | upstream version if known |

If no version is available, show only the status. The detail page keeps the full upstream/installed/candidate breakdown.

### Formatting helper

Add a small helper in `ui/format.rs` (or keep it in `window.rs` if it stays trivial) that returns the status/version summary. Unit tests cover each status, including missing versions. This keeps the row rendering simple and testable.

### Accessibility and E2E

The row's accessible name becomes title + subtitle (`owner/repo Up to date (9.3.8)`); the app id remains the accessible description. The E2E already locates rows with `contains(@name,'owner/repo')`, so it keeps working. Any assertions that relied on the removed suffix label must use the detail page instead.

## Risks / Trade-offs

- **The relevant version is less explicit than showing both.** → The detail page still shows both, and the row is easier to scan.
- **Status styling is lost with the suffix label removed.** → Keep the text; add a status icon later only if needed.
- **Long versions can truncate.** → Keep the subtitle to one line with ellipsis; the detail page shows the full value.

## Migration Plan

- No data or behavior migration; it is a presentation change.
- Verify with unit tests, the WayDriver E2E, and screenshots at normal and narrow widths.
