#!/usr/bin/env bash
# Builds the an385 image for thumbv7m-none-eabi (Cortex-M3), runs it on QEMU's
# mps2-an385 and compares every line with the host program built from the same
# source tree with the same maths backend. It also fails if a scenario of
# ../scenarios.txt is missing or the host drew an empty frame.
#
#   tests/no-std-run/an385-v7m/check.sh [--compare-only] [backend...]
#
# Backends: floating-point libm-math fixed-point integer-math cordic-math; all
# five if none is named. Every backend runs, even after a failure.
# --compare-only neither builds nor runs: it compares the outputs that the last
# run left in target/<backend>/.
#
# Environment:
#   QEMU_SYSTEM_ARM  the QEMU to use. Else qemu-system-arm on PATH, else the
#                    copy that ../an385/check.sh unpacks into
#                    $CONNECTED_DEPS_DIR (or ../an385/target/deps).
#   QEMU_TIMEOUT     seconds one QEMU run may take (default 300)
#   JOBS             backends at the same time (default: by cores and memory)
#   AN385_SELFTEST   for selftest.sh only: panic, hang, checksum or missing
#                    builds an image with that fault, in target/selftest-<backend>/
#
# Cargo runs in ../an385 with an explicit target for both programs, and without
# the caller's CARGO_BUILD_TARGET, RUSTFLAGS, CARGO_ENCODED_RUSTFLAGS and CDPATH.
#
# Exit status: 0 everything matches; 1 a difference, panic, timeout, QEMU error,
# failed build or wrong image; 2 wrong usage or a missing tool.
set -euo pipefail
export LC_ALL=C
# CDPATH changes where a relative `cd` goes; the others change what is built.
unset CDPATH CARGO_BUILD_TARGET RUSTFLAGS CARGO_ENCODED_RUSTFLAGS

TARGET=thumbv7m-none-eabi
ALL_BACKENDS=(floating-point libm-math fixed-point integer-math cordic-math)

here=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
lib=$(cd "$here/.." && pwd)
image=$lib/an385
qemu_timeout=${QEMU_TIMEOUT:-300}
fault=${AN385_SELFTEST:-}

die() {
    echo "check.sh: $*" >&2
    exit 2
}

compare_only=0
if [ "${1:-}" = --compare-only ]; then
    compare_only=1
    shift
fi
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

# compare <dir>: the two outputs in <dir>. Returns 2 if one cannot be read,
# else 1 on any DIFF.
compare() {
    local rc=0 empty
    bash "$lib/compare.sh" "$1/target.txt" "$1/host.txt" "$lib/scenarios.txt" 2>&1 || rc=$?
    [ "$rc" -ne 2 ] || return 2
    # The same empty frame on both sides matches, so compare.sh accepts it.
    empty=$(sed -n 's/^RUN name=\([^ ]*\) .* lit=0$/DIFF \1: the host drew an empty frame (lit=0)/p' "$1/host.txt")
    if [ -n "$empty" ]; then
        echo "$empty"
        rc=1
    fi
    return "$rc"
}

if [ "$compare_only" -eq 1 ]; then
    failed=0
    for b in "${backends[@]}"; do
        echo "== $b"
        rc=0
        compare "$here/target/$b" || rc=$?
        [ "$rc" -ne 2 ] || die "no captured outputs for $b; run it first"
        [ "$rc" -eq 0 ] || failed=1
    done
    exit "$failed"
fi

# --- Tools -------------------------------------------------------------------

command -v readelf >/dev/null || die "readelf (binutils) is needed to check the image"

qemu_works() {
    local machines
    machines=$("$@" -machine help 2>/dev/null) && grep -q '^mps2-an385 ' <<<"$machines"
}

if [ -n "${QEMU_SYSTEM_ARM:-}" ]; then
    QEMU=("$QEMU_SYSTEM_ARM")
elif qemu_works qemu-system-arm; then
    QEMU=(qemu-system-arm)
else
    root=${CONNECTED_DEPS_DIR:-$image/target/deps}/qemu-debs/root
    libs=$root/usr/lib/$(uname -m)-linux-gnu:$root/lib/$(uname -m)-linux-gnu
    QEMU=(env "LD_LIBRARY_PATH=$libs${LD_LIBRARY_PATH:+:$LD_LIBRARY_PATH}"
        "$root/usr/bin/qemu-system-arm")
fi
qemu_works "${QEMU[@]}" ||
    die "no QEMU with mps2-an385; set QEMU_SYSTEM_ARM, or run ../an385/check.sh once to fetch one"

# rustup and rustc in $image: they must mean the toolchain that builds.
if command -v rustup >/dev/null &&
    ! (cd "$image" && rustup target list --installed) | grep -qx "$TARGET"; then
    (cd "$image" && rustup target add "$TARGET") >&2
fi
host_triple=$(cd "$image" && rustc -vV | sed -n 's/^host: //p')
[ -n "$host_triple" ] || die "rustc -vV names no host target"

# --- One backend -------------------------------------------------------------

# Builds, runs and compares one backend. Returns 1 on any failure. Called in a
# condition, so `set -e` is off in here.
check_backend() {
    local backend=$1 dir=$2 rc=0 failed=0 elf attributes
    local build=(cargo build --quiet --release --locked --jobs "$cargo_jobs"
        --target-dir "$dir" --no-default-features)
    local features=$backend${fault:+,selftest-$fault}
    local host=$dir/$host_triple/release/host
    elf=$dir/$TARGET/release/no-std-run-an385
    # A build that succeeds but puts its program elsewhere must not leave an
    # older one to be run. Cargo puts these back even without a rebuild.
    if ! rm -f "$elf" "$host"; then
        echo "DIFF $backend: cannot delete the old programs"
        return 1
    fi
    # In $image, so that the Cargo configuration and the toolchain do not depend
    # on the caller's directory.
    if ! (
        cd "$image" &&
            "${build[@]}" --manifest-path "$image/Cargo.toml" --target "$TARGET" \
                --features "$features" 2>&1 &&
            "${build[@]}" --manifest-path "$lib/Cargo.toml" --bin host \
                --target "$host_triple" --features "$backend" 2>&1
    ); then
        echo "DIFF $backend: the build failed"
        return 1
    fi
    if [ ! -f "$elf" ]; then
        echo "DIFF $backend: the build did not make the image $elf"
        failed=1
    fi
    if [ ! -f "$host" ]; then
        echo "DIFF $backend: the build did not make the host program $host"
        failed=1
    fi
    [ "$failed" -eq 0 ] || return 1

    # The point of this check: ARMv7-M code, not the ARMv6-M of ../an385.
    attributes=$(readelf -A "$elf")
    grep -E 'Tag_(CPU_name|CPU_arch|CPU_arch_profile|THUMB_ISA_use):' <<<"$attributes"
    if ! grep -qE '^ *Tag_CPU_arch: v7$' <<<"$attributes" ||
        ! grep -qE '^ *Tag_CPU_arch_profile: Microcontroller$' <<<"$attributes"; then
        echo "DIFF $backend: the image is not ARMv7-M code"
        return 1
    fi

    timeout -k 5 "$qemu_timeout" "${QEMU[@]}" -machine mps2-an385 \
        -display none -monitor none -serial none \
        -semihosting-config enable=on,target=native \
        -kernel "$elf" </dev/null >"$dir/target.txt" 2>&1 || rc=$?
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
    compare "$dir" || failed=1
    return "$failed"
}

# Writes $dir/status last, so a missing status means that the job died.
job() {
    local rc=0
    check_backend "$1" "$2" >"$2/report.txt" 2>&1 || rc=1
    echo "$rc" >"$2/status"
}

# --- All backends ------------------------------------------------------------

# Room for 1.5 GB per backend, as in ../an385/check.sh.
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

# The target directory of a backend. The faulty images have their own.
dir_of() { echo "$here/target/${fault:+selftest-}$1"; }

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
    fi
    job "$b" "$(dir_of "$b")" &
    running=$((running + 1))
done
wait

failed=0
summary=()
for b in "${backends[@]}"; do
    dir=$(dir_of "$b")
    echo
    echo "== $b"
    cat "$dir/report.txt"
    if [ "$(cat "$dir/status" 2>/dev/null)" = 0 ]; then
        summary+=("PASS $b")
    else
        summary+=("FAIL $b")
        failed=1
    fi
done
echo
printf '%s\n' "${summary[@]}"
exit "$failed"
