#!/usr/bin/env bash
# Runs the large-x finding with all five maths backends and compares the limits
# with those in README.md. Host only; no std/alloc/no_std in the library.
#
#   check.sh           about 3 minutes (each backend draws 16.8 million frames)
#
# LARGE_X_TIMEOUT: time limit of each run in seconds (default 900).
set -euo pipefail
cd "$(dirname "$0")"

limit=${LARGE_X_TIMEOUT:-900}
target=${CARGO_TARGET_DIR:-$PWD/target}
backends="floating-point libm-math fixed-point integer-math cordic-math"

# backend  provider                 last correct  first wrong
expected() {
    case $1 in
        floating-point) echo "FloatingPointBackend 16777216 16777217" ;;
        libm-math) echo "LibmBackend 16777216 16777217" ;;
        cordic-math) echo "CordicBackend 16777216 16777217" ;;
        fixed-point) echo "FixedPointBackend 16777216 16777217" ;;
        integer-math) echo "IntegerBackend 16777216 16777217" ;;
    esac
}

mkdir -p "$target"
# Two checks at once would overwrite each other's programs and logs.
exec 9>"$target/large-x.lock"
flock 9

# Ctrl-C reaches neither background jobs nor what `timeout` runs: stop them.
# shellcheck disable=SC2046,SC2317
with_children() { for p in "$@"; do echo "$p" && with_children $(pgrep -P "$p"); done; }
# shellcheck disable=SC2046,SC2317
stop_jobs() { kill $(with_children $(jobs -p)) 2>/dev/null || true; }
trap stop_jobs EXIT

# Build everything first: a failed build must not leave an old program to run.
for b in $backends; do
    rm -f "$target/$b/release/large-x"
    cargo build --release --locked --quiet --features "$b" --target-dir "$target/$b"
done

declare -A pids
for b in $backends; do
    (
        timeout "$limit" "$target/$b/release/large-x" chart >"$target/$b.chart"
        timeout "$limit" "$target/$b/release/large-x" wrap >"$target/$b.wrap"
    ) &
    pids[$b]=$!
done

failed=0
fail() {
    echo "FAIL $1: $2" >&2
    failed=1
}

# require <backend> <file> <extended regex matching a whole line>
require() {
    grep -Eqx -- "$3" "$2" || fail "$1" "no line matches: $3"
}

for b in $backends; do
    if ! wait "${pids[$b]}"; then
        fail "$b" "a run failed or timed out"
        continue
    fi
    read -r provider last first < <(expected "$b")
    chart=$target/$b.chart
    wrap=$target/$b.wrap
    require "$b" "$chart" "BACKEND .* provider=embedded_charts::math::backends::$provider"
    require "$b" "$chart" "ABSOLUTE last_correct=$last first_wrong=$first windows_checked=$((first - 62))"
    require "$b" "$chart" "ACCUMULATOR x_after_300_increments=16777216 columns=1 .*"
    require "$b" "$chart" "PLAIN_SUBTRACTION first_wrong=16777217"
    require "$b" "$chart" "RELATIVE windows=3746 all_same=true largest_end=18446744073709550715"
    require "$b" "$chart" "RELATIVE_UNEVEN all_same=true"
    require "$b" "$wrap" "WRAP pushes=4394968 wrap_at_push=4294968 states_checked=4044 avg_latency_us_min=0 max=0 result_changed=false"

    echo "== $b"
    grep -E '^(ABSOLUTE|FIRST_WRONG|STAGE|ACCUMULATOR|PLAIN|RELATIVE|SPAN)' "$chart" || fail "$b" "no result lines"
    grep -E '^(AT|WRAP)' "$wrap" || fail "$b" "no wrap lines"
done

if [ "$failed" -ne 0 ]; then
    echo "large-x: FAILED" >&2
    exit 1
fi
echo "large-x: PASS (pictures: $target/<backend>.chart)"
