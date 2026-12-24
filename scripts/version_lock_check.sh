#!/usr/bin/env bash
# Find Cargo.lock files left behind by a version bump of the root crate.
#
# Usage: scripts/version_lock_check.sh [--root DIR]
#   --root DIR   repository to check (default: the one holding this script).
#                DIR must be the top of a git checkout: only tracked files are read.
#
# Every tracked Cargo.lock with an `embedded-charts` entry that has no `source`
# line (the root crate itself, or a path dependency) must give the version that
# the root Cargo.toml declares. All stale files are listed with the version
# found. Lock files without such an entry are ignored. This part needs no
# network and no build.
#
# Every tracked nested Cargo.toml with a [workspace] table is a crate with its
# own lock file, so the Cargo.lock next to it must be tracked too. Without this,
# a removed or never committed lock file would just drop out of the check.
#
# Then `cargo metadata --locked` runs for the root crate only, to catch a root
# lock file that is out of date in any other way. It needs cargo and the
# dependencies in cargo's cache or network access to fetch them (set
# CARGO_NET_OFFLINE=true to forbid the latter).
#
# Exit status: 0 all good; 1 a stale or missing lock file, no lock file with
# embedded-charts at all, or `cargo metadata --locked` failed; 2 bad usage or
# the check could not run.
#
# To refresh a stale lock file, run from the repository root, for the directory
# DIR of that file (`.` for the root):
#   cargo metadata --offline --format-version 1 --manifest-path DIR/Cargo.toml >/dev/null
# With the dependencies cached this changes only the embedded-charts version
# line; drop --offline if cargo reports a missing package. Running from the root
# avoids the per-directory rust-toolchain.toml files. Commit the lock files
# together with the version bump.
#
# For a missing lock file, restore a removed one from git, or create a new one
# with the same command without --offline; then `git add` it (-f if ignored).
set -euo pipefail

usage="usage: $0 [--root DIR]"
root=""
while [ $# -gt 0 ]; do
    case "$1" in
        --root)
            if [ $# -lt 2 ] || [ -z "$2" ]; then echo "$usage" >&2; exit 2; fi
            root="$2"
            shift 2
            ;;
        -h | --help) echo "$usage"; exit 0 ;;
        *) echo "$usage" >&2; exit 2 ;;
    esac
done
[ -n "$root" ] || root="$(dirname "${BASH_SOURCE[0]}")/.."
cd -- "$root" || { echo "error: cannot enter $root" >&2; exit 2; }
[ -f Cargo.toml ] || { echo "error: no Cargo.toml in $PWD" >&2; exit 2; }

# `version` in the [package] table of the root manifest.
version="$(awk '
    /^\[/ { in_p = /^\[package\][ \t]*(#.*)?\r?$/; next }
    in_p && /^version[ \t]*=[ \t]*"/ { split($0, q, "\""); print q[2]; exit }
' Cargo.toml)"
[ -n "$version" ] || { echo "error: no [package] version in $PWD/Cargo.toml" >&2; exit 2; }

# In a directory that is not the top of a checkout, ls-files would silently
# list only part of a repository, or nothing.
if ! prefix="$(git rev-parse --show-prefix)" || [ -n "$prefix" ]; then
    echo "error: $PWD is not the top of a git checkout" >&2
    exit 2
fi
list="$(git -c core.quotePath=false ls-files -- Cargo.lock '*/Cargo.lock')" ||
    { echo "error: git ls-files failed" >&2; exit 2; }

# Versions of the embedded-charts entries without a source line, one per line.
local_versions() {
    awk '
        function flush() {
            if (name == "embedded-charts" && !source) print ver
            name = ""; ver = ""; source = 0
        }
        { sub(/\r$/, "") }
        /^\[/ { flush() }
        /^name = / { split($0, q, "\""); name = q[2] }
        /^version = "/ { split($0, q, "\""); ver = q[2] }
        /^source = / { source = 1 }
        END { flush() }
    ' "$1"
}

checked=0
stale=0
while IFS= read -r lock; do
    [ -n "$lock" ] || continue
    [ -f "$lock" ] || { echo "error: tracked file $lock is missing" >&2; exit 2; }
    found="$(local_versions "$lock")" || { echo "error: cannot read $lock" >&2; exit 2; }
    [ -n "$found" ] || continue
    checked=$((checked + 1))
    while IFS= read -r v; do
        if [ "$v" != "$version" ]; then
            echo "stale: $lock has embedded-charts $v, Cargo.toml has $version"
            stale=$((stale + 1))
        fi
    done <<<"$found"
done <<<"$list"

manifests="$(git -c core.quotePath=false ls-files -- '*/Cargo.toml')" ||
    { echo "error: git ls-files failed" >&2; exit 2; }
unlocked=0
while IFS= read -r manifest; do
    [ -n "$manifest" ] || continue
    [ -f "$manifest" ] || { echo "error: tracked file $manifest is missing" >&2; exit 2; }
    # [workspace] or [workspace.*], with any spacing and a trailing comment.
    rc=0
    grep -qE '^[[:space:]]*\[[[:space:]]*workspace[[:space:]]*[].]' "$manifest" || rc=$?
    [ "$rc" -le 1 ] || { echo "error: cannot read $manifest" >&2; exit 2; }
    [ "$rc" -eq 0 ] || continue
    lock="${manifest%Cargo.toml}Cargo.lock"
    if ! grep -qxF -- "$lock" <<<"$list"; then
        echo "no lock file: crate ${manifest%/Cargo.toml} has no tracked $lock"
        unlocked=$((unlocked + 1))
    fi
done <<<"$manifests"

status=0
if [ "$unlocked" -gt 0 ]; then
    echo "error: $unlocked nested crates without a tracked Cargo.lock; restore the file from git, or create it with" >&2
    echo "    cargo metadata --format-version 1 --manifest-path DIR/Cargo.toml >/dev/null" >&2
    echo "and 'git add' it (DIR is the crate named above)" >&2
    status=1
fi
if [ "$checked" -eq 0 ]; then
    echo "error: no tracked Cargo.lock has an embedded-charts entry without a source" >&2
    status=1
elif [ "$stale" -gt 0 ]; then
    echo "error: $stale stale of $checked lock file entries; see the header of this script to refresh them" >&2
    status=1
else
    echo "ok: $checked lock files have embedded-charts $version"
fi

# cargo metadata prints the whole graph on stdout; only its errors matter here.
if ! errors="$(cargo metadata --locked --format-version 1 2>&1 >/dev/null)"; then
    echo "error: 'cargo metadata --locked' failed for the root crate:" >&2
    printf '%s\n' "$errors" | sed 's/^/    /' >&2
    status=1
else
    echo "ok: cargo metadata --locked passes for the root crate"
fi

exit "$status"
