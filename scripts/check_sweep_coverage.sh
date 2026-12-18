#!/usr/bin/env bash
# Fail when a Cargo.toml feature is not covered by scripts/feature_sweep.sh.
#
# Usage: scripts/check_sweep_coverage.sh [path/to/Cargo.toml]   (default ./Cargo.toml)
#
# Reads the `single`, `chart` and `backends` lists of feature_sweep.sh and the
# [features] table of the given Cargo.toml. Exit 1 when
#   - a feature is in none of those lists and not in the allow-list below, or
#   - the sweep lists a feature Cargo.toml no longer has, or
#   - a math backend named below is missing from the sweep's `backends`.
set -u

script_dir="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
sweep="$script_dir/feature_sweep.sh"
toml="${1:-./Cargo.toml}"

[ -f "$toml" ] || { echo "error: $toml not found" >&2; exit 2; }
[ -f "$sweep" ] || { echo "error: $sweep not found" >&2; exit 2; }

# Umbrella, alias and wiring features that the sweep does not list on purpose.
allow="default std no_std alloc basic-charts advanced-charts capture"
#   default         umbrella: std + basic-charts, covered by the normal CI jobs
#   std, no_std     environment selectors; both just enable floating-point
#   alloc           heap opt-in, covered by scripts/no_alloc_check.sh
#   basic-charts    umbrella of line, bar, pie (each swept)
#   advanced-charts umbrella of scatter, gauge, custom, stacked-charts, line
#   capture         host-only screenshot/GIF support, pulls std

# Math backends that must be listed in the sweep's `backends`.
backend_names="floating-point libm-math fixed-point integer-math cordic-math"

get_list() { sed -n -E "s/^[[:space:]]*$1=\"([^\"]*)\".*/\1/p" "$sweep" | head -n1; }
single="$(get_list single)"; chart="$(get_list chart)"; backends="$(get_list backends)"
for v in single chart backends; do
    [ -n "${!v}" ] || { echo "error: could not find \`$v\` in $sweep" >&2; exit 2; }
done

features="$(awk '
    /^\[/ { in_f = ($0 ~ /^\[features\][[:space:]]*$/); next }
    in_f && match($0, /^[[:space:]]*"?[A-Za-z0-9_-]+"?[[:space:]]*=/) {
        n = substr($0, RSTART, RLENGTH); sub(/[[:space:]]*=$/, "", n); gsub(/[" \t]/, "", n); print n
    }' "$toml")"
[ -n "$features" ] || { echo "error: no [features] found in $toml" >&2; exit 2; }
features="$(echo "$features" | tr "\n" " ")"

in_list() { case " $2 " in *" $1 "*) return 0 ;; esac; return 1; }
swept="$single $chart $backends"
rc=0

missing=""
for f in $features; do
    in_list "$f" "$swept" || in_list "$f" "$allow" || missing="$missing $f"
done
if [ -n "$missing" ]; then
    echo "FAIL: features not covered by $(basename "$sweep") (add to single/chart/backends or the allow-list):"
    for f in $missing; do echo "  $f"; done
    rc=1
fi

stale=""
for f in $(echo "$swept" | tr " " "\n" | sort -u); do
    in_list "$f" "$features" || stale="$stale $f"
done
if [ -n "$stale" ]; then
    echo "FAIL: sweep lists features $toml does not have:"
    for f in $stale; do echo "  $f"; done
    rc=1
fi

nobackend=""
for b in $backend_names; do
    in_list "$b" "$backends" || nobackend="$nobackend $b"
done
if [ -n "$nobackend" ]; then
    echo "FAIL: math backends missing from the sweep's \`backends\`:"
    for b in $nobackend; do echo "  $b"; done
    rc=1
fi

[ "$rc" = 0 ] && echo "ok: every feature in $toml is covered by the sweep"
exit "$rc"
