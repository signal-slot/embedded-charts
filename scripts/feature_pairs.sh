#!/bin/bash
# Pairwise chart-feature sweep.
#
# Usage: scripts/feature_pairs.sh [--backend NAME] [--all-backends]
#                                 [--target TRIPLE] [--quick]
#
# For every unordered pair of distinct chart features A,B runs
#   cargo clippy --lib --tests --no-default-features --features A,B,BACKEND -- -D warnings
#
#   --backend NAME     math backend: floating-point (default), libm-math,
#                      fixed-point, integer-math or cordic-math
#   --all-backends     loop over all five backends
#   --target TRIPLE    run `cargo clippy --lib --target TRIPLE` instead
#                      (no --tests); the target is installed with rustup if missing
#   --quick            only pairs that include `line` or `bar` (for CI)
#
# Failures are collected and printed as a table at the end (one line per
# combination with its first error line). Exit status is 1 if any failed.
# All builds share one CARGO_TARGET_DIR (default target/feature-pairs).

set -euo pipefail

repo_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$repo_root"

charts=(line bar pie donut scatter gauge custom heatmap box-plot error-bars interaction stacked-bars stacked-lines)
all_backends=(floating-point libm-math fixed-point integer-math cordic-math)
backends=(floating-point)
target=""
quick=0

die() { echo "error: $*" >&2; exit 2; }

while [ $# -gt 0 ]; do
    case "$1" in
        --backend)
            [ $# -ge 2 ] || die "--backend needs a value"
            backends=("$2")
            shift 2
            ;;
        --backend=*)
            backends=("${1#--backend=}")
            shift
            ;;
        --all-backends)
            backends=("${all_backends[@]}")
            shift
            ;;
        --target)
            [ $# -ge 2 ] || die "--target needs a value"
            target="$2"
            shift 2
            ;;
        --target=*)
            target="${1#--target=}"
            shift
            ;;
        --quick)
            quick=1
            shift
            ;;
        -h | --help)
            sed -n '2,19p' "${BASH_SOURCE[0]}" | sed 's/^# \{0,1\}//'
            exit 0
            ;;
        *)
            die "unknown argument: $1"
            ;;
    esac
done

for b in "${backends[@]}"; do
    case " ${all_backends[*]} " in
        *" $b "*) ;;
        *) die "unknown backend: $b (one of: ${all_backends[*]})" ;;
    esac
done

export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-$repo_root/target/feature-pairs}"

if [ -n "$target" ]; then
    if ! rustup target list --installed | grep -qx "$target"; then
        echo "Installing target $target ..."
        rustup target add "$target"
    fi
fi

log="$(mktemp)"
trap 'rm -f "$log"' EXIT

total=0
failed=0
failures=()

for backend in "${backends[@]}"; do
    n=${#charts[@]}
    for ((i = 0; i < n; i++)); do
        for ((j = i + 1; j < n; j++)); do
            a="${charts[i]}"
            b="${charts[j]}"
            if [ "$quick" -eq 1 ] && [ "$a" != line ] && [ "$a" != bar ] && [ "$b" != line ] && [ "$b" != bar ]; then
                continue
            fi
            feats="$a,$b,$backend"
            args=(clippy --lib)
            if [ -n "$target" ]; then
                args+=(--target "$target")
            else
                args+=(--tests)
            fi
            args+=(--no-default-features --features "$feats" -- -D warnings)
            total=$((total + 1))
            echo "[$total] cargo ${args[*]}"
            if ! cargo "${args[@]}" >"$log" 2>&1; then
                failed=$((failed + 1))
                first="$(grep -m1 -E '^(error|warning)' "$log" || true)"
                [ -n "$first" ] || first="$(tail -n 1 "$log")"
                failures+=("$feats | $first")
                echo "  FAILED: $first"
            fi
        done
    done
done

echo
echo "=== feature pair sweep: $total combinations, $failed failed ==="
if [ "$failed" -gt 0 ]; then
    printf '%s\n' "combination | first error"
    printf '%s\n' "------------|------------"
    printf '%s\n' "${failures[@]}"
    exit 1
fi
echo "all combinations passed"
