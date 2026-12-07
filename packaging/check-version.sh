#!/usr/bin/env bash
set -euo pipefail

tag="${1:-${GITHUB_REF_NAME:-}}"
if [ -z "$tag" ]; then
    echo "usage: $0 v<version>" >&2
    exit 2
fi

if [[ "$tag" != v* ]]; then
    echo "error: release tag '$tag' must start with 'v'" >&2
    exit 1
fi

tag_version="${tag#v}"
root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"

cargo_version="$(
    sed -n 's/^version = "\([^"]*\)"$/\1/p' "$root/Cargo.toml" | head -n1
)"
spec_version="$(
    sed -n 's/^Version:[[:space:]]*\([^[:space:]]*\).*$/\1/p' "$root/packaging/relget.spec" | head -n1
)"

if [ -z "$cargo_version" ]; then
    echo "error: could not read the workspace version from Cargo.toml" >&2
    exit 1
fi

if [ -z "$spec_version" ]; then
    echo "error: could not read the version from packaging/relget.spec" >&2
    exit 1
fi

status=0
if [ "$tag_version" != "$cargo_version" ]; then
    echo "error: tag version '$tag_version' does not match Cargo version '$cargo_version'" >&2
    status=1
fi
if [ "$tag_version" != "$spec_version" ]; then
    echo "error: tag version '$tag_version' does not match spec version '$spec_version'" >&2
    status=1
fi

if [ "$status" -ne 0 ]; then
    exit "$status"
fi

echo "version check passed: $tag_version (tag, Cargo.toml, and relget.spec agree)"
