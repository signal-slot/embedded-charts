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
# SOAK_TIMEOUT: seconds allowed for one host or emulator run (default 90).
# Needs qemu-system-arm and the Rust target thumbv6m-none-eabi.
set -euo pipefail

here=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
limit=${SOAK_TIMEOUT:-90}
min_samples=10000
target_dir=$here/target
triple=thumbv6m-none-eabi

die() {
    echo "check.sh: $*" >&2
    exit 2
}

# field <name> <line>: the value of name=value in the line, or nothing.
field() {
    sed -n "s/.*\\b$1=\\([0-9]*\\).*/\\1/p" <<<"$2"
}

# build <backend> <extra cargo arguments...>
build() {
    local backend=$1
    shift
    cargo build -q --release --locked --manifest-path "$here/Cargo.toml" \
        --target-dir "$target_dir" --no-default-features --features "$backend" "$@"
}

# run_host <output file>: the reference lines of the last host build.
run_host() {
    timeout "$limit" "$target_dir/release/soak" >"$1"
}

# run_qemu <output file> <seconds>
run_qemu() {
    timeout --kill-after=5 "$2" qemu-system-arm -machine mps2-an385 -cpu cortex-m3 \
        -nographic -semihosting-config enable=on,target=native \
        -kernel "$target_dir/$triple/release/soak" >"$1" </dev/null
}

# compare <host output> <target output> <exit status of QEMU>
# Prints FAIL lines and returns 1 on any fault.
compare() {
    local host=$1 image=$2 rc=$3 bad=0 start end want n h t first last free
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
    if [ "$(field samples "$end")" -lt "$min_samples" ] || [ "$(field wraps "$end")" -lt 1 ]; then
        echo "FAIL host: fewer than $min_samples samples or no clock wrap"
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

check_backend() {
    local backend=$1 host=$work/$1.host image=$work/$1.target rc=0
    echo "== $backend"
    build "$backend"
    build "$backend" --target "$triple"
    run_host "$host" || {
        echo "FAIL host: the reference run failed or timed out"
        return 1
    }
    run_qemu "$image" "$limit" || rc=$?
    compare "$host" "$image" "$rc" || return 1
    head -n 1 "$host"
    tail -n 1 "$host"
    echo "MATCH $backend: every line is equal"
}

# expect_fail <fault> <pattern that the FAIL lines must match> [seconds]
expect_fail() {
    local fault=$1 pattern=$2 seconds=${3:-$limit} rc=0 out
    SOAK_FAULT=$fault build floating-point --target "$triple"
    run_qemu "$work/fault" "$seconds" || rc=$?
    if out=$(compare "$work/fault.host" "$work/fault" "$rc"); then
        echo "SELF-TEST FAILED: $fault was not noticed"
        return 1
    fi
    if ! grep -qE "$pattern" <<<"$out"; then
        echo "SELF-TEST FAILED: $fault gave the wrong reason:"
        echo "$out"
        return 1
    fi
    echo "-- $fault: noticed"
    printf '   %s\n' "${out//$'\n'/$'\n'   }"
}

self_test() {
    local status=0
    build floating-point
    run_host "$work/fault.host" || die "the reference run failed"
    expect_fail checksum '^FAIL differs: checkpoint 3 ' || status=1
    expect_fail missing '^FAIL missing: checkpoint 3 ' || status=1
    expect_fail panic '^FAIL panic' || status=1
    # The first two checkpoints take about a second, then the image hangs.
    expect_fail hang '^FAIL timeout' 15 || status=1
    expect_fail stack '^FAIL stack: grew' || status=1
    return "$status"
}

command -v qemu-system-arm >/dev/null || die "qemu-system-arm not found"
# A fault left in the environment must not reach a normal build.
unset SOAK_FAULT
mkdir -p "$target_dir"
work=$(mktemp -d "$target_dir/check.XXXXXX")
trap 'rm -rf "$work"' EXIT

status=0
case "${1:-}" in
--self-test)
    self_test || status=1
    ;;
"")
    for backend in floating-point integer-math; do
        check_backend "$backend" || status=1
    done
    ;;
*) die "usage: check.sh [--self-test]" ;;
esac
if [ "$status" -eq 0 ]; then echo "PASS"; else echo "FAILED" >&2; fi
exit "$status"
