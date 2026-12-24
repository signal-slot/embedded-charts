#!/usr/bin/env bash
# Runs the scenarios of tests/no-std-run on an ESP32 emulated by Espressif's
# QEMU and compares every line with the host program built from the same source
# tree with the same maths backend.
#
#   tests/no-std-run/esp32/check.sh [backend...]
#
# Backends: floating-point libm-math fixed-point integer-math cordic-math; all
# five if none is named. Every backend runs, even after a failure. The output of
# a backend is printed in one piece when it has finished.
#
# Needs the esp Rust toolchain with xtensa-esp32-elf-gcc on PATH
# (. ~/export-esp.sh), espflash and Espressif's qemu-system-xtensa; see
# README.md.
#
# Environment:
#   QEMU_XTENSA     the QEMU to use. Else
#                   $CONNECTED_DEPS_DIR/qemu-esp/x/qemu/bin/qemu-system-xtensa,
#                   else qemu-system-xtensa on PATH
#   QEMU_TIMEOUT    seconds one QEMU run may take (default 120)
#   JOBS            backends at the same time (default: by cores and memory)
#   ESP32_SELFTEST  for selftest.sh only: panic, hang, checksum, missing, empty
#                   or build builds an image with that fault
#
# Cargo runs without the caller's CARGO_BUILD_TARGET, RUSTFLAGS,
# CARGO_ENCODED_RUSTFLAGS and CDPATH, and the image is built without
# RUSTUP_TOOLCHAIN, so that rust-toolchain.toml selects the esp toolchain.
#
# Exit status: 0 everything matches; 1 a difference, empty frame, panic,
# timeout, QEMU error or failed build; 2 wrong usage or a missing tool (nothing
# was checked).
set -euo pipefail
export LC_ALL=C
# CDPATH changes where a relative `cd` goes; the others change what is built.
unset CDPATH CARGO_BUILD_TARGET RUSTFLAGS CARGO_ENCODED_RUSTFLAGS

TARGET=xtensa-esp32-none-elf
ALL_BACKENDS=(floating-point libm-math fixed-point integer-math cordic-math)

here=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
lib=$(cd "$here/.." && pwd)
qemu_timeout=${QEMU_TIMEOUT:-120}
fault=${ESP32_SELFTEST:-}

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
    "" | panic | hang | checksum | missing | empty | build) ;;
    *) die "unknown ESP32_SELFTEST '$fault'" ;;
esac

# --- Tools -------------------------------------------------------------------

find_tools() {
    command -v cargo >/dev/null || die "cargo is missing"
    command -v rustup >/dev/null || die "rustup is missing; the esp toolchain is a rustup toolchain"
    rustup run esp rustc -V >/dev/null 2>&1 ||
        die "the esp Rust toolchain is missing; install it with 'espup install' (README.md)"
    command -v xtensa-esp32-elf-gcc >/dev/null ||
        die "xtensa-esp32-elf-gcc is not on PATH; run '. ~/export-esp.sh' (README.md)"
    command -v espflash >/dev/null || die "espflash is missing (README.md)"

    local deps=${CONNECTED_DEPS_DIR:-}
    if [ -n "${QEMU_XTENSA:-}" ]; then
        qemu=$QEMU_XTENSA
    elif [ -n "$deps" ] && [ -e "$deps/qemu-esp/x/qemu/bin/qemu-system-xtensa" ]; then
        qemu=$deps/qemu-esp/x/qemu/bin/qemu-system-xtensa
    else
        qemu=$(command -v qemu-system-xtensa) ||
            die "Espressif's qemu-system-xtensa is missing; set QEMU_XTENSA (README.md)"
    fi
    # Upstream QEMU has no esp32 machine.
    local machines
    if ! machines=$("$qemu" -machine help 2>/dev/null) || ! grep -q '^esp32 ' <<<"$machines"; then
        die "$qemu does not run or has no esp32 machine; set QEMU_XTENSA to Espressif's QEMU"
    fi
}

# --- One backend -------------------------------------------------------------

now_ms() { echo $(($(date +%s%N) / 1000000)); }
seconds() { printf '%d.%03d s' $(($1 / 1000)) $(($1 % 1000)); }

# The 124 bytes of eFuses: all zero except the chip revision, v3.0.
make_efuse() {
    head -c 124 /dev/zero >"$1" &&
        printf '\x80' | dd of="$1" bs=1 seek=13 conv=notrunc status=none &&
        printf '\x10' | dd of="$1" bs=1 seek=22 conv=notrunc status=none
}

# Runs the flash image until it has printed its END line or a panic, or the time
# is up; the image itself never ends. Prints a DIFF line and returns 1 if it got
# neither.
run_qemu() {
    local backend=$1 dir=$2 pid rc=0
    # -serial file: (with stdio and no terminal QEMU printed nothing).
    timeout -k 5 "$qemu_timeout" "$qemu" -display none -monitor none \
        -serial "file:$dir/target.txt" -machine esp32 \
        -drive "file=$dir/flash.bin,if=mtd,format=raw" \
        -drive "file=$dir/efuse.bin,if=none,format=raw,id=efuse" \
        -global driver=nvram.esp32.efuse,property=drive,value=efuse \
        </dev/null >"$dir/qemu.txt" 2>&1 &
    pid=$!
    while kill -0 "$pid" 2>/dev/null; do
        if grep -qsE $'^END count=[0-9]+\r?$|PANIC' "$dir/target.txt"; then
            # Time for the rest of a panic message.
            sleep 1
            kill "$pid" 2>/dev/null || true
            break
        fi
        sleep 0.2
    done
    wait "$pid" || rc=$?
    if grep -qs PANIC "$dir/target.txt"; then
        echo "DIFF $backend: the image panicked"
    elif grep -qsE $'^END count=[0-9]+\r?$' "$dir/target.txt"; then
        return 0
    elif [ "$rc" -eq 124 ] || [ "$rc" -eq 137 ]; then
        echo "DIFF $backend: timeout: no END line within $qemu_timeout s"
    else
        echo "DIFF $backend: QEMU ended with exit status $rc before the END line"
        tail -n 5 "$dir/qemu.txt" | sed 's/^/   | /'
    fi
    echo "-- last lines of the target output:"
    tail -n 5 "$dir/target.txt" 2>/dev/null | sed 's/^/   | /'
    return 1
}

# Builds, runs and compares one backend. Prints the report; returns 1 on any
# failure. It is called in a condition, so `set -e` is off in here: every command
# that can fail is checked.
check_backend() {
    local backend=$1 dir=$2 start built ran rc=0 failed=0 side
    local features=$backend${fault:+,selftest-$fault}
    local build=(cargo build --quiet --release --locked --jobs "$cargo_jobs"
        --target-dir "$dir" --no-default-features)
    local elf=$dir/$TARGET/release/no-std-run-esp32
    local host=$dir/$host_triple/release/host
    start=$(now_ms)
    # Nothing of an earlier run may be used.
    if ! rm -f "$elf" "$host" "$dir/flash.bin" "$dir/efuse.bin" \
        "$dir/target.txt" "$dir/host.txt" "$dir/qemu.txt"; then
        echo "DIFF $backend: cannot delete the old build products and logs"
        return 1
    fi
    # Each in its own directory: that selects the toolchain and the Cargo
    # configuration.
    if ! (cd "$here" && env -u RUSTUP_TOOLCHAIN "${build[@]}" --features "$features" 2>&1); then
        echo "DIFF $backend: the build failed (image)"
        return 1
    fi
    if ! (cd "$lib" && "${build[@]}" --bin host --target "$host_triple" \
        --features "$backend" 2>&1); then
        echo "DIFF $backend: the build failed (host program)"
        return 1
    fi
    if [ ! -f "$elf" ]; then
        echo "DIFF $backend: the build did not make the ELF $elf"
        return 1
    fi
    if [ ! -f "$host" ]; then
        echo "DIFF $backend: the build did not make the host program $host"
        return 1
    fi
    if ! ESPFLASH_SKIP_UPDATE_CHECK=true espflash save-image --chip esp32 \
        --flash-size 4mb --merge "$elf" "$dir/flash.bin" >"$dir/espflash.txt" 2>&1; then
        echo "DIFF $backend: espflash failed"
        sed 's/^/   | /' "$dir/espflash.txt"
        return 1
    fi
    if [ ! -s "$dir/flash.bin" ]; then
        echo "DIFF $backend: espflash did not make the flash image $dir/flash.bin"
        return 1
    fi
    if ! make_efuse "$dir/efuse.bin"; then
        echo "DIFF $backend: cannot write the eFuse file"
        return 1
    fi
    built=$(now_ms)

    run_qemu "$backend" "$dir" || failed=1
    ran=$(now_ms)
    "$host" >"$dir/host.txt" || rc=$?
    if [ "$rc" -ne 0 ]; then
        echo "DIFF $backend: the host program ended with exit status $rc"
        failed=1
    fi
    for side in target host; do
        if [ ! -s "$dir/$side.txt" ]; then
            echo "DIFF $backend: the $side output is missing or empty"
            return 1
        fi
        # An empty frame matches an empty frame, so compare.sh accepts it.
        if grep -E $'^RUN .* lit=0\r?$' "$dir/$side.txt" >"$dir/empty.txt"; then
            sed "s/\r\$//;s/^/DIFF $side: empty frame: /" "$dir/empty.txt"
            failed=1
        fi
    done
    # compare.sh only requires the same backend on both sides.
    if ! grep -qx "BEGIN backend=$backend" "$dir/host.txt"; then
        echo "DIFF $backend: the host program did not use this backend"
        failed=1
    fi
    bash "$lib/compare.sh" "$dir/target.txt" "$dir/host.txt" 2>&1 || failed=1
    echo "-- $backend: QEMU run $(seconds $((ran - built))), build $(seconds $((built - start)))"
    return "$failed"
}

# Runs check_backend with its report in $dir/report.txt. Writes $dir/status
# ("<0|1> <time>") last, so a missing status means that the job died.
job() {
    local rc=0 start
    start=$(now_ms)
    check_backend "$1" "$2" >"$2/report.txt" 2>&1 || rc=1
    echo "$rc $(seconds $(($(now_ms) - start)))" >"$2/status"
}

# --- All backends ------------------------------------------------------------

find_tools
host_triple=$(cd "$lib" && rustc -vV | sed -n 's/^host: //p')
[ -n "$host_triple" ] || die "rustc -vV names no host target"

# 1.5 GB per backend, as the sibling checks assume.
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

echo "== $("$qemu" --version | head -n 1), esp32"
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
    rm -f "$dir/status" "$dir/report.txt"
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
        "0 "*) echo "PASS $b (${status[$b]#* })" ;;
        died)
            echo "FAIL $b: the job died without a result"
            failed=1
            ;;
        *)
            echo "FAIL $b (${status[$b]#* })"
            failed=1
            ;;
    esac
done
echo "== total $(seconds $(($(now_ms) - total_start)))"
exit "$failed"
