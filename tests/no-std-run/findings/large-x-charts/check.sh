#!/usr/bin/env bash
# Measures, for all five maths backends, where each chart, axis and viewport
# function stops being right for large x, and compares with the limits below.
# Host only; no std/alloc/no_std in the library.
#
#   check.sh           4.5 to 6 minutes on 4 cores, longer on a slow or busy machine
#
# LARGE_X_TIMEOUT: time limit of each backend's run in seconds (default 1800).
# No more jobs run at once than there are cores.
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

# Every process is started with setsid, so that it leads its own process group
# and stopping the group also stops what it started (cargo's compilers).
declare -A job=()   # pid of a running build or case: "backend case"
declare -A clock=() # backend: pid that exits when the backend's time is up

# Signals until the process is gone. Just after the fork the child is still this
# shell: it has no group of its own yet, and a signal can be lost at its exec.
stop() {
    local signal=TERM tries=0
    while kill -0 "$1" 2>/dev/null; do
        kill -s "$signal" -- "-$1" 2>/dev/null || kill -s "$signal" "$1" 2>/dev/null || true
        sleep 0.1
        tries=$((tries + 1))
        [ "$tries" -lt 50 ] || signal=KILL
    done
}
# A child that is signalled before its exec runs the traps below. It must only
# exit: $$ is still the script's pid there.
stop_all() {
    [ "$BASHPID" = "$$" ] || return 0
    local pid
    for pid in "${!job[@]}" "${clock[@]}"; do stop "$pid"; done
    wait
}
interrupted() {
    [ "$BASHPID" = "$$" ] || exit 143
    trap '' INT TERM HUP
    stop_all
    trap - EXIT "$1"
    kill -s "$1" $$
}
trap stop_all EXIT
for signal in INT TERM HUP; do
    # shellcheck disable=SC2064 # the signal name is meant to expand now
    trap "interrupted $signal" "$signal"
done

# Waits until one of the processes $@ has ended; sets the caller's pid and
# status. Not `wait -n`: bash 5.2 can lose a child that ends together with
# others ("no such job").
await() {
    while true; do
        for pid in "$@"; do
            kill -0 "$pid" 2>/dev/null && continue
            status=0
            wait "$pid" || status=$?
            return
        done
        sleep 0.1
    done
}

cores=$(nproc)

# Build everything first: a failed build must not leave an old program to run.
# Link-time optimisation makes the slowest case about a quarter faster.
export CARGO_PROFILE_RELEASE_LTO=fat CARGO_PROFILE_RELEASE_CODEGEN_UNITS=1
declare -A broken=() # backend: exit status of its failed build or run
build_status=0
reap_build() {
    local pid status
    await "${!job[@]}"
    if [ "$status" -ne 0 ]; then
        broken[${job[$pid]}]=$status
        build_status=$status
    fi
    unset "job[$pid]"
}
for b in $backends; do
    while [ "${#job[@]}" -ge "$cores" ]; do reap_build; done
    rm -f "$target/$b/release/large-x-charts" "$target/$b.out" "$target/$b".*.out
    setsid cargo build --release --locked --quiet --features "$b" --target-dir "$target/$b" \
        --jobs $((cores > 5 ? cores / 5 : 1)) </dev/null &
    job[$!]=$b
done
while [ "${#job[@]}" -gt 0 ]; do reap_build; done

# One job per backend, case and kind of x, so that all cores stay busy to the
# end. The cases are those of CASES in src/main.rs; one that is missing here or
# there makes the comparison with the table fail.
cases=$(sed -n '/^const CASES/,/^];/s/^ *("\([a-z0-9_]*\)",.*/\1/p' src/main.rs)
# A job is "case:x". In the order the results are printed; no_x has no x.
parts=()
for c in $cases; do parts+=("$c:whole" "$c:tenth"); done
parts+=(no_x:whole)
# The slowest jobs go first: all of hit_test's large x takes the longest.
slow="hit_test:whole hit_test:tenth zoom_pan_hit_test:whole screen_to_data:whole"
order=$slow
for p in "${parts[@]}"; do
    [[ " $slow " == *" $p "* ]] || order+=" $p"
done
queue=()
declare -A left=() # backend: jobs not yet finished
for p in $order; do
    for b in $backends; do
        queue+=("$b $p")
        left[$b]=$((${left[$b]-0} + 1))
    done
done

# Waits for one case or one clock to end.
reap_run() {
    local pid status b other
    await "${!job[@]}" "${clock[@]}"
    if [ -n "${job[$pid]-}" ]; then
        b=${job[$pid]% *}
        unset "job[$pid]"
    else
        for b in "${!clock[@]}"; do
            [ "${clock[$b]}" != "$pid" ] || break
        done
        unset "clock[$b]"
    fi
    if [ "$status" -eq 0 ]; then
        left[$b]=$((left[$b] - 1))
        # A finished backend's clock must not run out later.
        if [ "${left[$b]}" -eq 0 ] && [ -n "${clock[$b]-}" ]; then
            stop "${clock[$b]}"
            unset "clock[$b]"
        fi
        return 0
    fi
    [ -z "${broken[$b]-}" ] || return 0
    # The backend's run has failed or its time is up: stop the rest of it.
    broken[$b]=$status
    for other in "${!job[@]}"; do
        [ "${job[$other]% *}" != "$b" ] || stop "$other"
    done
}

for entry in "${queue[@]}"; do
    b=${entry% *}
    p=${entry#* }
    while [ "${#job[@]}" -ge "$cores" ]; do reap_run; done
    [ -z "${broken[$b]-}" ] || continue
    if [ -z "${clock[$b]-}" ]; then
        setsid timeout "$limit" sleep infinity </dev/null &
        clock[$b]=$!
    fi
    LARGE_X_STEP=${p#*:} setsid "$target/$b/release/large-x-charts" "${p%:*}" \
        </dev/null >"$target/$b.$p.out" &
    job[$!]=$entry
done
while [ "${#job[@]}" -gt 0 ]; do reap_run; done
stop_all
clock=()

failed=0
fail() {
    echo "FAIL $1: $2" >&2
    failed=1
}

n=0
for b in $backends; do
    n=$((n + 1))
    if [ -n "${broken[$b]-}" ]; then
        fail "$b" "the build or run failed or timed out (status ${broken[$b]})"
        continue
    fi
    # The BACKEND line once, then the results in the order of CASES.
    out=$target/$b.out
    {
        head -n 1 "$target/$b.no_x:whole.out"
        for p in "${parts[@]}"; do
            grep -v '^BACKEND ' "$target/$b.$p.out" || true
        done
    } >"$out"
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
    # A failed build keeps cargo's exit status.
    exit $((build_status ? build_status : 1))
fi
echo "large-x-charts: PASS"
