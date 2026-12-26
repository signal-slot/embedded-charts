#!/usr/bin/env bash
# Measures, for all five maths backends, where each chart, axis and viewport
# function stops being right for large x, and compares with the limits below.
# Host only; no std/alloc/no_std in the library.
#
#   check.sh           about 5 minutes on 4 cores
#
# LARGE_X_TIMEOUT: time limit of each backend's run in seconds (default 1800).
set -euo pipefail
cd "$(dirname "$0")"

limit=${LARGE_X_TIMEOUT:-1800}
target=${CARGO_TARGET_DIR:-$PWD/target}
backends="floating-point libm-math fixed-point integer-math cordic-math"

provider() {
    case $1 in
        floating-point) echo FloatingPointBackend ;;
        libm-math) echo LibmBackend ;;
        fixed-point) echo FixedPointBackend ;;
        integer-math) echo IntegerBackend ;;
        cordic-math) echo CordicBackend ;;
    esac
}

# Expected "last right/first wrong" sample number (newest sample of the window).
# x is that number (whole) or a tenth of it (tenth). One column per backend, in
# the order of $backends. README.md has the same limits as values of x.
expected_table() {
    cat <<'TABLE'
line               whole  16777216/16777217 16777216/16777217 32768/32769       134218/134219     16777216/16777217
line               tenth  163894/163895     163894/163895     163894/163895     163904/163905     163894/163895
line_axes_grid     whole  16777216/16777217 16777216/16777217 32768/32769       134218/134219     16777216/16777217
line_axes_grid     tenth  163894/163895     163894/163895     163894/163895     163904/163905     163894/163895
tick_labels        whole  16777218/16777219 16777218/16777219 16777218/16777219 16777218/16777219 16777218/16777219
tick_labels        tenth  16777218/16777219 16777218/16777219 16777218/16777219 16777218/16777219 16777218/16777219
smooth_line        whole  3355445/3355446   3355445/3355446   32768/32769       33586/33587       3355445/3355446
smooth_line        tenth  20500/20501       20500/20501       20500/20501       143/144           20500/20501
curve_cubic        whole  4194304/4194305   4194304/4194305   32768/32769       33586/33587       4194304/4194305
curve_cubic        tenth  81922/81923       81922/81923       81922/81923       168/169           81922/81923
curve_catmull_rom  whole  3355445/3355446   3355445/3355446   32768/32769       33586/33587       3355445/3355446
curve_catmull_rom  tenth  20500/20501       20500/20501       20500/20501       143/144           20500/20501
curve_bezier       whole  131101/131102     131101/131102     32768/32769       146/147           131101/131102
curve_bezier       tenth  20524/20525       20524/20525       20524/20525       175/176           20524/20525
curve_linear       whole  4194304/4194305   4194304/4194305   32768/32769       33586/33587       4194304/4194305
curve_linear       tenth  81922/81923       81922/81923       81922/81923       168/169           81922/81923
scatter            whole  16777216/16777217 16777216/16777217 16777216/16777217 16777216/16777217 16777216/16777217
scatter            tenth  163894/163895     163894/163895     163894/163895     163894/163895     163894/163895
scatter_axes       whole  16777216/16777217 16777216/16777217 16777216/16777217 16777216/16777217 16777216/16777217
scatter_axes       tenth  163894/163895     163894/163895     163894/163895     163894/163895     163894/163895
error_bars_y       whole  16777216/16777217 16777216/16777217 16777216/16777217 16777216/16777217 16777216/16777217
error_bars_y       tenth  163894/163895     163894/163895     163894/163895     163894/163895     163894/163895
error_bars_xy      whole  8388607/8388608   8388607/8388608   8388607/8388608   8388607/8388608   8388607/8388608
error_bars_xy      tenth  81922/81923       81922/81923       81922/81923       81922/81923       81922/81923
hit_test           whole  16777216/16777217 16777216/16777217 16777216/16777217 16777216/16777217 16777216/16777217
hit_test           tenth  327681/327682     327681/327682     327681/327682     327681/327682     327681/327682
zoom_pan_hit_test  whole  131098/131099     131098/131099     131098/131099     131098/131099     131098/131099
zoom_pan_hit_test  tenth  81930/81931       81930/81931       81930/81931       81930/81931       81930/81931
screen_to_data     whole  4194304/4194305   4194304/4194305   4194304/4194305   4194304/4194305   4194304/4194305
screen_to_data     tenth  2621441/2621442   2621441/2621442   2621441/2621442   2621441/2621442   2621441/2621442
TABLE
}

# Charts that do not read x.
no_x="bar_vertical bar_horizontal stacked_bar stacked_line pie gauge"

# The result lines the run of backend number $1 (1 to 5) must print.
expected() {
    expected_table | awk -v column="$(($1 + 2))" '{
        split($column, limit, "/")
        print "LIMIT", $1, $2, "last=" limit[1], "first=" limit[2]
    }'
    for chart in $no_x; do
        echo "NO_X $chart windows=464 differing=0"
    done
}

# Build everything first: a failed build must not leave an old program to run.
for b in $backends; do
    rm -f "$target/$b/release/large-x-charts"
    cargo build --release --locked --quiet --features "$b" --target-dir "$target/$b"
done

declare -A pids
for b in $backends; do
    timeout "$limit" "$target/$b/release/large-x-charts" >"$target/$b.out" &
    pids[$b]=$!
done

failed=0
fail() {
    echo "FAIL $1: $2" >&2
    failed=1
}

n=0
for b in $backends; do
    n=$((n + 1))
    status=0
    wait "${pids[$b]}" || status=$?
    if [ "$status" -ne 0 ]; then
        fail "$b" "the run failed or timed out (status $status)"
        continue
    fi
    out=$target/$b.out
    echo "== $b"
    cat "$out"
    grep -Eqx "BACKEND .* provider=embedded_charts::math::backends::$(provider "$b")" "$out" ||
        fail "$b" "wrong maths backend"
    # Only the chart, x kind and limits are compared; the rest of a line is detail.
    diff <(expected "$n") <(grep -E '^(LIMIT|NO_X) ' "$out" | sed -E 's/ differing=[0-9]+ wrong_of.*//') ||
        fail "$b" "limits differ (< expected, > measured)"
done

if [ "$failed" -ne 0 ]; then
    echo "large-x-charts: FAILED" >&2
    exit 1
fi
echo "large-x-charts: PASS"
