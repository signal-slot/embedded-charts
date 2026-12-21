#!/usr/bin/env bash
# MSRV sweep: `cargo +1.88.0 check --lib --tests --no-default-features` for each
# chart feature alone and with each math backend alone, plus --all-features and
# the default features.
#
# Usage: scripts/msrv_sweep.sh [--quick]
#   --quick   only the chart-features-alone sets
# Env: CARGO_TARGET_DIR overrides the shared target dir (default: <repo>/target/msrv-sweep).
set -euo pipefail

TOOLCHAIN=1.88.0
CHARTS=(line bar pie donut scatter gauge custom heatmap box-plot error-bars interaction stacked-bars stacked-lines)
BACKENDS=(floating-point libm-math fixed-point cordic-math integer-math)

quick=0
case "${1:-}" in
    "") ;;
    --quick) quick=1 ;;
    *) echo "usage: $0 [--quick]" >&2; exit 2 ;;
esac

cd "$(dirname "${BASH_SOURCE[0]}")/.."
export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-$PWD/target/msrv-sweep}"

if ! rustup toolchain list | grep -q "^$TOOLCHAIN"; then
    rustup toolchain install "$TOOLCHAIN" --profile minimal
fi

log=$(mktemp "${TMPDIR:-$PWD/target}/msrv_sweep.XXXXXX")
trap 'rm -f "$log"' EXIT

# CI sets CARGO_TERM_COLOR=always, so cargo's lines begin with ANSI escapes and an
# anchored '^error' grep would miss every one of them. Strip the escapes (and any
# stray ESC byte) so the report can match the real first error.
strip_ansi() {
    sed -E 's/\x1b\[[0-9;]*[A-Za-z]//g' "$1" | tr -d '\033'
}

# First real error line of a cargo log, never the "build failed, waiting for
# other jobs to finish..." filler.
first_error() {
    local err
    err=$(strip_ansi "$1" | grep -m1 -E '^error' || true)
    if [ -z "$err" ]; then
        err=$(strip_ansi "$1" | grep -v 'waiting for other jobs to finish' | tail -n1)
    fi
    printf '%s' "$err"
}

sets=()   # entries: "<label>|<cargo flags>"
for c in "${CHARTS[@]}"; do
    sets+=("$c|--no-default-features --features $c")
done
if [ "$quick" -eq 0 ]; then
    for c in "${CHARTS[@]}"; do
        for b in "${BACKENDS[@]}"; do
            sets+=("$c,$b|--no-default-features --features $c,$b")
        done
    done
    sets+=("all-features|--all-features" "default|")
fi

start=$SECONDS
failed=()
total=${#sets[@]}
i=0
for entry in "${sets[@]}"; do
    i=$((i + 1))
    label=${entry%%|*}
    flags=${entry#*|}
    # shellcheck disable=SC2086
    if cargo "+$TOOLCHAIN" check --lib --tests $flags >"$log" 2>&1; then
        echo "[$i/$total] ok    $label"
    else
        err=$(first_error "$log")
        echo "[$i/$total] FAIL  $label"
        failed+=("$label: $err")
    fi
done

echo
echo "MSRV $TOOLCHAIN sweep: $((total - ${#failed[@]}))/$total passed in $((SECONDS - start))s"
if [ "${#failed[@]}" -gt 0 ]; then
    echo "Failing sets:"
    printf '  %s\n' "${failed[@]}"
    exit 1
fi
