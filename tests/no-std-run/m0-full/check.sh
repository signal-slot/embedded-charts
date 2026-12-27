#!/usr/bin/env bash
# Runs all scenarios of tests/no-std-run on QEMU's microbit machine (Cortex-M0
# instruction set, not microbit memory: flash and RAM are enlarged) and compares
# every line with the host program built from the same source tree with the same
# maths backend. An emulator pass is not an on-board result.
#
#   tests/no-std-run/m0-full/check.sh [backend...]
#
# Backends: floating-point libm-math fixed-point cordic-math integer-math; all
# five if none is named. Every backend runs, even after a failure. A second
# run with the same target directory waits for the first one.
#
# Environment:
#   QEMU_SYSTEM_ARM  the QEMU to use (default: qemu-system-arm on PATH)
#   QEMU_TIMEOUT     seconds one QEMU run may take (default 120)
#   JOBS             backends at the same time (default: by cores and memory)
#   CARGO_TARGET_DIR where to build (default: target/ next to this script)
#   M0FULL_SELFTEST  for selftest.sh only: builds an image with a fault
#
# Exit status: 0 everything matches; 1 a difference, missing line, panic,
# lockup, timeout, QEMU error or failed build; 2 wrong usage or no usable QEMU.
# No expected value is stored.
set -euo pipefail
export LC_ALL=C

TARGET=thumbv6m-none-eabi
ALL_BACKENDS=(floating-point libm-math fixed-point cordic-math integer-math)

here=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
lib=$(cd "$here/.." && pwd)
work=${CARGO_TARGET_DIR:-$here/target}
[[ $work == /* ]] || work=$PWD/$work
qemu=${QEMU_SYSTEM_ARM:-qemu-system-arm}
qemu_timeout=${QEMU_TIMEOUT:-120}
fault=${M0FULL_SELFTEST:-}
# QEMU aborts on a locked-up processor; leave no core file.
ulimit -c 0

die() {
    echo "check.sh: $*" >&2
    exit 2
}

backends=("$@")
[ "$#" -ne 0 ] || backends=("${ALL_BACKENDS[@]}")
declare -A seen=()
for b in "${backends[@]}"; do
    [[ " ${ALL_BACKENDS[*]} " == *" $b "* ]] || die "unknown backend '$b' (${ALL_BACKENDS[*]})"
    [ -z "${seen[$b]:-}" ] || die "backend '$b' is named twice"
    seen[$b]=1
done
[[ $qemu_timeout =~ ^[1-9][0-9]*$ ]] || die "QEMU_TIMEOUT must be a number of seconds"
[[ ${JOBS:-1} =~ ^[1-9][0-9]*$ ]] || die "JOBS must be a positive number"
machines=$("$qemu" -machine help 2>/dev/null) || die "cannot run $qemu"
grep -q '^microbit ' <<<"$machines" || die "$qemu has no microbit machine"

# Directory of one backend; the faulty images have their own.
dir_of() { echo "$work/${fault:+selftest-}$1"; }

# Builds the image and the host program. Whatever an earlier run left is removed
# first, and our own crates are compiled again, so that nothing old is compared.
build() {
    local backend=$1 dir=$2
    local features=$backend${fault:+,selftest-$fault}
    local image=(--manifest-path "$here/Cargo.toml" --target-dir "$dir/image-tree"
        --release --target "$TARGET")
    local host=(--manifest-path "$lib/Cargo.toml" --target-dir "$dir/host-tree" --release)
    rm -f "$dir/image-tree/$TARGET/release/m0-full" "$dir/host-tree/release/host"
    cargo clean --quiet "${image[@]}" -p m0-full -p no-std-run -p embedded-charts &&
        cargo clean --quiet "${host[@]}" -p no-std-run -p embedded-charts &&
        cargo build --quiet --locked --jobs "$cargo_jobs" "${image[@]}" \
            --no-default-features --features "$features" &&
        cargo build --quiet --locked --jobs "$cargo_jobs" "${host[@]}" --bin host \
            --no-default-features --features "$backend"
}

# Runs the image; stdout goes to target.txt, stderr to qemu-err.txt. A locked-up
# QEMU may not exit, so the text Lockup ends the run without waiting for the
# timeout.
run_image() {
    local dir=$1 pid rc=0
    timeout -k 5 "$qemu_timeout" "$qemu" -machine microbit \
        -global nrf51-soc.sram-size=262144 -global nrf51-soc.flash-size=4194304 \
        -display none -monitor none -serial none \
        -semihosting-config enable=on,target=native \
        -kernel "$dir/image-tree/$TARGET/release/m0-full" \
        </dev/null >"$dir/target.txt" 2>"$dir/qemu-err.txt" &
    pid=$!
    while kill -0 "$pid" 2>/dev/null; do
        if grep -q Lockup "$dir/qemu-err.txt" "$dir/target.txt"; then
            # timeout passes TERM on and sends KILL 5 s later.
            kill "$pid" 2>/dev/null || true
            break
        fi
        sleep 0.2
    done
    wait "$pid" || rc=$?
    if grep -q Lockup "$dir/qemu-err.txt" "$dir/target.txt"; then
        echo "DIFF $2: Lockup: the processor locked up (stack overflow?)"
    elif [ "$rc" -eq 124 ] || [ "$rc" -eq 137 ]; then
        echo "DIFF $2: timeout: QEMU did not end within $qemu_timeout s"
    elif [ "$rc" -ne 0 ]; then
        echo "DIFF $2: QEMU ended with exit status $rc"
    else
        return 0
    fi
    echo "-- last lines of the target output and of QEMU's messages:"
    tail -n 5 "$dir/target.txt" | sed 's/^/   | /'
    head -n 5 "$dir/qemu-err.txt" | sed 's/^/   | /'
    return 1
}

now_ms() { echo $(($(date +%s%N) / 1000000)); }
seconds() { printf '%d.%03d s' $(($1 / 1000)) $(($1 % 1000)); }

# Builds, runs and compares one backend. Prints the report; returns 1 on any
# failure. Called in a condition, so `set -e` is off in here.
check_backend() {
    local backend=$1 dir=$2 start built ran failed=0 rc=0 f count
    start=$(now_ms)
    if ! build "$backend" "$dir" 2>&1; then
        echo "DIFF $backend: the build failed"
        return 1
    fi
    built=$(now_ms)
    run_image "$dir" "$backend" || failed=1
    ran=$(now_ms)
    "$dir/host-tree/release/host" >"$dir/host.txt" || rc=$?
    if [ "$rc" -ne 0 ]; then
        echo "DIFF $backend: the host program ended with exit status $rc"
        failed=1
    fi
    # compare.sh only requires both sides to name the same backend.
    for f in target host; do
        if ! grep -qx "BEGIN backend=$backend" "$dir/$f.txt"; then
            echo "DIFF $backend: $f output has no line 'BEGIN backend=$backend'"
            failed=1
        fi
    done
    bash "$lib/compare.sh" "$dir/target.txt" "$dir/host.txt" 2>&1 || failed=1
    count=$(grep -c '^RUN ' "$dir/host.txt")
    if [ "$count" -eq 0 ]; then
        echo "DIFF $backend: the host ran no scenario"
        failed=1
    fi
    echo "-- $backend: $count scenarios in the host output, QEMU run $(seconds $((ran - built))), build $(seconds $((built - start)))"
    return "$failed"
}

# Runs check_backend with its report in $dir/report.txt. Writes $dir/status
# last, so a missing status means that the job died.
job() {
    local rc=0
    check_backend "$1" "$2" >"$2/report.txt" 2>&1 || rc=1
    echo "$rc" >"$2/status"
}

# At most one backend per core and per 1.5 GB of available memory.
cores=$(nproc)
jobs=${JOBS:-}
if [ -z "$jobs" ]; then
    jobs=$cores
    by_mem=$(awk '/^MemAvailable:/ { print int($2 / 1500000) }' /proc/meminfo 2>/dev/null || true)
    [ -z "$by_mem" ] || [ "$by_mem" -ge "$jobs" ] || jobs=$by_mem
    [ "$jobs" -ge 1 ] || jobs=1
fi
[ "$jobs" -le "${#backends[@]}" ] || jobs=${#backends[@]}
cargo_jobs=$((cores / jobs))
[ "$cargo_jobs" -ge 1 ] || cargo_jobs=1

echo "== $("$qemu" --version | head -n 1), microbit: Cortex-M0 instruction set, not microbit memory"
echo "== ${#backends[@]} backend(s), $jobs at a time"
total_start=$(now_ms)

mkdir -p "$work"
# Two checks at once would overwrite each other's programs and logs. The
# self-test holds the lock for all its runs of this script.
if [ -z "${M0FULL_LOCKED:-}" ]; then
    exec 9>"$work/m0-full.lock"
    flock 9
fi

for b in "${backends[@]}"; do
    dir=$(dir_of "$b")
    mkdir -p "$dir"
    rm -f "$dir/status" "$dir/report.txt" "$dir/target.txt" "$dir/host.txt" "$dir/qemu-err.txt"
done
for b in "${backends[@]}"; do
    while [ "$(jobs -rp | wc -l)" -ge "$jobs" ]; do
        wait -n || true
    done
    job "$b" "$(dir_of "$b")" &
done
wait || true

failed=0
for b in "${backends[@]}"; do
    dir=$(dir_of "$b")
    echo
    echo "== $b"
    cat "$dir/report.txt" 2>/dev/null || true
done
echo
for b in "${backends[@]}"; do
    dir=$(dir_of "$b")
    if [ "$(cat "$dir/status" 2>/dev/null || true)" = 0 ]; then
        echo "PASS $b: $(grep -c '^RUN ' "$dir/host.txt") scenarios compared"
    else
        echo "FAIL $b"
        failed=1
    fi
done
echo "== total $(seconds $(($(now_ms) - total_start)))"
echo "== emulator only: not an on-board result"
exit "$failed"
