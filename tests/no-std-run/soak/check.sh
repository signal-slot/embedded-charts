#!/usr/bin/env bash
# Long streaming and animation run: the host against an emulated Cortex-M3
# that runs Cortex-M0 code (thumbv6m-none-eabi on QEMU mps2-an385).
#
#   check.sh               both maths backends
#   check.sh --self-test   prove that the check notices injected faults
#
# Every line but the STACK lines must be equal on both sides. Nothing is
# stored: the expected lines come from the host build of the same commit. The
# stack is checked on the target only. Exits non-zero on any failure.
#
# The functions below are called as `f || ...`, where bash ignores `set -e`: a
# command whose failure matters must be followed by its own `|| return 1`.
#
# SOAK_TIMEOUT: seconds allowed for one host or emulator run (default 90).
# Needs qemu-system-arm and the Rust target thumbv6m-none-eabi.
set -euo pipefail

here=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
limit=${SOAK_TIMEOUT:-90}
min_samples=10000
target_root=$here/target
triple=thumbv6m-none-eabi

die() {
    echo "check.sh: $*" >&2
    exit 2
}

# field <name> <line>: the value of name=value in the line, or nothing.
field() {
    sed -n "s/.*\\b$1=\\([0-9]*\\).*/\\1/p" <<<"$2"
}

# build <backend> <copy of the binary> [target triple]
# Each backend has a target directory of its own, so that the backends can be
# built at the same time. The old binary is removed first and the new one is
# copied into the directory of this run: a failed build leaves nothing to run.
build() {
    local backend=$1 copy=$2 triple=${3:-} dir=$target_root/$1 binary
    binary=$dir/${triple:+$triple/}release/soak
    # It would move the host program.
    unset CARGO_BUILD_TARGET
    if ! rm -f "$binary" "$copy" ||
        ! cargo build -q --release --locked --manifest-path "$here/Cargo.toml" \
            --target-dir "$dir" --no-default-features --features "$backend" \
            ${triple:+--target "$triple"} ||
        ! cp "$binary" "$copy"; then
        echo "FAIL build: $backend for ${triple:-the host}"
        return 1
    fi
}

# run_host <program> <output file>: the reference lines.
run_host() {
    timeout "$limit" "$1" >"$2"
}

# run_qemu <image> <output file> <seconds>
run_qemu() {
    timeout --kill-after=5 "$3" qemu-system-arm -machine mps2-an385 -cpu cortex-m3 \
        -nographic -semihosting-config enable=on,target=native \
        -kernel "$1" >"$2" </dev/null
}

# compare <host output> <target output> <exit status of QEMU>
# Prints FAIL lines and returns 1 on any fault.
compare() {
    local host=$1 image=$2 rc=$3 bad=0 start end want samples wraps n h t first last free
    if [ "$rc" -eq 124 ] || [ "$rc" -eq 137 ]; then
        echo "FAIL timeout: the emulator did not finish"
        bad=1
    elif [ "$rc" -ne 0 ]; then
        echo "FAIL exit: the emulator ended with status $rc"
        bad=1
    fi
    if grep -E '^(PANIC|HARDFAULT|FAULT)' "$image"; then
        echo "FAIL panic or model fault on the target (above)"
        bad=1
    fi
    if grep -E '^FAULT' "$host"; then
        echo "FAIL model fault on the host (above)"
        bad=1
    fi

    start=$(grep '^SOAK ' "$host" || true)
    end=$(grep '^END ' "$host" || true)
    want=$(field checkpoints "$start")
    if [ -z "$want" ] || [ "$want" -lt 2 ] || [ -z "$end" ]; then
        echo "FAIL host: no complete reference"
        return 1
    fi
    samples=$(field samples "$end")
    wraps=$(field wraps "$end")
    # A missing figure counts as 0: `[ "" -lt 1 ]` is an error, not a failure.
    if [ "${samples:-0}" -lt "$min_samples" ] || [ "${wraps:-0}" -lt 1 ]; then
        echo "FAIL host: fewer than $min_samples samples or no clock wrap"
        bad=1
    fi

    if grep -E '^CHECK .* lit=0( |$)' "$host"; then
        echo "FAIL empty: the host drew nothing at the checkpoints above"
        bad=1
    fi

    # Every checkpoint by its number; name the first that differs or is missing.
    for ((n = 1; n <= want; n++)); do
        h=$(grep "^CHECK n=$n " "$host" || true)
        t=$(grep "^CHECK n=$n " "$image" || true)
        if [ -z "$h" ] || [ -z "$t" ]; then
            echo "FAIL missing: checkpoint $n (host: ${h:-none})"
            bad=1
            break
        elif [ "$h" != "$t" ]; then
            echo "FAIL differs: checkpoint $n is the first difference"
            echo "  host:   $h"
            echo "  target: $t"
            bad=1
            break
        fi
    done
    # The rest: first and last line, order, repeated or unknown lines.
    if [ "$bad" -eq 0 ] && ! diff "$host" <(grep -v '^STACK ' "$image"); then
        echo "FAIL differs: lines above (<: host, >: target)"
        bad=1
    fi

    free=$(field free "$(grep '^STACK free=' "$image" || true)")
    first=$(field used "$(grep '^STACK n=1 ' "$image" || true)")
    last=$(field used "$(grep "^STACK n=$want " "$image" || true)")
    echo "stack: free ${free:-?} bytes, used ${first:-?} at checkpoint 1, ${last:-?} at checkpoint $want"
    if [ -z "$free" ] || [ -z "$first" ] || [ -z "$last" ]; then
        echo "FAIL stack: no figure for the first or the last checkpoint"
        bad=1
    elif [ "$last" -gt "$first" ]; then
        echo "FAIL stack: grew by $((last - first)) bytes"
        bad=1
    elif [ "$first" -eq 0 ] || [ "$last" -ge "$free" ]; then
        echo "FAIL stack: the figure is not a measurement (nothing or everything used)"
        bad=1
    fi
    return "$bad"
}

# check_backend <backend>
check_backend() {
    local backend=$1 host=$work/$1.host image=$work/$1.target rc=0
    echo "== $backend"
    build "$backend" "$host.bin" || return 1
    build "$backend" "$image.bin" "$triple" || return 1
    run_host "$host.bin" "$host" || {
        echo "FAIL host: the reference run failed or timed out"
        return 1
    }
    run_qemu "$image.bin" "$image" "$limit" || rc=$?
    compare "$host" "$image" "$rc" || return 1
    head -n 1 "$host"
    tail -n 1 "$host"
    echo "MATCH $backend: every line is equal"
}

# noticed <fault> <pattern that the FAIL lines must match> <exit status> <output>
noticed() {
    if [ "$3" -eq 0 ]; then
        echo "SELF-TEST FAILED: $1 was not noticed"
        return 1
    fi
    if ! grep -qE "$2" <<<"$4"; then
        echo "SELF-TEST FAILED: $1 gave the wrong reason:"
        echo "$4"
        return 1
    fi
    echo "-- $1: noticed"
    printf '   %s\n' "${4//$'\n'/$'\n'   }"
}

# expect_fail <fault> <pattern> <seconds>: run the image with that fault.
expect_fail() {
    local fault=$1 image=$work/$1.target run=0 rc=0 out
    run_qemu "$image.bin" "$image" "$3" || run=$?
    out=$(compare "$work/reference.host" "$image" "$run") || rc=$?
    noticed "$fault" "$2" "$rc" "$out"
}

# faulty_cargo <fault> <cargo arguments...>: cargo, with a fault in the build.
faulty_cargo() {
    local fault=$1 side=host
    shift
    case " $* " in
    *" --target "*) side=target ;;
    esac
    case $fault in
    "$side-build-fails") return 101 ;;
    # It succeeds, but the program is not where the script looks for it.
    "$side-elsewhere") return 0 ;;
    # The library's floating-point backend wins over the one that was asked for.
    wrong-backend) command cargo "$@" --features embedded-charts/no_std ;;
    *) command cargo "$@" ;;
    esac
}

# expect_check_fail <fault> <backend> <pattern>...: with good old programs in
# place, check_backend must fail with that fault and print every pattern.
expect_check_fail() {
    local fault=$1 backend=$2 pattern out
    shift 2
    if ! build "$backend" "$work/old.host.bin" ||
        ! build "$backend" "$work/old.target.bin" "$triple"; then
        echo "SELF-TEST FAILED: no old programs for $fault"
        return 1
    fi
    if out=$(
        cargo() { faulty_cargo "$fault" "$@"; }
        check_backend "$backend" 2>&1
    ); then
        echo "SELF-TEST FAILED: $fault was not noticed"
        return 1
    fi
    for pattern; do
        if ! grep -qE "$pattern" <<<"$out"; then
            echo "SELF-TEST FAILED: $fault gave the wrong reason:"
            echo "$out"
            return 1
        fi
    done
    echo "-- $fault: noticed"
    grep -E "^FAIL|^error" <<<"$out" | sed 's/^/   /'
}

# The same empty frame on both sides must not pass.
expect_empty_fail() {
    local rc=0 out
    build floating-point "$work/clean.bin" "$triple" || return 1
    run_qemu "$work/clean.bin" "$work/clean" "$limit" || rc=$?
    sed 's/^\(CHECK n=3 .* lit=\)[0-9]*/\10/' "$work/reference.host" >"$work/empty.host"
    sed 's/^\(CHECK n=3 .* lit=\)[0-9]*/\10/' "$work/clean" >"$work/empty"
    if out=$(compare "$work/empty.host" "$work/empty" "$rc"); then
        echo "SELF-TEST FAILED: an empty frame was not noticed"
        return 1
    fi
    if ! grep -q '^FAIL empty' <<<"$out"; then
        echo "SELF-TEST FAILED: an empty frame gave the wrong reason:"
        echo "$out"
        return 1
    fi
    echo "-- empty frame: noticed"
    printf '   %s\n' "${out//$'\n'/$'\n'   }"
}

self_test() {
    local status=0 fault pattern seconds rc out i pids=() faults=(
        "checksum|^FAIL differs: checkpoint 3 |$limit"
        "missing|^FAIL missing: checkpoint 3 |$limit"
        "panic|^FAIL panic|$limit"
        # The first two checkpoints take about a second, then the image hangs.
        "hang|^FAIL timeout|15"
        "stack|^FAIL stack: grew|$limit"
    )
    build floating-point "$work/reference.bin" || return 1
    run_host "$work/reference.bin" "$work/reference.host" || {
        echo "FAIL host: the reference run failed or timed out"
        return 1
    }
    # The images share a target directory: build in turn, then run together.
    for i in "${faults[@]}"; do
        fault=${i%%|*}
        SOAK_FAULT=$fault build floating-point "$work/$fault.target.bin" "$triple" || return 1
    done
    for i in "${!faults[@]}"; do
        IFS='|' read -r fault pattern seconds <<<"${faults[i]}"
        expect_fail "$fault" "$pattern" "$seconds" >"$work/$fault.log" 2>&1 &
        pids+=($!)
    done
    for i in "${!faults[@]}"; do
        wait "${pids[i]}" || status=1
        cat "$work/${faults[i]%%|*}.log"
    done
    # Here the target directory holds a working host program and an image from
    # the builds above. A build that fails must not fall back on them.
    for fault in build-host build-target; do
        rc=0
        out=$(SOAK_FAULT=$fault check_backend floating-point 2>/dev/null) || rc=$?
        pattern='^FAIL build: floating-point for the host'
        [ "$fault" = build-host ] || pattern="^FAIL build: floating-point for $triple"
        noticed "$fault" "$pattern" "$rc" "$out" || status=1
    done
    expect_empty_fail || status=1
    expect_check_fail host-build-fails floating-point '^FAIL build' || status=1
    expect_check_fail target-build-fails floating-point '^FAIL build' || status=1
    expect_check_fail host-elsewhere floating-point \
        '^FAIL build: floating-point for the host' || status=1
    expect_check_fail target-elsewhere floating-point \
        "^FAIL build: floating-point for $triple" || status=1
    expect_check_fail wrong-backend integer-math '^FAIL build' 'mismatched types' || status=1
    # A caller's CARGO_BUILD_TARGET must not move the host program.
    if (CARGO_BUILD_TARGET=$triple && export CARGO_BUILD_TARGET &&
        build floating-point "$work/moved.bin" && [ -x "$work/moved.bin" ]); then
        echo "-- CARGO_BUILD_TARGET: ignored"
    else
        echo "SELF-TEST FAILED: CARGO_BUILD_TARGET moved the host program"
        status=1
    fi
    return "$status"
}

# Both backends at the same time; their output is printed in order.
check_all() {
    local status=0 i backends=(floating-point integer-math) pids=()
    for i in "${backends[@]}"; do
        check_backend "$i" >"$work/$i.log" 2>&1 &
        pids+=($!)
    done
    for i in "${!backends[@]}"; do
        wait "${pids[i]}" || status=1
        cat "$work/${backends[i]}.log"
    done
    return "$status"
}

command -v qemu-system-arm >/dev/null || die "qemu-system-arm not found"
# A fault left in the environment must not reach a normal build.
unset SOAK_FAULT
mkdir -p "$target_root"
work=$(mktemp -d "$target_root/check.XXXXXX")
trap 'rm -rf "$work"' EXIT

status=0
case "${1:-}" in
--self-test)
    self_test || status=1
    ;;
"")
    check_all || status=1
    ;;
*) die "usage: check.sh [--self-test]" ;;
esac
if [ "$status" -eq 0 ]; then echo "PASS"; else echo "FAILED" >&2; fi
exit "$status"
