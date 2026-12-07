# Design

## Context

See `proposal.md` - Why. Human output is currently hand-formatted in each command: `list` and `check` use fixed double spaces, `resolve` uses fixed label padding, and other commands use one-off sentences. `--json` output is already stable and must not change.

## Goals / Non-Goals

**Goals:**

- One shared presentation layer for tables and field blocks.
- Computed column widths, two-space gaps, optional ANSI color.
- Friendly application names and short timestamps in human output.
- Plain output when piped or `NO_COLOR` is set.
- Keep progress/warnings on stderr and JSON untouched.

**Non-Goals:**

- Bordered tables or a TUI.
- Changing command semantics, JSON fields, or progress rendering.
- Truncation to terminal width; long rows may wrap naturally.

## Decisions

### Small internal renderer, `unicode-width` only

Add `crates/relget-cli/src/output.rs`:

```rust
pub enum Style { Bold, Green, Yellow, Dim }
pub struct Cell { text: String, style: Option<Style> }
pub struct Table { headers: Vec<String>, rows: Vec<Vec<Cell>> }
pub struct Fields { rows: Vec<(String, Cell)> }

impl Table { pub fn new(headers: &[&str]) -> Self; pub fn row(&mut self, cells: Vec<Cell>); pub fn render(&self, color: bool) -> String; }
impl Fields { pub fn new() -> Self; pub fn field(&mut self, label: &str, value: impl Into<String>); pub fn styled(...); pub fn render(&self, color: bool) -> String; }
```

- Widths come from `unicode_width::UnicodeWidthStr::width`, so Unicode tags/names align correctly.
- Columns are separated by two spaces; no borders or separators.
- Headers are uppercase and bold on a TTY.
- Cells are padded after the ANSI reset so colored spaces don't leak.
- Rows are `trim_end`-ed to avoid trailing whitespace.
- `Fields` aligns labels to the longest label plus two spaces.

No `comfy-table`/`tabled`: the desired output is borderless whitespace columns, and a small renderer is easier to keep stable than configuring a table framework to remove its borders.

### Color policy

`color_enabled()` returns true only when:

- `stdout().is_terminal()`,
- `NO_COLOR` is unset,
- `TERM` is not `dumb`.

Styles:

| Value | Style |
|---|---|
| up to date / installed / upgraded / removed | green |
| update available | yellow |
| not installed / unknown / skipped / up to date no-op | dim |
| headers | bold |

Warnings, notes, errors, prompts, and progress remain on stderr and keep their current prefixes.

### Command mapping

| Command | Shape | Fields/columns |
|---|---|---|
| `list` | table | APPLICATION, STATUS, UPSTREAM, INSTALLED, CHECKED |
| `check` | table | APPLICATION, STATUS, UPSTREAM, INSTALLED, ASSET |
| `upgrade` | table | APPLICATION, ACTION, PACKAGE, VERSION, TRANSACTION |
| `add` | fields + next steps | Application, Status; then `relget install …` |
| `install` | fields | Application, Action, Package, Version, Transaction |
| `resolve` | fields | Application, Release, Asset, URL, Size, Digest |
| `remove` | fields | Application, Action, Package, Version, Transaction |
| `untrack` | fields | Application, Action, Package |
| `cache list/clean` | fields | Action, Files, Size |

- Tables use `app.display_name()` (`owner/repo#selector`); JSON keeps full ids.
- `checked` is shortened to `YYYY-MM-DD HH:MMZ`; malformed or missing values fall back to the raw value or `never`.
- Missing installed/upstream values use `unknown` or `not installed`, matching the current state semantics.
- `upgrade` collects `MutationOutcome`s and prints one table after processing; per-application progress and plan previews remain on stdout/stderr as today, but the final one-off "complete" lines are replaced by the table.
- `install` prints one field block after `prepare_and_install`; skipped/new-source cleanup is represented in the block or a following note.
- `add` prints its field block and keeps the suggested `resolve`/`install` commands.

### JSON and pipes

The `--json` paths are untouched: `AppView`, `CheckReport`, `MutationOutcome`, `ResolveReport` JSON, and `CacheReport` JSON keep their existing fields. Human tables are only built when `--json` is not set. Piped output still gets aligned text, but no ANSI.

## Risks / Trade-offs

- **Long application ids widen tables.** → Friendly names reduce length; rows may wrap in narrow terminals. No truncation by default.
- **ANSI width calculations.** → Measure plain text before adding sequences; unit-test colored and plain rendering.
- **Upgrade refactor changes progress lines.** → Keep preparation/download/plan output; only replace the final per-app result line with the summary table.
- **Unicode widths.** → Use `unicode-width` rather than `chars().count()`.
- **Tests assert old wording.** → Update CLI tests to the new field labels and table headers; keep JSON assertions unchanged.

## Migration Plan

- No data or command changes; presentation only.
- Update CLI integration tests and README examples.
- Verify plain piped output, TTY color behavior (unit-level), JSON stability, and the full test suite.
