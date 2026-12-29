#!/usr/bin/env bash
# Runs the scenarios of scenarios.txt on QEMU's unmodified microbit machine (a
# Cortex-M0 model with 256 KiB of flash and 16 KiB of RAM) and compares every
# line with the host program built from the same source tree with the same maths
# backend. An emulator pass is not an on-board result.
#
#   tests/no-std-run/m0-real/check.sh [backend...]
#   tests/no-std-run/m0-real/check.sh --judge <backend> <target-output> <host-output>
#
# Backends: floating-point libm-math fixed-point cordic-math integer-math; all
# five if none is named. Every backend runs, even after a failure. A second run
# with the same target directory waits for the first one.
#
# --judge builds and runs nothing: it only judges two stored outputs.
#
# Environment:
#   QEMU_SYSTEM_ARM  the QEMU to use (default: qemu-system-arm on PATH)
#   QEMU_TIMEOUT     seconds one QEMU run may take (default 120)
#   JOBS             backends at the same time (default: by cores and memory)
#   CARGO_TARGET_DIR where to build (default: target/ next to this script)
#   M0REAL_SELFTEST  for selftest.sh only: builds an image with a fault
#
# Exit status: 0 everything matches; 1 a difference, missing or empty scenario,
# failed draw, panic, stack overflow, timeout, QEMU error or failed build;
# 2 wrong usage or no usable QEMU. No expected value is stored.
set -euo pipefail
export LC_ALL=C

TARGET=thumbv6m-none-eabi
ALL_BACKENDS=(floating-point libm-math fixed-point cordic-math integer-math)

here=$(CDPATH='' cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
lib=$(dirname "$here")
list=$here/scenarios.txt
work=${CARGO_TARGET_DIR:-$here/target}
[[ $work == /* ]] || work=$PWD/$work
qemu=${QEMU_SYSTEM_ARM:-qemu-system-arm}
qemu_timeout=${QEMU_TIMEOUT:-120}
fault=${M0REAL_SELFTEST:-}
# They would change the code or the place of the programs.
unset CARGO_BUILD_TARGET CARGO_TARGET_DIR RUSTFLAGS CARGO_ENCODED_RUSTFLAGS
# QEMU aborts on a locked-up processor; leave no core file.
ulimit -c 0

die() {
    echo "check.sh: $*" >&2
    exit 2
}

known_backend() {
    [[ " ${ALL_BACKENDS[*]} " == *" $1 "* ]] || die "unknown backend '$1' (${ALL_BACKENDS[*]})"
}

# ------------------------------------------------------------------- verdict

# The names in scenarios.txt that a backend must run.
listed() { awk -v b="$1" 'NF == 1 || (NF == 2 && $2 == b) { print $1 }' "$list"; }

# The host program runs every scenario of the library. Prints its output with
# the listed ones only and their count. Fails if the output is not complete.
listed_host_lines() {
    awk -v names="$(listed "$1")" '
        BEGIN { split(names, a, "\n"); for (i in a) want["name=" a[i]] = 1 }
        /^BEGIN / { print; next }
        /^RUN / { all++; if ($2 in want) { print; n++ }; next }
        /^END / { end = $0 }
        END { print "END count=" n + 0; exit end != "END count=" all + 0 }
    ' "$2"
}

# judge <backend> <target-output> <host-output>: prints MATCH and DIFF lines.
# Returns 1 unless both outputs name the backend and the target ran exactly the
# listed scenarios, each with the host's line, a picture and no failed call.
judge() {
    local backend=$1 target=$2 host=$3 failed=0 side line file
    if ! listed_host_lines "$backend" "$host" >"$host.listed"; then
        echo "DIFF $backend: the output of the host program is not complete"
        failed=1
    fi
    for side in target host; do
        file=$target
        [ "$side" = target ] || file=$host.listed
        # compare.sh only wants both sides to name the same backend.
        if ! grep -qx "BEGIN backend=$backend" "$file"; then
            echo "DIFF $backend: $side output has no line 'BEGIN backend=$backend'"
            failed=1
        fi
        # Nor does it mind two empty pictures.
        while read -r line; do
            echo "DIFF $backend: $side drew an empty picture: $line"
            failed=1
        done < <(grep '^RUN .* lit=0$' "$file")
    done
    # The list as the third argument: a name that both sides lack is a DIFF.
    bash "$lib/compare.sh" "$target" "$host.listed" "$list" 2>&1 || failed=1
    return "$failed"
}

if [ "${1:-}" = --judge ]; then
    [ "$#" -eq 4 ] || die "usage: check.sh --judge <backend> <target-output> <host-output>"
    known_backend "$2"
    for f in "$3" "$4"; do
        [ -r "$f" ] || die "cannot read $f"
    done
    judge "$2" "$3" "$4" || exit 1
    exit 0
fi

# --------------------------------------------------------------- one backend

# Builds the image and the host program. Whatever an earlier run left is removed
# first, and our own crates are compiled again, so that nothing old is compared.
# Cargo does not get the lock (9), which a process it leaves behind would hold.
build() {
    local backend=$1
    local features=$backend${fault:+,selftest-$fault}
    local image=(--manifest-path "$here/Cargo.toml" --target-dir "$work/image/$backend"
        --release --target "$TARGET")
    local host=(--manifest-path "$lib/Cargo.toml" --target-dir "$work/host/$backend" --release)
    rm -f "$work/image/$backend/$TARGET/release/m0-real" "$work/host/$backend/release/host"
    cargo clean --quiet "${image[@]}" -p m0-real -p no-std-run -p embedded-charts 9>&- &&
        cargo clean --quiet "${host[@]}" -p no-std-run -p embedded-charts 9>&- &&
        cargo build --quiet --locked --jobs "$cargo_jobs" "${image[@]}" \
            --no-default-features --features "$features" 9>&- &&
        cargo build --quiet --locked --jobs "$cargo_jobs" "${host[@]}" --bin host \
            --no-default-features --features "$backend" 9>&-
}

# Runs the image; stdout goes to target.txt, stderr to qemu-err.txt. A locked-up
# QEMU may not exit, so the text Lockup ends the run without waiting for the
# timeout.
run_image() {
    local backend=$1 dir=$2 pid rc=0
    # The loop below may look before the background job has made them.
    : >"$dir/target.txt" 2>"$dir/qemu-err.txt"
    # No option changes the memory: 256 KiB of flash and 16 KiB of RAM.
    timeout -k 5 "$qemu_timeout" "$qemu" -machine microbit \
        -display none -monitor none -serial none \
        -semihosting-config enable=on,target=native \
        -kernel "$work/image/$backend/$TARGET/release/m0-real" \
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
        echo "DIFF $backend: Lockup: stack overflow in the scenario after the last RUN line"
    elif [ "$rc" -eq 124 ] || [ "$rc" -eq 137 ]; then
        echo "DIFF $backend: timeout: QEMU did not end within $qemu_timeout s"
    elif [ "$rc" -ne 0 ]; then
        echo "DIFF $backend: QEMU ended with exit status $rc"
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

# Builds, runs and judges one backend. Prints the report; returns 1 on any
# failure. Called in a condition, so `set -e` is off in here.
check_backend() {
    local backend=$1 dir=$2 start built ran failed=0 rc=0
    start=$(now_ms)
    if ! build "$backend" 2>&1; then
        echo "DIFF $backend: the build failed"
        return 1
    fi
    built=$(now_ms)
    run_image "$backend" "$dir" || failed=1
    ran=$(now_ms)
    "$work/host/$backend/release/host" >"$dir/host.txt" || rc=$?
    if [ "$rc" -ne 0 ]; then
        echo "DIFF $backend: the host program ended with exit status $rc"
        failed=1
    fi
    judge "$backend" "$dir/target.txt" "$dir/host.txt" || failed=1
    echo "-- $backend: QEMU run $(seconds $((ran - built))), build $(seconds $((built - start)))"
    return "$failed"
}

# Runs check_backend with its report in $dir/report.txt. Writes $dir/status
# last, so a missing status means that the job died.
job() {
    local rc=0
    check_backend "$1" "$2" >"$2/report.txt" 2>&1 || rc=1
    echo "$rc" >"$2/status"
}

# ---------------------------------------------------------------------- main

backends=("$@")
[ "$#" -ne 0 ] || backends=("${ALL_BACKENDS[@]}")
declare -A seen=()
for b in "${backends[@]}"; do
    known_backend "$b"
    [ -z "${seen[$b]:-}" ] || die "backend '$b' is named twice"
    seen[$b]=1
done
[[ $qemu_timeout =~ ^[1-9][0-9]*$ ]] || die "QEMU_TIMEOUT must be a number of seconds"
[[ ${JOBS:-1} =~ ^[1-9][0-9]*$ ]] || die "JOBS must be a positive number"
machines=$("$qemu" -machine help 2>/dev/null) || die "cannot run $qemu"
grep -q '^microbit ' <<<"$machines" || die "$qemu has no microbit machine"

mkdir -p "$work"
# Two checks at once would overwrite each other's programs and outputs.
exec 9>"$work/check.lock"
if ! flock -n 9; then
    echo "== waiting for another check in $work"
    flock 9
fi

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

echo "== $("$qemu" --version | head -n 1), microbit: Cortex-M0, 256 KiB flash, 16 KiB RAM"
echo "== ${#backends[@]} backend(s), $jobs at a time"
total_start=$(now_ms)

for b in "${backends[@]}"; do
    rm -rf "${work:?}/out/$b"
    mkdir -p "$work/out/$b"
done
for b in "${backends[@]}"; do
    while [ "$(jobs -rp | wc -l)" -ge "$jobs" ]; do
        wait -n || true
    done
    job "$b" "$work/out/$b" &
done
wait || true

failed=0
for b in "${backends[@]}"; do
    echo
    echo "== $b"
    cat "$work/out/$b/report.txt" 2>/dev/null || true
done
echo
for b in "${backends[@]}"; do
    if [ "$(cat "$work/out/$b/status" 2>/dev/null || true)" = 0 ]; then
        echo "PASS $b: $(listed "$b" | wc -l) scenarios compared"
    else
        echo "FAIL $b"
        failed=1
    fi
done
echo "== total $(seconds $(($(now_ms) - total_start)))"
echo "== emulator only: not an on-board result"
exit "$failed"
