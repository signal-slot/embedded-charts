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

# build <backend> [--target <triple>]
# Removes the program that it is about to build first, so that an old one cannot
# run when the new one gets another name or place. Callers test the status:
# set -e has no effect inside a function that is called in a condition.
build() {
    local backend=$1 program=$target_dir/release/soak
    shift
    case " $* " in
    *" --target "*) program=$target_dir/$triple/release/soak ;;
    esac
    rm -f "$program" || return 1
    # It would move the host program.
    unset CARGO_BUILD_TARGET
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

check_backend() {
    local backend=$1 host=$work/$1.host image=$work/$1.target rc=0
    echo "== $backend"
    if ! build "$backend" || ! build "$backend" --target "$triple"; then
        echo "FAIL build: $backend"
        return 1
    fi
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
    SOAK_FAULT=$fault build floating-point --target "$triple" || {
        echo "SELF-TEST FAILED: the image with $fault does not build"
        return 1
    }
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
    if ! build "$backend" || ! build "$backend" --target "$triple"; then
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
    build floating-point --target "$triple" || return 1
    run_qemu "$work/clean" "$limit" || rc=$?
    sed 's/^\(CHECK n=3 .* lit=\)[0-9]*/\10/' "$work/fault.host" >"$work/empty.host"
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
    local status=0
    build floating-point || die "the reference build failed"
    run_host "$work/fault.host" || die "the reference run failed"
    expect_fail checksum '^FAIL differs: checkpoint 3 ' || status=1
    expect_fail missing '^FAIL missing: checkpoint 3 ' || status=1
    expect_fail panic '^FAIL panic' || status=1
    # The first two checkpoints take about a second, then the image hangs.
    expect_fail hang '^FAIL timeout' 15 || status=1
    expect_fail stack '^FAIL stack: grew' || status=1
    expect_empty_fail || status=1
    expect_check_fail host-build-fails floating-point '^FAIL build' || status=1
    expect_check_fail target-build-fails floating-point '^FAIL build' || status=1
    expect_check_fail host-elsewhere floating-point '^FAIL host: the reference run' || status=1
    expect_check_fail target-elsewhere floating-point '^FAIL exit' '^FAIL missing' || status=1
    expect_check_fail wrong-backend integer-math '^FAIL build' 'mismatched types' || status=1
    # A caller's CARGO_BUILD_TARGET must not move the host program.
    if (CARGO_BUILD_TARGET=$triple && export CARGO_BUILD_TARGET &&
        build floating-point && [ -x "$target_dir/release/soak" ]); then
        echo "-- CARGO_BUILD_TARGET: ignored"
    else
        echo "SELF-TEST FAILED: CARGO_BUILD_TARGET moved the host program"
        status=1
    fi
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
