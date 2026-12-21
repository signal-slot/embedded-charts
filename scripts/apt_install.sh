#!/usr/bin/env bash
# Install system packages with apt, tolerating an unavailable third-party
# repository (e.g. packages.microsoft.com answering 403 on GitHub runners).
#
# Usage: scripts/apt_install.sh [apt-get install flags] <package>...
#
# 1. `apt-get update`. If it fails, a ::warning:: is printed and the update is
#    retried with only the distribution's own sources (files of
#    sources.list.d whose name contains "ubuntu" or "debian", plus
#    sources.list). Only if that also fails does the script fail.
# 2. `apt-get install -y` of the arguments with the normal sources. A failure
#    here always fails the script.
#
# APT_INSTALL_ETC_DIR (default /etc/apt) overrides the apt configuration
# directory the fallback reads; it exists for testing.
set -euo pipefail

if [ "$#" -eq 0 ]; then
    echo "usage: $0 [apt-get install flags] <package>..." >&2
    exit 2
fi

sudo=()
if [ "$(id -u)" -ne 0 ]; then
    sudo=(sudo)
fi

etc=${APT_INSTALL_ETC_DIR:-/etc/apt}
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT

if ! "${sudo[@]}" apt-get update 2>"$tmp/update.err"; then
    cat "$tmp/update.err" >&2
    reason=$(grep -E '^(E|Err):' "$tmp/update.err" | head -n 3 | tr '\n' ' ' || true)
    echo "::warning::apt-get update failed (${reason:-see log}); retrying with the distribution's own sources only"
    mkdir "$tmp/parts"
    for f in "$etc"/sources.list.d/*ubuntu* "$etc"/sources.list.d/*debian*; do
        [ -f "$f" ] && cp "$f" "$tmp/parts/"
    done
    chmod -R a+rX "$tmp"
    "${sudo[@]}" apt-get update \
        -o "Dir::Etc::SourceParts=$tmp/parts" \
        -o "Dir::Etc::SourceList=$etc/sources.list"
fi

"${sudo[@]}" apt-get install -y "$@"
