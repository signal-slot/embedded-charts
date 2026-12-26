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
# All builds share one CARGO_TARGET_DIR (default target/feature-pairs). In that
# default directory the crate's own artifacts are removed after each
# combination; a CARGO_TARGET_DIR you set is not cleaned.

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
            sed -n '2,21p' "${BASH_SOURCE[0]}" | sed 's/^# \{0,1\}//'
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

# Only a target dir of our own is cleaned between combinations (see below).
own_target=0
[ -n "${CARGO_TARGET_DIR:-}" ] || own_target=1
export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-$repo_root/target/feature-pairs}"
# Keep intermediate artifacts there too: a build-dir from your cargo config would
# otherwise receive them, and the clean below would reach into it.
if [ "$own_target" -eq 1 ]; then
    export CARGO_BUILD_BUILD_DIR="$CARGO_TARGET_DIR"
fi

if [ -n "$target" ]; then
    if ! rustup target list --installed | grep -qx "$target"; then
        echo "Installing target $target ..."
        rustup target add "$target"
    fi
fi

clean_args=(clean -p embedded-charts)
# Without --target, cargo clean leaves the target triple's directory alone.
[ -z "$target" ] || clean_args+=(--target "$target")

log="$(mktemp)"
trap 'rm -f "$log"' EXIT

# Print the one log line worth reporting for a failing cargo run: the first
# error line (error: ..., error[E0308]: ..., 'error: linking with ... failed'),
# else the first warning, else the last line of the log. CI sets
# CARGO_TERM_COLOR=always, so cargo's lines start with ANSI escapes; they are
# stripped first, both so the anchored patterns match and so the report itself
# holds no escape codes. 'warning: build failed, waiting for other jobs to
# finish...' is cargo's noise about an error it already reported, never the
# reason for the failure, so it is skipped.
first_error_line() {
    local log="$1" line plain esc
    esc="$(printf '\033')"
    plain="$(sed -E "s/${esc}\[[0-9;]*[A-Za-z]//g" "$log")"
    line="$(printf '%s\n' "$plain" | awk '
        {
            if (err == "" && /^error/) err = $0
            if (warn == "" && /^warning/ && $0 !~ /build failed, waiting/) warn = $0
            if ($0 !~ /build failed, waiting/) last = $0
        }
        END {
            if (err != "") print err
            else if (warn != "") print warn
            else if (last != "") print last
        }
    ')"
    [ -n "$line" ] || line="cargo reported no error line"
    printf '%s\n' "$line"
}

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
                first="$(first_error_line "$log")"
                failures+=("$feats | $first")
                echo "  FAILED: $first"
            fi
            # Each combination leaves its own artifacts of this crate behind
            # (tens of GB with --all-backends); keep only the dependencies.
            if [ "$own_target" -eq 1 ] && ! cargo "${clean_args[@]}" >"$log" 2>&1; then
                echo "  warning: cargo ${clean_args[*]} failed: $(first_error_line "$log")" >&2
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
