#!/usr/bin/env bash
# Run rustdoc with -D warnings for each chart feature alone, for the default
# feature set and for --all-features. Keeps going after a failure, prints a
# table of failing sets with the first warning/error line, and exits non-zero
# if any set failed.
#
# Usage: scripts/rustdoc_sweep.sh [--quick]
#   --quick  default, all-features and 4 single features only
set -euo pipefail

cd "$(dirname "$0")/.."

quick=0
case "${1:-}" in
    "") ;;
    --quick) quick=1 ;;
    *) echo "usage: $0 [--quick]" >&2; exit 2 ;;
esac

# Chart features alone; none of them needs a math backend to document.
if [ "$quick" = 1 ]; then
    sets=(default all line pie heatmap stacked-bars)
else
    sets=(default all line bar pie donut scatter gauge custom heatmap
          box-plot error-bars interaction stacked-bars stacked-lines)
fi

tmp="$(mktemp)"
trap 'rm -f "$tmp"' EXIT

fail_names=()
fail_msgs=()
for set in "${sets[@]}"; do
    case "$set" in
        default) args=() ;;
        all) args=(--all-features) ;;
        *) args=(--no-default-features --features "$set") ;;
    esac
    echo "== rustdoc: $set"
    if RUSTDOCFLAGS='-D warnings' cargo doc --no-deps --lib "${args[@]}" >"$tmp" 2>&1; then
        echo "   ok"
    else
        # Strip ANSI colour codes (CARGO_TERM_COLOR=always) before matching;
        # prefer the first real error, then the first warning (denied by
        # -D warnings), and skip cargo's "build failed, waiting" noise.
        plain="$(sed -E 's/\x1b\[[0-9;]*[A-Za-z]//g' "$tmp" | grep -v -E 'build failed, waiting|^error: could not document' || true)"
        msg="$(grep -m1 -E '^error' <<<"$plain" || true)"
        [ -n "$msg" ] || msg="$(grep -m1 -E '^warning' <<<"$plain" || true)"
        fail_names+=("$set")
        fail_msgs+=("${msg:-unknown failure (see cargo output)}")
        echo "   FAILED: ${fail_msgs[-1]}"
    fi
done

echo
echo "rustdoc sweep: ${#sets[@]} sets, ${#fail_names[@]} failed"
if [ "${#fail_names[@]}" -gt 0 ]; then
    printf '%-16s %s\n' "SET" "FIRST ERROR"
    for i in "${!fail_names[@]}"; do
        printf '%-16s %s\n' "${fail_names[$i]}" "${fail_msgs[$i]}"
    done
    exit 1
fi
