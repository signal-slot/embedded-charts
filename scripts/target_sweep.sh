#!/usr/bin/env bash
# Chart x math-backend sweep on thumbv7em-none-eabihf and riscv32imac-unknown-none-elf.
#
# For each target runs
#   cargo clippy --lib --target T --no-default-features --features <set> -- -D warnings
# over every chart feature alone and every chart feature with each math backend
# alone. Chart and backend features are read from Cargo.toml.
# Keeps going after a failure, lists failing sets with the first error line and
# exits non-zero if any failed.
#
# Usage: scripts/target_sweep.sh [--quick]
#   --quick   chart features alone only (no backends)
# Env:
#   TARGETS           space-separated target list (default: both above)
#   CARGO_TARGET_DIR  shared target dir (default: <repo>/target/target-sweep)
set -euo pipefail

quick=0
for a in "$@"; do
    case "$a" in
        --quick) quick=1 ;;
        -h|--help) sed -n '2,13p' "$0"; exit 0 ;;
        *) echo "unknown argument: $a" >&2; exit 2 ;;
    esac
done

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$root"
export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-$root/target/target-sweep}"
TARGETS="${TARGETS:-thumbv7em-none-eabihf riscv32imac-unknown-none-elf}"

# Chart features: every feature of the "Chart type features" block except the aggregates (`*-charts`).
charts=()
while IFS= read -r f; do charts+=("$f"); done < <(
    awk '/^# Chart type features/{s=1;next} /^# /{s=0} s && /^[a-z0-9-]+ *= *\[/ && $1 !~ /-charts$/{print $1}' Cargo.toml)
# Math backends: the features named in the precedence comment's order.
backends=(floating-point libm-math fixed-point cordic-math integer-math)
for b in "${backends[@]}"; do
    grep -q "^$b *=" Cargo.toml || { echo "backend $b missing from Cargo.toml" >&2; exit 2; }
done
[ "${#charts[@]}" -gt 0 ] || { echo "no chart features found in Cargo.toml" >&2; exit 2; }

sets=()
for c in "${charts[@]}"; do
    sets+=("$c")
    if [ "$quick" -eq 0 ]; then
        for b in "${backends[@]}"; do sets+=("$c,$b"); done
    fi
done

installed="$(rustup target list --installed 2>/dev/null || true)"
for t in $TARGETS; do
    grep -qx "$t" <<<"$installed" || rustup target add "$t"
done

fails=()
total=0
for t in $TARGETS; do
    for s in "${sets[@]}"; do
        total=$((total + 1))
        echo "== $t: $s"
        if out="$(cargo clippy --lib --target "$t" --no-default-features --features "$s" -- -D warnings 2>&1)"; then
            :
        else
            # Strip ANSI colours (CARGO_TERM_COLOR=always), prefer the first error,
            # fall back to a warning other than cargo's "build failed, waiting".
            plain="$(sed -E $'s/\033\\[[0-9;]*[A-Za-z]//g' <<<"$out")"
            first="$(grep -m1 -E '^error' <<<"$plain" || true)"
            [ -n "$first" ] || first="$(grep -E '^warning' <<<"$plain" | grep -v -m1 'build failed, waiting' || true)"
            [ -n "$first" ] || first="$(tail -n1 <<<"$plain")"
            fails+=("$t | $s | $first")
        fi
    done
done

echo
echo "checked $total sets on: $TARGETS (${#fails[@]} failed)"
if [ "${#fails[@]}" -gt 0 ]; then
    echo "FAILED:"
    printf '  %s\n' "${fails[@]}"
    exit 1
fi
echo "all passed"
