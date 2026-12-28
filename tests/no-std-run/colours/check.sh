#!/usr/bin/env bash
# Draws every chart type, the axes, grid and legend with BinaryColor, Gray4,
# Gray8, Rgb565 and Rgb888 as thumbv6m-none-eabi code on QEMU mps2-an385 and
# compares each line with a host build of the same commit and maths backend.
# mps2-an385 is a Cortex-M3; it runs the Cortex-M0 (ARMv6-M) code of this
# image, so this is not a run on a Cortex-M0 core.
#
#   tests/no-std-run/colours/check.sh              both maths backends
#   tests/no-std-run/colours/check.sh --self-test  prove that faults are found
#
# Exits non-zero on a difference, a missing case, a case that is not 'ok' or
# draws nothing, a panic and a timeout. No expected value is stored.
#
# Needs: qemu-system-arm, timeout, the Rust target thumbv6m-none-eabi.
# QEMU_TIMEOUT sets the limit of one emulator run in seconds (default 120).
set -euo pipefail

here=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
# Run from the crate so that only its own cargo settings apply.
cd "$here"

qemu_timeout=${QEMU_TIMEOUT:-120}
target=thumbv6m-none-eabi
backends=(floating-point integer-math)
# The names the BACKEND line carries, in the same order.
backend_names=(floating-point integer)
cases=(line smooth-line curve bar pie donut scatter gauge stacked-bar
    stacked-line heatmap box-plot error-bars axes grid legend)
colours=(binary gray4 gray8 rgb565 rgb888)

# It would move the host program.
unset CARGO_BUILD_TARGET

command -v qemu-system-arm >/dev/null || {
    echo "check.sh: qemu-system-arm not found" >&2
    exit 2
}

# built PROGRAM: the build put it where this script runs it from.
built() {
    [ -f "$1" ] && return
    echo "check.sh: $1 is missing after the build;" \
        "a Cargo config (build.target, build.target-dir) may have moved it" >&2
    return 1
}

# build_host BACKEND
build_host() {
    # Else an old program runs when the new one goes elsewhere.
    rm -f "$here/target/release/host"
    cargo build -q --release --target-dir "$here/target" \
        --features "$1" --bin host || return 1
    built "$here/target/release/host"
}

# build_image BACKEND [FAULT_FEATURE]
build_image() {
    rm -f "$here/target/$target/release/image"
    cargo build -q --release --target-dir "$here/target" \
        --target "$target" --features "$1${2:+,$2}" --bin image || return 1
    built "$here/target/$target/release/image"
}

# Runs the built image; prints its output and returns QEMU's exit status
# (124: timed out).
run_image() {
    timeout -k 5 "$1" qemu-system-arm -machine mps2-an385 -cpu cortex-m3 \
        -nographic -semihosting-config enable=on,target=native \
        -kernel "$here/target/$target/release/image" </dev/null 2>&1
}

# compare BACKEND_NAME HOST_OUTPUT IMAGE_OUTPUT IMAGE_STATUS
compare() {
    local name=$1 host=$2 image=$3 status=$4 bad=0 ok=0
    local case colour key h q nh nq

    if [ "$status" -eq 124 ] || [ "$status" -eq 137 ]; then
        echo "FAIL the emulator run timed out"
        bad=1
    elif [ "$status" -ne 0 ]; then
        echo "FAIL the emulator run failed (exit $status)"
        bad=1
    fi
    if grep -q '^PANIC' <<<"$image"; then
        echo "FAIL PANIC in the image"
        bad=1
    fi

    local header="BACKEND $name std=false"
    for out in "$host" "$image"; do
        if [ "$(grep '^BACKEND ' <<<"$out" || true)" != "$header" ]; then
            echo "FAIL expected '$header'"
            bad=1
        fi
        if [ "$(grep '^END ' <<<"$out" || true)" != "END $((${#cases[@]} * ${#colours[@]}))" ]; then
            echo "FAIL no END line with $((${#cases[@]} * ${#colours[@]})) cases"
            bad=1
        fi
    done

    for colour in "${colours[@]}"; do
        for case in "${cases[@]}"; do
            key="CASE $case $colour "
            h=$(grep "^$key" <<<"$host" || true)
            q=$(grep "^$key" <<<"$image" || true)
            nh=$(grep -c "^$key" <<<"$host" || true)
            nq=$(grep -c "^$key" <<<"$image" || true)
            if [ "$nh" -ne 1 ] || [ "$nq" -ne 1 ]; then
                echo "MISSING $case $colour: $nh host and $nq image lines"
                bad=1
            elif [ "$h" != "$q" ]; then
                echo "DIFF $case $colour"
                echo "  host:  $h"
                echo "  image: $q"
                bad=1
            elif ! [[ $h =~ ^"$key"ok\ fnv=[0-9a-f]{8}\ lit=[1-9][0-9]*$ ]]; then
                echo "FAIL not ok or blank: $h"
                bad=1
            else
                echo "MATCH ${h#CASE }"
                ok=$((ok + 1))
            fi
        done
    done

    # A case the script does not list would go unchecked.
    local total
    total=$(grep -c '^CASE ' <<<"$host" || true)
    if [ "$total" -ne $((${#cases[@]} * ${#colours[@]})) ]; then
        echo "FAIL the host printed $total cases"
        bad=1
    fi

    echo "== $name: $ok of $((${#cases[@]} * ${#colours[@]})) cases match"
    return "$bad"
}

host_output() {
    build_host "$1" || return 1
    timeout -k 5 "$qemu_timeout" "$here/target/release/host"
}

check() {
    local status=0 i backend host image rc
    for i in "${!backends[@]}"; do
        backend=${backends[i]}
        echo "== $backend: host and QEMU mps2-an385 (Cortex-M3, $target code)"
        host=$(host_output "$backend")
        build_image "$backend"
        rc=0
        image=$(run_image "$qemu_timeout") || rc=$?
        compare "${backend_names[i]}" "$host" "$image" "$rc" || status=1
    done
    if [ "$status" -eq 0 ]; then
        echo "== all cases match"
    else
        echo "== the check failed" >&2
    fi
    return "$status"
}

# Each injected fault must make the comparison fail for the expected reason.
self_test() {
    local backend=floating-point status=0 host image rc report entry fault limit expected
    host=$(host_output "$backend")
    for entry in \
        "inject-change:$qemu_timeout:DIFF bar gray4" \
        "inject-missing:$qemu_timeout:MISSING bar gray4" \
        "inject-panic:$qemu_timeout:FAIL PANIC" \
        "inject-hang:10:FAIL the emulator run timed out"; do
        IFS=: read -r fault limit expected <<<"$entry"
        build_image "$backend" "$fault"
        rc=0
        image=$(run_image "$limit") || rc=$?
        if report=$(compare floating-point "$host" "$image" "$rc"); then
            echo "SELF-TEST FAILED $fault: the check passed"
            status=1
        elif ! grep -q "^$expected" <<<"$report"; then
            echo "SELF-TEST FAILED $fault: no '$expected' in the report"
            status=1
        else
            echo "SELF-TEST ok $fault: $(grep -m1 "^$expected" <<<"$report")"
        fi
    done
    return "$status"
}

mkdir -p "$here/target"
# Two checks at once would overwrite each other's programs and logs.
exec 9>"$here/target/check.lock"
flock 9

case ${1:-} in
"") check ;;
--self-test) self_test ;;
*)
    echo "usage: check.sh [--self-test]" >&2
    exit 2
    ;;
esac
