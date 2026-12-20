#!/bin/bash
# Fail when a Cargo.toml feature is not covered by scripts/feature_sweep.sh.
#
# Usage: scripts/check_sweep_coverage.sh
#
# A feature is covered when it appears in one of the feature lists that
# feature_sweep.sh declares (single, chart, backends, backends_quick), or in
# the allowlist below with a one-line reason. It also fails on swept names that
# Cargo.toml no longer defines and on a math backend missing from `backends`. Needs no cargo build: features
# come from `cargo metadata --no-deps` (jq) or, without jq/cargo, from a plain
# parse of the [features] table.
set -euo pipefail

# feature|reason it is not in the sweep lists
allowlist=(
    "default|default set (std + basic-charts), not a combination to sweep"
    "std|alone it only implies alloc/floating-point/animations; the sweep is no-std by design"
    "no_std|alias for floating-point, covered through the floating-point backend"
    "alloc|marker feature; checked by the no-alloc scripts, not the sweep"
    "basic-charts|umbrella of line, bar, pie, each swept alone"
    "advanced-charts|umbrella of scatter, gauge, custom, stacked-charts, line, each swept alone"
    "capture|pulls std (host-only, not in the sweep lists)"
    "micromath|implicit optional-dependency feature behind floating-point"
    "libm|implicit optional-dependency feature behind libm-math"
    "fixed|implicit optional-dependency feature behind fixed-point"
    "cordic|implicit optional-dependency feature behind cordic-math"
)

repo_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$repo_root"
sweep=scripts/feature_sweep.sh
[ -f "$sweep" ] || { echo "error: $sweep not found" >&2; exit 2; }

# Features declared in Cargo.toml.
features=""
if command -v jq >/dev/null 2>&1 && command -v cargo >/dev/null 2>&1 &&
    meta="$(cargo metadata --no-deps --format-version 1 --offline 2>/dev/null)"; then
    features="$(jq -r '.packages[] | select(.manifest_path == "'"$repo_root"'/Cargo.toml") | .features | keys[]' <<<"$meta")"
fi
if [ -z "$features" ]; then
    features="$(awk '
        /^\[/ { in_f = ($0 == "[features]"); next }
        in_f && match($0, /^[A-Za-z0-9_-]+[ \t]*=/) {
            k = substr($0, 1, RLENGTH - 1); gsub(/[ \t]/, "", k); print k
        }' Cargo.toml)"
fi
[ -n "$features" ] || { echo "error: no features found in Cargo.toml" >&2; exit 2; }

# Feature names in the sweep's lists: single="a b", chart="..", backends="..",
# backends_quick=(a b).
swept="$(sed -nE 's/^[[:space:]]*(single|chart|backends|backends_quick)=[("]?([^")]*)[")]?.*/\2/p' "$sweep" | tr -s ' \t' '\n')"
[ -n "$swept" ] || { echo "error: no feature lists found in $sweep" >&2; exit 2; }

in_list() { grep -qxF -- "$1" <<<"$2"; }

allowed=""
for e in "${allowlist[@]}"; do allowed+="${e%%|*}"$'\n'; done

covered=0; allow=0; uncovered=()
while IFS= read -r f; do
    if in_list "$f" "$swept"; then
        covered=$((covered + 1)); echo "covered    $f"
    elif in_list "$f" "$allowed"; then
        allow=$((allow + 1))
        for e in "${allowlist[@]}"; do
            [ "${e%%|*}" = "$f" ] && echo "allowlist  $f  (${e#*|})"
        done
    else
        uncovered+=("$f")
    fi
done <<<"$features"

# Stale names: swept features that Cargo.toml no longer defines.
stale=()
while IFS= read -r f; do
    in_list "$f" "$features" || stale+=("$f")
done < <(sort -u <<<"$swept")

# Math backends that must be in the sweep's own `backends` list (not only in
# backends_quick, which rotates a subset on purpose).
sweep_backends="$(sed -nE 's/^[[:space:]]*backends=[("]?([^")]*)[")]?.*/\1/p' "$sweep" | tr -s ' \t' '\n')"
missing=()
for b in floating-point libm-math fixed-point integer-math cordic-math; do
    in_list "$b" "$sweep_backends" || missing+=("$b")
done

echo
echo "summary: $covered covered by $sweep, $allow allowlisted, ${#uncovered[@]} uncovered, ${#stale[@]} stale, ${#missing[@]} backends missing"
rc=0
if [ "${#uncovered[@]}" -gt 0 ]; then
    echo "uncovered features (add to $sweep or to the allowlist in $0):"
    printf '  %s\n' "${uncovered[@]}"
    rc=1
fi
if [ "${#stale[@]}" -gt 0 ]; then
    echo "stale features (listed in $sweep but not in the Cargo.toml [features] table):"
    printf '  %s\n' "${stale[@]}"
    rc=1
fi
if [ "${#missing[@]}" -gt 0 ]; then
    echo "math backends missing from the backends list of $sweep:"
    printf '  %s\n' "${missing[@]}"
    rc=1
fi
exit "$rc"
