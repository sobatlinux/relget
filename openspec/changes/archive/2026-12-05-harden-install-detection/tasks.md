# Tasks

## 1. Header metadata primitives

- [x] 1.1 Add `AssetMetadata` and `UpdateStatus::Unknown` to the core, and verify `unknown` serializes without changing existing status values.
- [x] 1.2 Add `download::fetch_prefix(url, max_bytes)` with a `Range` request and a bounded read; verify a mock server receives the range and a server that ignores it still yields no more than the cap.
- [x] 1.3 Add `rpm::query_prefix(bytes)` using a temporary `.rpm` file and the existing `rpm -qp` query; verify it parses a real 64 KiB prefix of a cached RPM and rejects non-RPM bytes.

## 2. State schema v2

- [x] 2.1 Add schema v2 with an `asset_metadata` table and an `apps.candidate_evr` column; verify a fresh database and a simulated v1 database both migrate to version 2 and reopen cleanly.
- [x] 2.2 Add save/load for asset metadata keyed by app plus asset URL, validating size and digest on lookup; verify cache hit, size mismatch, and digest mismatch cases.

## 3. Check and list

- [x] 3.1 Make `check` read header metadata (from cache or a prefix fetch), discover and persist `package_name`, and compare the header EVR; verify a tag that differs from the package version still decides from the EVR.
- [x] 3.2 Add the fallback path: a header failure warns that the comparison is approximate and uses the tag for a known package, while an unknown package name reports `unknown`; verify human and JSON output.
- [x] 3.3 Make `list` use the persisted candidate EVR and discovered package name; verify up-to-date, update-available, unknown, and not-installed states.
- [x] 3.4 Add a CLI integration test where a mock asset server serves a 64 KiB prefix of an installed cached RPM alongside a misleading high tag, and verify `check` reports up to date and persists the package name.
- [x] 3.5 Verify against a real installed GitHub app (`gh` from `cli/cli`): add it, run `check`, and confirm the exact installed EVR is detected without downloading the full asset.
- [x] 3.6 Verify installation still downloads the full RPM and performs checksum/signature verification after a header-only check, using the injected-dnf5 test path.

## 4. CI

- [x] 4.1 Add `.github/workflows/ci.yml` with a formatting/clippy job and a Fedora container test job; verify the workflow is valid and its commands match the local build steps.
- [x] 4.2 Install `rustfmt` and `clippy`, run formatting and clippy locally, and fix any warnings; verify both commands exit clean.

## 5. Documentation

- [x] 5.1 Update the README with pre-existing install detection, header metadata, fallback/unknown behavior, and CI; verify each documented `check` workflow runs as written.

## 6. Verification

- [x] 6.1 Run the full test suite and `openspec validate --strict`; verify all tests and validation pass.
- [x] 6.2 Re-run `check` against `gh` and a fresh tracked source; verify rate-limit and ETag cache behavior is unchanged.

## Workflow follow-up

- Archive the change after review and the real-install verification passes.
