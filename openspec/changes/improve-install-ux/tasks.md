# Tasks

## 1. Progress primitives

- [ ] 1.1 Add a `Progress` trait and `NoProgress` sink to the core; verify a custom sink receives download/transaction events and the no-op sink leaves operations unchanged.
- [ ] 1.2 Add chunked `download_with_progress` with a 64 KiB read loop and a `.part` rename; verify known-total and unknown-total progress events with a mock server.
- [ ] 1.3 Add `command::run_streaming` that drains stdout and stderr concurrently, forwards lines, and retains the full output; verify a fake script writing to both streams cannot deadlock.
- [ ] 1.4 Wire `Dnf5` install/remove through streaming and the progress sink; verify lines are forwarded, transaction ids are retained, and failures still surface.

## 2. CLI progress

- [ ] 2.1 Implement `StderrProgress` for download and transaction events with TTY and non-TTY rendering; verify the non-TTY path emits readable periodic lines and ends with a newline.
- [ ] 2.2 Thread progress through install/upgrade/remove and suppress it together with human output in JSON mode; verify stdout stays clean.

## 3. Cache management

- [ ] 3.1 Add `cache::inspect` and `cache::clean` that only touch direct regular files and skip symlinks/subdirectories; verify file counts, byte totals, empty caches, symlinks, and nested directories.
- [ ] 3.2 Add `relget cache list` and `relget cache clean`, including JSON reports; verify clean removes cached files without touching the RPM database.

## 4. Machine output

- [ ] 4.1 Add `--json` to install/upgrade/remove/cache and move prompts to stderr; verify a successful install emits one parseable object.
- [ ] 4.2 Enrich `UpgradeResult` with package/EVR/transaction data and emit a JSON array for upgrades; verify a partially failed multi-app upgrade emits a valid array and exits non-zero.
- [ ] 4.3 Verify JSON purity: prompts and progress appear only on stderr, and a failed single-app command writes no JSON to stdout.

## 5. Documentation

- [ ] 5.1 Document progress, `cache list`/`cache clean`, and JSON mutation output in the README; verify the documented commands run as written.

## 6. Verification

- [ ] 6.1 Run `cargo fmt --check`, clippy with `-D warnings`, the full test suite, and OpenSpec validation; verify all pass.
- [ ] 6.2 Smoke-test cache cleaning against a temporary cache directory and streamed progress with the injected-dnf5 path; verify install/remove semantics are unchanged.

## Workflow follow-up

- Archive the change after review and CI is green.
