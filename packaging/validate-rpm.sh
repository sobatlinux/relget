#!/usr/bin/env bash
set -euo pipefail

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
version="${1:-$(
    sed -n 's/^version = "\([^"]*\)"$/\1/p' "$root/Cargo.toml" | head -n1
)}"
rpm_dir="${2:-$root/dist/x86_64}"

if [ -z "$version" ]; then
    echo "error: could not determine the expected version" >&2
    exit 2
fi

shopt -s nullglob
rpms=(
    "$rpm_dir/relget-$version"-*.rpm
    "$rpm_dir/relget-gui-$version"-*.rpm
)
shopt -u nullglob

if [ "${#rpms[@]}" -ne 2 ]; then
    echo "error: expected relget and relget-gui RPMs for $version in $rpm_dir" >&2
    printf '  found: %s\n' "${rpms[@]:-none}" >&2
    exit 1
fi

echo "installing ${rpms[*]}"
dnf install -y "${rpms[@]}"

installed="$(relget --version | awk '{print $2}')"
if [ "$installed" != "$version" ]; then
    echo "error: relget --version reported '$installed', expected '$version'" >&2
    exit 1
fi

required=(
    /usr/bin/relget
    /usr/bin/relget-gui
    /usr/share/applications/io.github.sobatlinux.Relget.desktop
    /usr/share/icons/hicolor/scalable/apps/io.github.sobatlinux.Relget.svg
    /usr/share/metainfo/io.github.sobatlinux.Relget.metainfo.xml
)

for path in "${required[@]}"; do
    if [ ! -e "$path" ]; then
        echo "error: missing installed file: $path" >&2
        exit 1
    fi
done

desktop-file-validate /usr/share/applications/io.github.sobatlinux.Relget.desktop
appstreamcli validate /usr/share/metainfo/io.github.sobatlinux.Relget.metainfo.xml

rpm -q relget relget-gui
echo "RPM validation passed: relget $version and relget-gui $version"
