#!/usr/bin/env bash
# Draws the scenarios without a maths backend as thumbv6m-none-eabi code on
# QEMU's mps2-an385 (a Cortex-M3 running Cortex-M0 code) and compares every
# line with the host program built from the same sources in the same run.
# No expected value is stored.
#
#   tests/no-std-run/no-backend/check.sh
#
# Exit status: 0 all lines match, 1 a difference or a failure, 2 a tool is
# missing or the build failed.
#
# Needs: qemu-system-arm (or QEMU=<path>) and the Rust target
# thumbv6m-none-eabi. QEMU_TIMEOUT is in seconds (default 120).
# NOBACKEND_SELFTEST=panic|hang|checksum|missing builds a faulty image
# (selftest.sh).
set -euo pipefail
export LC_ALL=C

here=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
target=thumbv6m-none-eabi
qemu=${QEMU:-qemu-system-arm}
qemu_timeout=${QEMU_TIMEOUT:-120}
manifest=$here/Cargo.toml
out=$here/target

# The scenarios that must run. The host and the image share the library, so a
# scenario removed there would be missing on both sides.
required=(line line_smooth curve bar bar_horizontal stacked_bars stacked_lines
    pie donut scatter gauge_semi_zones gauge_semi_clear gauge_quarters_zones
    gauge_quarters_clear gauge_circle_zones gauge_circle_clear heatmap box_plot
    error_bars axes_grid_legend)

setup_error() {
    echo "check.sh: $*" >&2
    exit 2
}

command -v "$qemu" >/dev/null || setup_error "$qemu not found"
host=$(rustc -vV | sed -n 's/^host: //p')
[ -n "$host" ] || setup_error "cannot tell the host target"

# With --foreground below, so that Ctrl-C stops the emulator and the check.
trap 'exit 130' INT

features=image
case ${NOBACKEND_SELFTEST:-} in
'') ;;
panic | hang | checksum | missing) features+=,selftest-$NOBACKEND_SELFTEST ;;
*) setup_error "unknown NOBACKEND_SELFTEST=$NOBACKEND_SELFTEST" ;;
esac

echo "== maths backend features (cargo tree -f '{lib} {f}')"
for t in "$host" "$target"; do
    # `-e features` would leave out the features that this crate's own
    # [features] table switches on.
    tree=$(cargo tree --manifest-path "$manifest" --locked -e normal \
        --target "$t" --features "$features" --prefix none -f '{lib} {f}') ||
        setup_error "cargo tree failed for $t"
    # The whole name: another package may begin with embedded_charts.
    enabled=$(sed -n 's/^embedded_charts \([^ ]*\).*/\1/p' <<<"$tree" | tr ',' '\n' | sort -u)
    # A tree without this feature would make the search below pass for nothing.
    grep -qx line <<<"$enabled" ||
        setup_error "cargo tree does not list the features of embedded-charts"
    # Only embedded-charts' own features count: embedded-graphics depends on
    # micromath itself, which gives the charts no backend. The last four names
    # are the features of the optional backend crates.
    active=$(grep -xE 'floating-point|libm-math|fixed-point|integer-math|cordic-math|std|no_std|micromath|libm|fixed|cordic' <<<"$enabled" || true)
    if [ -n "$active" ]; then
        while read -r name; do echo "embedded-charts feature \"$name\""; done <<<"$active"
        echo "DIFF $t: a maths backend is active"
        exit 1
    fi
    echo "$t: none of floating-point, libm-math, fixed-point, integer-math, cordic-math, std, no_std"
done

mkdir -p "$out"
# Two checks at once would overwrite each other's programs and logs. The
# self-test holds the lock for all its runs of this script.
if [ -z "${NOBACKEND_LOCKED:-}" ]; then
    exec 9>"$out/check.lock"
    flock 9
fi

# Remove what an earlier build left, so that only this build's output is run.
host_bin=$out/$host/release/host
image=$out/$target/release/image
rm -f "$host_bin" "$image" "$out/host.txt" "$out/target.txt"

echo "== build (release, host and $target)"
cargo build --manifest-path "$manifest" --locked -q --release \
    --target-dir "$out" --target "$host" --bin host || setup_error "host build failed"
cargo build --manifest-path "$manifest" --locked -q --release \
    --target-dir "$out" --target "$target" --features "$features" --bin image ||
    setup_error "image build failed"
for f in "$host_bin" "$image"; do
    if [ ! -f "$f" ]; then
        echo "DIFF the build left no $f"
        exit 1
    fi
done

status=0
diff_line() {
    echo "DIFF $*"
    status=1
}

echo "== host"
"$host_bin" >"$out/host.txt" || setup_error "the host program failed"

echo "== QEMU mps2-an385 (Cortex-M3 running Cortex-M0 code)"
rc=0
timeout --foreground --kill-after=5 "$qemu_timeout" "$qemu" -machine mps2-an385 -cpu cortex-m3 \
    -nographic -semihosting-config enable=on,target=native -kernel "$image" \
    </dev/null >"$out/target.txt" || rc=$?
case $rc in
0) ;;
124 | 137) diff_line "timeout: QEMU did not end within $qemu_timeout s" ;;
*) diff_line "QEMU ended with exit status $rc" ;;
esac
while IFS= read -r line; do
    diff_line "target: panic: $line"
done < <(grep '^PANIC' "$out/target.txt" || true)

echo "== comparison"
declare -A host_line=() target_line=()
# read_runs <file> <array> <side>: the RUN lines by name.
read_runs() {
    local -n lines=$2
    local line name
    while IFS= read -r line; do
        name=${line#RUN name=}
        name=${name%% *}
        [ -z "${lines[$name]:-}" ] || diff_line "$name: twice in the $3 output"
        lines[$name]=$line
    done < <(grep '^RUN name=' "$1" || true)
}
read_runs "$out/host.txt" host_line host
read_runs "$out/target.txt" target_line target

for side in host target; do
    file=$out/$side.txt
    [ "$(sed -n 1p "$file")" = "BEGIN backend=fallback" ] ||
        diff_line "$side: no 'BEGIN backend=fallback' first line"
    runs=$(grep -c '^RUN ' "$file" || true)
    [ "$(tail -n 1 "$file")" = "END count=$runs" ] ||
        diff_line "$side: no END line for its $runs RUN lines"
done

for name in "${required[@]}"; do
    [ -n "${host_line[$name]:-}" ] || diff_line "$name: missing in the host output"
done

compared=0
while IFS= read -r name; do
    h=${host_line[$name]}
    t=${target_line[$name]:-}
    if [[ ! $h =~ ^RUN\ name=[a-z_]+\ ok=1\ sum=[0-9a-f]{8}\ lit=[1-9][0-9]*$ ]]; then
        diff_line "$name: failed or drew nothing on the host: $h"
    fi
    if [ -z "$t" ]; then
        diff_line "$name: missing in the target output"
    elif [ "$t" != "$h" ]; then
        diff_line "$name: target: ${t#RUN name=* } host: ${h#RUN name=* }"
    else
        echo "MATCH ${h#RUN }"
        compared=$((compared + 1))
    fi
done < <(sed -n 's/^RUN name=\([^ ]*\).*/\1/p' "$out/host.txt")
for name in "${!target_line[@]}"; do
    [ -n "${host_line[$name]:-}" ] || diff_line "$name: not in the host output"
done

if [ "$status" -eq 0 ]; then
    echo "== all $compared lines match"
else
    echo "== differences or failures found" >&2
fi
exit "$status"
