#!/usr/bin/env bash
# Runs the scenarios of tests/no-std-run as thumbv6m-none-eabi code on QEMU's
# mps2-an385 (a Cortex-M3) and compares every line with the host program built
# from the same source tree with the same maths backend. It also fails if a
# scenario of ../scenarios.txt is missing or the host drew an empty frame.
#
#   tests/no-std-run/an385/check.sh [backend...]
#
# Backends: floating-point libm-math fixed-point integer-math cordic-math; all
# five if none is named. Every backend runs, even after a failure. The output of
# a backend is printed in one piece when it has finished.
#
# Environment:
#   QEMU_SYSTEM_ARM  the QEMU to use. Else qemu-system-arm on PATH, else the
#                    distribution's packages unpacked into $CONNECTED_DEPS_DIR
#                    (or target/deps), without root.
#   QEMU_TIMEOUT     seconds one QEMU run may take (default 300)
#   JOBS             backends at the same time (default: by cores and memory)
#   AN385_SELFTEST   for selftest.sh only: panic, hang, checksum or missing
#                    builds an image with that fault
#
# Cargo runs in this directory with an explicit target for both programs, and
# without the caller's CARGO_BUILD_TARGET, RUSTFLAGS, CARGO_ENCODED_RUSTFLAGS
# and CDPATH.
#
# Exit status: 0 everything matches; 1 a difference, panic, timeout, QEMU error
# or failed build; 2 wrong usage or no usable QEMU.
set -euo pipefail
export LC_ALL=C
# CDPATH changes where a relative `cd` goes; the others change what is built.
unset CDPATH CARGO_BUILD_TARGET RUSTFLAGS CARGO_ENCODED_RUSTFLAGS

TARGET=thumbv6m-none-eabi
ALL_BACKENDS=(floating-point libm-math fixed-point integer-math cordic-math)

here=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
lib=$(cd "$here/.." && pwd)
qemu_timeout=${QEMU_TIMEOUT:-300}
fault=${AN385_SELFTEST:-}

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
case $fault in
    "" | panic | hang | checksum | missing) ;;
    *) die "unknown AN385_SELFTEST '$fault'" ;;
esac

# --- QEMU --------------------------------------------------------------------

qemu_works() {
    local machines
    machines=$("$@" -machine help 2>/dev/null) && grep -q '^mps2-an385 ' <<<"$machines"
}

# Unpacks qemu-system-arm and the libraries it needs that are not installed, as
# scripts/stack_usage_charts.sh does (same directory, so one copy serves both).
unpack_qemu() {
    local dir=$1 p deb
    local pkgs=(qemu-system-arm)
    if ! command -v apt-get >/dev/null || ! command -v dpkg >/dev/null; then
        die "no qemu-system-arm with mps2-an385, and no apt-get to fetch one; set QEMU_SYSTEM_ARM"
    fi
    mkdir -p "$dir/debs" "$dir/root"
    echo "== fetching the qemu-system-arm packages into $dir" >&2
    while read -r p; do
        if [[ $p == lib* ]] &&
            ! dpkg-query -W -f='${Status}' "$p" 2>/dev/null | grep -q 'install ok installed'; then
            pkgs+=("$p")
        fi
    done < <(apt-cache depends --recurse --no-recommends --no-suggests --no-conflicts \
        --no-breaks --no-replaces --no-enhances qemu-system-arm 2>/dev/null |
        grep -v '[<:]' | sort -u)
    (cd "$dir/debs" && apt-get download "${pkgs[@]}" >&2) || die "cannot download QEMU"
    for deb in "$dir"/debs/*.deb; do
        dpkg -x "$deb" "$dir/root"
    done
}

find_qemu() {
    if [ -n "${QEMU_SYSTEM_ARM:-}" ]; then
        QEMU=("$QEMU_SYSTEM_ARM")
        qemu_works "${QEMU[@]}" || die "$QEMU_SYSTEM_ARM has no mps2-an385 machine"
        return
    fi
    QEMU=(qemu-system-arm)
    if qemu_works "${QEMU[@]}"; then
        return
    fi
    local dir=${CONNECTED_DEPS_DIR:-$here/target/deps}/qemu-debs
    local arch
    arch=$(uname -m)
    local libs=$dir/root/usr/lib/$arch-linux-gnu:$dir/root/lib/$arch-linux-gnu
    QEMU=(env "LD_LIBRARY_PATH=$libs${LD_LIBRARY_PATH:+:$LD_LIBRARY_PATH}"
        "$dir/root/usr/bin/qemu-system-arm")
    if ! qemu_works "${QEMU[@]}"; then
        unpack_qemu "$dir"
        qemu_works "${QEMU[@]}" || die "the QEMU unpacked into $dir does not run"
    fi
}

# --- One backend -------------------------------------------------------------

now_ms() { echo $(($(date +%s%N) / 1000000)); }
seconds() { printf '%d.%03d s' $(($1 / 1000)) $(($1 % 1000)); }

# Builds, runs and compares one backend. Prints the report; returns 1 on any
# failure. Called in a condition, so `set -e` is off in here.
check_backend() {
    local backend=$1 dir=$2 start built ran rc=0 failed=0 empty
    local features=$backend${fault:+,selftest-$fault}
    local build=(cargo build --quiet --release --locked --jobs "$cargo_jobs"
        --target-dir "$dir" --no-default-features)
    local image=$dir/$TARGET/release/no-std-run-an385
    local host=$dir/$host_triple/release/host
    start=$(now_ms)
    # A build that succeeds but puts its program elsewhere must not leave an
    # older one to be run. Cargo puts these back even without a rebuild.
    if ! rm -f "$image" "$host"; then
        echo "DIFF $backend: cannot delete the old programs"
        return 1
    fi
    # In $here, so that the Cargo configuration and the toolchain do not depend
    # on the caller's directory.
    if ! (
        cd "$here" &&
            "${build[@]}" --manifest-path "$here/Cargo.toml" --target "$TARGET" \
                --features "$features" 2>&1 &&
            "${build[@]}" --manifest-path "$lib/Cargo.toml" --bin host \
                --target "$host_triple" --features "$backend" 2>&1
    ); then
        echo "DIFF $backend: the build failed"
        return 1
    fi
    built=$(now_ms)
    if [ ! -f "$image" ]; then
        echo "DIFF $backend: the build did not make the image $image"
        failed=1
    fi
    if [ ! -f "$host" ]; then
        echo "DIFF $backend: the build did not make the host program $host"
        failed=1
    fi
    [ "$failed" -eq 0 ] || return 1
    timeout -k 5 "$qemu_timeout" "${QEMU[@]}" -machine mps2-an385 \
        -display none -monitor none -serial none \
        -semihosting-config enable=on,target=native \
        -kernel "$image" \
        </dev/null >"$dir/target.txt" 2>&1 || rc=$?
    ran=$(now_ms)
    if [ "$rc" -eq 124 ] || [ "$rc" -eq 137 ]; then
        echo "DIFF $backend: timeout: QEMU did not end within $qemu_timeout s"
        failed=1
    elif [ "$rc" -ne 0 ]; then
        echo "DIFF $backend: QEMU ended with exit status $rc"
        failed=1
    fi
    if [ "$failed" -ne 0 ]; then
        echo "-- last lines of the target output:"
        tail -n 5 "$dir/target.txt" | sed 's/^/   | /'
    fi
    rc=0
    "$host" >"$dir/host.txt" || rc=$?
    if [ "$rc" -ne 0 ]; then
        echo "DIFF $backend: the host program ended with exit status $rc"
        failed=1
    fi
    bash "$lib/compare.sh" "$dir/target.txt" "$dir/host.txt" "$lib/scenarios.txt" 2>&1 || failed=1
    # The same empty frame on both sides matches, so compare.sh accepts it.
    empty=$(sed -n 's/^RUN name=\([^ ]*\) .* lit=0$/DIFF \1: the host drew an empty frame (lit=0)/p' "$dir/host.txt")
    if [ -n "$empty" ]; then
        echo "$empty"
        failed=1
    fi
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

# --- All backends ------------------------------------------------------------

find_qemu
# rustup and rustc in $here too: they must mean the toolchain that builds.
if command -v rustup >/dev/null &&
    ! (cd "$here" && rustup target list --installed) | grep -qx "$TARGET"; then
    (cd "$here" && rustup target add "$TARGET") >&2
fi
host_triple=$(cd "$here" && rustc -vV | sed -n 's/^host: //p')
[ -n "$host_triple" ] || die "rustc -vV names no host target"

# One rustc took 0.35 GB when this was written; 1.5 GB per backend leaves room
# for its parallel jobs and for more scenarios.
cores=$(nproc)
jobs=${JOBS:-}
if [ -z "$jobs" ]; then
    jobs=$cores
    mem_kb=$(awk '/^MemAvailable:/ { print $2 }' /proc/meminfo 2>/dev/null || true)
    by_mem=$((${mem_kb:-0} / 1500000))
    [ "$by_mem" -ge "$jobs" ] || jobs=$by_mem
    [ "$jobs" -ge 1 ] || jobs=1
fi
[ "$jobs" -le "${#backends[@]}" ] || jobs=${#backends[@]}
cargo_jobs=$((cores / jobs))
[ "$cargo_jobs" -ge 1 ] || cargo_jobs=1

echo "== $("${QEMU[@]}" --version | head -n 1), mps2-an385: a Cortex-M3 running $TARGET code"
echo "== ${#backends[@]} backend(s), $jobs at a time"

total_start=$(now_ms)
declare -A status=()

# The target directory of a backend. The faulty images have their own.
dir_of() { echo "$here/target/${fault:+selftest-}$1"; }

# Prints the reports of the backends that finished since the last call.
print_finished() {
    local b dir
    for b in "${backends[@]}"; do
        dir=$(dir_of "$b")
        if [ -z "${status[$b]:-}" ] && [ -s "$dir/status" ]; then
            status[$b]=$(cat "$dir/status")
            echo
            echo "== $b"
            cat "$dir/report.txt"
        fi
    done
}

for b in "${backends[@]}"; do
    dir=$(dir_of "$b")
    mkdir -p "$dir"
    rm -f "$dir/status" "$dir/report.txt" "$dir/target.txt" "$dir/host.txt"
done
running=0
for b in "${backends[@]}"; do
    if [ "$running" -ge "$jobs" ]; then
        wait -n || true
        running=$((running - 1))
        print_finished
    fi
    job "$b" "$(dir_of "$b")" &
    running=$((running + 1))
done
while [ "$running" -gt 0 ]; do
    wait -n || true
    running=$((running - 1))
    print_finished
done

echo
failed=0
for b in "${backends[@]}"; do
    case ${status[$b]:-died} in
        0) echo "PASS $b" ;;
        died)
            echo "FAIL $b: the job died without a result"
            failed=1
            ;;
        *)
            echo "FAIL $b"
            failed=1
            ;;
    esac
done
echo "== total $(seconds $(($(now_ms) - total_start)))"
exit "$failed"
