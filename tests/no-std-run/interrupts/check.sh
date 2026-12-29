#!/usr/bin/env bash
# Samples arrive in a SysTick interrupt while charts are drawn: two emulated
# machines against a host replay of the same sample counts.
#
#   mps2-an385  thumbv6m-none-eabi: a Cortex-M3 that runs Cortex-M0 code
#   mps2-an386  thumbv7em-none-eabihf: a Cortex-M4 with its FPU on
#
#   check.sh               all five maths backends on both machines
#   check.sh --self-test   prove that the check notices injected faults
#
# No checksum is stored: the expected lines come from the host build of the
# same commit. Exits 1 on any failure and 2 if the check cannot be set up.
#
# The functions below are called as `f || ...`, where bash ignores `set -e`: a
# command whose failure matters must be followed by its own `|| return 1`.
#
# INTERRUPTS_TIMEOUT: seconds allowed for one host or emulator run (default 60).
# A second run in the same checkout waits for the first one and says so.
# Needs qemu-system-arm, flock and the Rust targets named above.
set -euo pipefail

here=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
limit=${INTERRUPTS_TIMEOUT:-60}
target_root=$here/target
backends=(floating-point libm-math fixed-point cordic-math integer-math)
machines=(an385 an386)
declare -A triples=([an385]=thumbv6m-none-eabi [an386]=thumbv7em-none-eabihf)

# A run proves nothing with fewer frames, or if fewer than this percentage of
# them had an interrupt while they were drawn.
min_frames=50
min_percent=90

die() {
    echo "check.sh: $*" >&2
    exit 2
}

# build <backend> <copy of the binary> <target directory> [target triple]
# The old binary is removed first and the new one is copied into the directory
# of this run: a failed build leaves nothing to run.
build() {
    local backend=$1 copy=$2 dir=$target_root/$3 triple=${4:-} binary
    binary=$dir/${triple:+$triple/}release/interrupts
    if ! rm -f "$binary" "$copy" ||
        ! cargo build -q --release --locked --manifest-path "$here/Cargo.toml" \
            --target-dir "$dir" --no-default-features --features "$backend" \
            ${triple:+--target "$triple"} ||
        ! cp "$binary" "$copy"; then
        echo "FAIL build: $backend for ${triple:-the host}"
        return 1
    fi
}

# one_backend <backend> [target triple]: the library must be built with this maths
# backend only, and without the features that select another one or use the host's
# std. A dependency table for one target can add features to the image alone.
one_backend() {
    local features others
    features=$(cargo tree -q --locked --manifest-path "$here/Cargo.toml" --depth 1 \
        ${2:+--target "$2"} \
        -e normal --no-default-features --features "$1" -f '{lib} {f}' |
        sed -n 's/.*embedded_charts //p' | tr ',' '\n') || return 1
    others=$(grep -xE 'std|alloc|no_std|[a-z]+-(math|point)' <<<"$features" | grep -vx "$1" || true)
    if [ -n "$others" ] || ! grep -qx "$1" <<<"$features"; then
        echo "FAIL features: for ${2:-the host} the library is built with ${features//$'\n'/,}, not with $1 only"
        return 1
    fi
}

# run_qemu <machine> <image> <output file> <seconds>
# -icount: the emulated clock advances 16 ns per instruction. Without it the
# clock is that of the host, and a whole frame is drawn between two interrupts.
run_qemu() {
    timeout --kill-after=5 "$4" qemu-system-arm -machine "mps2-$1" -icount shift=4 \
        -nographic -semihosting-config enable=on,target=native \
        -kernel "$2" >"$3" </dev/null
}

# during <machine> <expected lines> <target output>: whether enough interrupts
# arrived while the frames were drawn.
during() {
    awk -v machine="$1" -v least="$min_frames" -v percent="$min_percent" '
    function fail(text) { print "FAIL during: " text; bad = 1 }
    function field(key,    i) {
        for (i = 2; i <= NF; i++)
            if (index($i, key "=") == 1) return substr($i, length(key) + 2)
        return ""
    }
    FNR == NR { if ($1 == "START") frames = field("frames") + 0; next }
    $1 == "FRAME" { samples = field("samples") + 0
        # All interrupts of the previous drawing must be in this count.
        if (samples < previous + drawing) fail("frame " field("n") " lost samples")
        previous = samples; next }
    $1 == "DURING" {
        if (field("n") != ++lines) fail("line " lines " is \"" $0 "\"")
        drawing = field("interrupts") + 0
        total += drawing; hit += drawing > 0
        saves += field("fpu"); saved += field("fpu") > 0
        if (lines == 1 || drawing < min) min = drawing
        if (drawing > max) max = drawing
    }
    END {
        if (frames < least) fail(frames + 0 " frames, " least " needed")
        if (lines != frames) fail(lines + 0 " DURING lines for " frames " frames")
        if (hit * 100 < frames * percent)
            fail("only " hit + 0 " of " frames " frames had an interrupt while they were drawn")
        if (machine == "an386" && saved * 100 < frames * percent)
            fail("only " saved + 0 " of " frames " frames had their FPU registers saved")
        printf "%d interrupts while drawing, %d to %d per frame, in %d of %d frames", \
            total, min, max, hit, frames
        if (machine == "an386") printf "; the FPU registers were saved in %d of them", saves
        print ""
        exit bad
    }' "$2" "$3"
}

# judge <machine> <host program> <target output> <exit status of QEMU>
# Prints FAIL lines and returns 1 on any fault.
judge() {
    local machine=$1 host=$2 image=$3 rc=$4 want=$3.expected bad=0 sums
    if [ "$rc" -eq 124 ] || [ "$rc" -eq 137 ]; then
        echo "FAIL timeout: the emulator did not finish"
        bad=1
    elif [ "$rc" -ne 0 ]; then
        echo "FAIL exit: the emulator ended with status $rc"
        bad=1
    fi
    # The message of a panic is on the next line.
    if grep -aA1 -E '^(PANIC|HARDFAULT)' "$image"; then
        echo "FAIL panic or hard fault on the target (above)"
        bad=1
    fi
    if ! timeout --kill-after=5 "$limit" "$host" "$image" >"$want"; then
        echo "FAIL host: the replay failed or timed out"
        return 1
    fi
    if ! diff -a "$want" <(grep -av '^DURING ' "$image") >"$image.diff"; then
        echo "FAIL differs: $(grep -c '^[<>]' "$image.diff") lines, the first (<: host, >: target):"
        head -n 8 "$image.diff"
        bad=1
    fi
    # Equal pictures prove little if they are empty or always the same.
    sums=$(sed -n 's/^FRAME .* sum=\([0-9a-f]*\) .*/\1/p' "$want" | sort -u | wc -l)
    if grep -q '^FRAME .* lit=0$' "$want" || [ "$sums" -lt "$min_frames" ]; then
        echo "FAIL pictures: an empty one, or only $sums different ones"
        bad=1
    fi
    during "$machine" "$want" "$image" || bad=1
    return "$bad"
}

# check_backend <backend>
check_backend() {
    local backend=$1 machine image rc status=0 host=$work/$1.host
    echo "== $backend"
    one_backend "$backend" || return 1
    for machine in "${machines[@]}"; do
        one_backend "$backend" "${triples[$machine]}" || return 1
    done
    build "$backend" "$host" "$backend" || return 1
    for machine in "${machines[@]}"; do
        image=$work/$backend.$machine
        build "$backend" "$image.bin" "$backend" "${triples[$machine]}" || {
            status=1
            continue
        }
        rc=0
        run_qemu "$machine" "$image.bin" "$image" "$limit" || rc=$?
        if judge "$machine" "$host" "$image" "$rc"; then
            echo "MATCH $backend on $machine, last: $(grep '^FRAME ' "$image" | tail -n 1)"
        else
            echo "FAILED $backend on $machine"
            status=1
        fi
    done
    return "$status"
}

# All backends at the same time; their output is printed in order.
check_all() {
    local status=0 i pids=()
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

# expect_fail <machine> <fault> <pattern of the FAIL line> <seconds>
expect_fail() {
    local machine=$1 fault=$2 image=$work/$1.$2 run=0 rc=0 out
    run_qemu "$machine" "$image.bin" "$image" "$4" || run=$?
    out=$(judge "$machine" "$work/reference" "$image" "$run") || rc=$?
    if [ "$rc" -eq 0 ]; then
        echo "SELF-TEST FAILED: $fault on $machine was not noticed"
        return 1
    fi
    if ! grep -qE "$3" <<<"$out"; then
        echo "SELF-TEST FAILED: $fault on $machine gave the wrong reason:"
        echo "$out"
        return 1
    fi
    echo "-- $fault on $machine: noticed"
    printf '   %s\n' "${out//$'\n'/$'\n'   }"
}

# self_test_machine <machine>: the images share a target directory, so build
# them in turn, then run them together.
self_test_machine() {
    local machine=$1 status=0 i m fault pattern seconds pids=()
    for i in "${faults[@]}"; do
        IFS='|' read -r m fault pattern seconds <<<"$i"
        [ "$m" = "$machine" ] || continue
        INTERRUPTS_FAULT=$fault build floating-point "$work/$machine.$fault.bin" \
            "self-test-$machine" "${triples[$machine]}" || return 1
        expect_fail "$machine" "$fault" "$pattern" "$seconds" \
            >"$work/$machine.$fault.log" 2>&1 &
        pids+=($!)
    done
    for i in "${pids[@]}"; do
        wait "$i" || status=1
    done
    return "$status"
}

self_test() {
    local status=0 i m fault pids=() faults=(
        "an385|checksum|^FAIL differs: 2 lines|$limit"
        "an385|missing|^< FRAME n=5 missing|$limit"
        "an385|idle|^FAIL during: only 0 of|$limit"
        "an385|panic|^FAIL panic|$limit"
        "an385|hardfault|^HARDFAULT|$limit"
        "an385|short|^FAIL during: 4 DURING lines|$limit"
        # A whole run takes less than a second.
        "an385|hang|^FAIL timeout|10"
        # The handler overwrites FPU registers that the drawing code uses.
        "an386|fpu|^FAIL differs|$limit"
        "an386|idle|^FAIL during: only 0 of|$limit"
    )
    build floating-point "$work/reference" self-test-an385 || return 1
    for m in "${machines[@]}"; do
        self_test_machine "$m" &
        pids+=($!)
    done
    for i in "${pids[@]}"; do
        wait "$i" || status=1
    done
    for i in "${faults[@]}"; do
        IFS='|' read -r m fault _ <<<"$i"
        cat "$work/$m.$fault.log" || status=1
    done
    return "$status"
}

for tool in cargo qemu-system-arm timeout flock; do
    command -v "$tool" >/dev/null || die "$tool not found"
done
# A fault left in the environment must not reach a normal build, and a default
# target would move the host program.
unset INTERRUPTS_FAULT CARGO_BUILD_TARGET
case "$#:${1:-}" in
0: | 1:--self-test) ;;
*) die "usage: check.sh [--self-test]" ;;
esac
mkdir -p "$target_root"
# Two checks at once would remove and rebuild each other's programs. Each of the
# time limits starts with its program, so none of them counts the waiting.
exec 9>"$target_root/check.lock"
if ! flock -n 9; then
    echo "check.sh: waiting for another check.sh in this checkout" >&2
    flock 9
fi
work=$(mktemp -d "$target_root/check.XXXXXX")
trap 'rm -rf "$work"' EXIT

status=0
case "$#:${1:-}" in
1:--self-test)
    self_test || status=1
    ;;
*)
    check_all || status=1
    ;;
esac
if [ "$status" -eq 0 ]; then echo "PASS"; else echo "FAILED" >&2; fi
exit "$status"
