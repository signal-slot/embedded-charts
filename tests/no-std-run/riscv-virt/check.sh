#!/usr/bin/env bash
# Runs the scenarios of tests/no-std-run as riscv32imac-unknown-none-elf code on
# QEMU's riscv32 `virt` machine and compares every line with a host program
# built from the same sources with the same maths backend. It also fails if a
# scenario of ../scenarios.txt is missing or the host drew an empty frame.
#
# Usage: check.sh [--jobs <n>] [--timeout <seconds>] [--fault <kind>] [<backend>...]
#
#   <backend>    floating-point, libm-math, fixed-point, integer-math or
#                cordic-math; all five if none is named
#   --jobs       backends built and run at the same time (default: as many as
#                cores and available memory allow)
#   --timeout    limit for one QEMU run (default: 120)
#   --fault      build a deliberate fault into the image, so that the check must
#                fail: panic, trap, hang, sum or missing (for selftest.sh)
#
# Exit status: 0 every line of every backend matches; 1 any difference, panic,
# trap, timeout, build failure or QEMU error; 2 wrong usage or no usable QEMU.
# A failing backend does not stop the others.
#
# QEMU is $QEMU_SYSTEM_RISCV32, else qemu-system-riscv32 on PATH, else a copy
# unpacked from the distribution's packages (Debian/Ubuntu, no root needed) into
# $CONNECTED_DEPS_DIR/qemu-riscv32, or target/qemu-riscv32 without that variable.
set -euo pipefail
export LC_ALL=C
# The caller must not decide what is built or where it is put. CDPATH would
# also send the `cd` of HERE below to another checkout.
unset CARGO_BUILD_TARGET CARGO_BUILD_RUSTFLAGS RUSTFLAGS CARGO_ENCODED_RUSTFLAGS CDPATH

TARGET=riscv32imac-unknown-none-elf
ALL=(floating-point libm-math fixed-point integer-math cordic-math)
# Available memory wanted per backend built at the same time.
MIB_PER_JOB=1024

HERE=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
LIB=$(dirname "$HERE")
OUT=$HERE/target
QEMU_DIR=${CONNECTED_DEPS_DIR:-$OUT}/qemu-riscv32

log() { echo "$*" >&2; }
usage() {
    log "check.sh: $*"
    log "usage: check.sh [--jobs <n>] [--timeout <seconds>] [--fault <kind>] [<backend>...]"
    exit 2
}

jobs='' limit=120 fault=''
backends=()
while [ "$#" -gt 0 ]; do
    case $1 in
        --jobs | --timeout | --fault)
            [ "$#" -ge 2 ] || usage "$1 needs a value"
            case $1 in
                --jobs) jobs=$2 ;;
                --timeout) limit=$2 ;;
                --fault) fault=$2 ;;
            esac
            shift
            ;;
        -h | --help)
            sed -n '2,/^set /{/^set /d;s/^# \{0,1\}//;p}' "${BASH_SOURCE[0]}"
            exit 0
            ;;
        -*) usage "unknown option $1" ;;
        *)
            [[ " ${ALL[*]} " == *" $1 "* ]] || usage "unknown backend '$1' (${ALL[*]})"
            # Twice the same one would share a target directory.
            [[ " ${backends[*]} " == *" $1 "* ]] || backends+=("$1")
            ;;
    esac
    shift
done
[ "${#backends[@]}" -gt 0 ] || backends=("${ALL[@]}")
[[ $limit =~ ^[1-9][0-9]*$ ]] || usage "--timeout: not a positive number: $limit"
[[ -z $jobs || $jobs =~ ^[1-9][0-9]*$ ]] || usage "--jobs: not a positive number: $jobs"
case $fault in
    '' | panic | trap | hang | sum | missing) ;;
    *) usage "unknown fault '$fault'" ;;
esac

# --------------------------------------------------------------------- QEMU

qemu_works() { "$@" -machine help 2>/dev/null | grep '^virt ' >/dev/null; }

use_unpacked() {
    local root=$QEMU_DIR/root libs
    libs=$root/usr/lib/$(uname -m)-linux-gnu:$root/lib/$(uname -m)-linux-gnu
    QEMU=(env "LD_LIBRARY_PATH=$libs${LD_LIBRARY_PATH:+:$LD_LIBRARY_PATH}"
        "$root/usr/bin/qemu-system-riscv32")
    [ -x "$root/usr/bin/qemu-system-riscv32" ] && qemu_works "${QEMU[@]}"
}

# fetch_qemu [<library package>...]: unpacks the emulator's package and the
# libraries into a new directory and puts it in place only when it is complete.
# Ubuntu 26.04 has the emulator in qemu-system-riscv, older releases have it in
# qemu-system-misc.
fetch_qemu() {
    local new deb
    mkdir -p "$(dirname "$QEMU_DIR")" || return 1
    new=$(mktemp -d "$QEMU_DIR.XXXXXX") || return 1
    for QEMU_PACKAGE in qemu-system-riscv qemu-system-misc ''; do
        if [ -z "$QEMU_PACKAGE" ]; then
            log "error: neither package gave a qemu-system-riscv32"
            return 1
        fi
        rm -rf "${new:?}/debs" "${new:?}/root"
        mkdir "$new/debs" "$new/root" || return 1
        log "Fetching $QEMU_PACKAGE and $# libraries into $QEMU_DIR (no root needed)..."
        (cd "$new/debs" && apt-get download "$QEMU_PACKAGE" "$@") >&2 || continue
        for deb in "$new"/debs/*.deb; do
            dpkg -x "$deb" "$new/root" || return 1
        done
        if [ -x "$new/root/usr/bin/qemu-system-riscv32" ]; then break; fi
    done
    if [ -e "$QEMU_DIR" ]; then mv -T "$QEMU_DIR" "$new/replaced" || return 1; fi
    mv -T "$new" "$QEMU_DIR"
}

missing_libraries() {
    local p
    apt-cache depends --recurse --no-recommends --no-suggests --no-conflicts \
        --no-breaks --no-replaces --no-enhances "${QEMU_PACKAGE:-qemu-system-misc}" 2>/dev/null |
        grep '^lib' | sort -u | while read -r p; do
        dpkg-query -W -f='${Status}' "$p" 2>/dev/null | grep 'install ok installed' >/dev/null ||
            echo "$p"
    done
}

find_qemu() {
    if [ -n "${QEMU_SYSTEM_RISCV32:-}" ]; then
        QEMU=("$QEMU_SYSTEM_RISCV32")
        if qemu_works "${QEMU[@]}"; then return; fi
        log "error: \$QEMU_SYSTEM_RISCV32 ($QEMU_SYSTEM_RISCV32) does not run or has no virt machine"
        exit 2
    fi
    QEMU=(qemu-system-riscv32)
    if qemu_works "${QEMU[@]}" || use_unpacked; then return; fi
    if command -v apt-get >/dev/null && command -v dpkg >/dev/null; then
        if fetch_qemu && use_unpacked; then return; fi
        local libs
        mapfile -t libs < <(missing_libraries)
        if [ "${#libs[@]}" -gt 0 ] && fetch_qemu "${libs[@]}" && use_unpacked; then return; fi
    fi
    log "error: no usable qemu-system-riscv32. Install it (Debian/Ubuntu: qemu-system-riscv,"
    log "       before 26.04 qemu-system-misc)"
    log "       or set QEMU_SYSTEM_RISCV32. Nothing was run."
    exit 2
}

# -------------------------------------------------------------- one backend

# build <backend> <dir>: the host program and the image, both in release.
build() {
    local features=$1 dir=$2
    # A build can succeed and put the new program elsewhere, so no program of
    # an earlier build may be left. Cargo puts it back even without a rebuild.
    rm -f "${dir:?}/$HOST/release/host" "${dir:?}/$TARGET/release/riscv-virt" || return 1
    # The host program is the library's, with the library's lock file. Cargo
    # runs here so that no configuration of the caller's directory applies, and
    # --target overrides a build.target from any other configuration.
    (cd "$HERE" && cargo build --release --locked --quiet --bin host --target "$HOST" \
        --manifest-path "$LIB/Cargo.toml" \
        --no-default-features --features "$features" --target-dir "$dir") || return 1
    if [ -n "$fault" ]; then features+=,fault-$fault; fi
    (cd "$HERE" && cargo build --release --locked --quiet --target "$TARGET" \
        --no-default-features --features "$features" --target-dir "$dir")
}

# run_backend <backend>: prints the report and leaves "PASS" or "FAIL <reason>"
# in the backend's directory. No verdict file means that it did not finish.
run_backend() {
    local backend=$1 dir=$OUT/$1 rc=0 start built stopped reason='' empty
    start=$(now)
    echo "=== $backend${fault:+ (deliberate fault: $fault)}"
    if ! build "$backend" "$dir"; then
        echo "FAIL build error" | tee "$dir/verdict"
        return
    fi
    if ! "$dir/$HOST/release/host" >"$dir/host.out"; then
        echo "FAIL host program error" | tee "$dir/verdict"
        return
    fi
    built=$(now)
    timeout --kill-after=5 "$limit" "${QEMU[@]}" -machine virt -bios none -nodefaults \
        -display none -monitor none -serial stdio \
        -kernel "$dir/$TARGET/release/riscv-virt" \
        </dev/null >"$dir/target.out" 2>"$dir/qemu.err" || rc=$?
    stopped=$(now)
    sed 's/^/qemu: /' "$dir/qemu.err"
    # 3 to 5 are the image's own, see src/main.rs.
    case $rc in
        0) ;;
        3) reason="panic (QEMU exit status 3)" ;;
        4) reason="trap (QEMU exit status 4)" ;;
        5) reason="trap during start-up (QEMU exit status 5)" ;;
        124 | 137) reason="timeout after $limit s" ;;
        *) reason="QEMU error (exit status $rc)" ;;
    esac
    # Also after a failed run: it shows how far the image came.
    if ! bash "$LIB/compare.sh" "$dir/target.out" "$dir/host.out" "$LIB/scenarios.txt"; then
        reason+="${reason:+, }output differs from the host's"
    fi
    # The same empty frame on both sides matches, so compare.sh accepts it.
    empty=$(sed -n 's/^RUN name=\([^ ]*\) .* lit=0$/DIFF \1: the host drew an empty frame (lit=0)/p' "$dir/host.out")
    if [ -n "$empty" ]; then
        echo "$empty"
        reason+="${reason:+, }empty frame on the host"
    fi
    echo "time $backend: build $(seconds "$start" "$built"), QEMU run $(seconds "$built" "$stopped")"
    echo "${reason:+FAIL }${reason:-PASS}" | tee "$dir/verdict"
}

now() { date +%s%3N; }
seconds() { printf '%d.%03d s' $((($2 - $1) / 1000)) $((($2 - $1) % 1000)); }

# --------------------------------------------------------------------- main

begin=$(now)
# Both from HERE: a toolchain file in the caller's directory must not count.
if command -v rustup >/dev/null &&
    ! (cd "$HERE" && rustup target list --installed) | grep -x "$TARGET" >/dev/null; then
    log "Installing the $TARGET target..."
    (cd "$HERE" && rustup target add "$TARGET") >&2
fi
HOST=$(cd "$HERE" && rustc -vV | sed -n 's/^host: //p')
[ -n "$HOST" ] || { log "error: rustc does not name its host"; exit 2; }

mkdir -p "$OUT"
# Two checks at once would overwrite each other's images.
exec 9>"$OUT/check.lock"
flock 9
find_qemu

cores=$(nproc)
if [ -z "$jobs" ]; then
    mib=$(awk '/^MemAvailable:/ { print int($2 / 1024) }' /proc/meminfo)
    jobs=$((mib / MIB_PER_JOB))
    if [ "$jobs" -gt "$cores" ]; then jobs=$cores; fi
    if [ "$jobs" -lt 1 ]; then jobs=1; fi
fi
if [ "$jobs" -gt "${#backends[@]}" ]; then jobs=${#backends[@]}; fi
# Share the cores between the cargo processes.
export CARGO_BUILD_JOBS=$(((cores + jobs - 1) / jobs))

echo "$("${QEMU[@]}" --version | sed -n 1p), machine virt; ${#backends[@]} backend(s), $jobs at a time"

for b in "${backends[@]}"; do
    dir=${OUT:?}/${b:?}
    mkdir -p "$dir"
    # Nothing of an earlier run may count for this one.
    rm -f "${dir:?}/verdict" "${dir:?}/report" "${dir:?}/host.out" "${dir:?}/target.out"
    while [ "$(jobs -pr | wc -l)" -ge "$jobs" ]; do wait -n || true; done
    run_backend "$b" >"$dir/report" 2>&1 9>&- &
done
wait

failed=0
for b in "${backends[@]}"; do
    cat "$OUT/$b/report"
    echo
done
echo "Summary:"
for b in "${backends[@]}"; do
    verdict=$(cat "$OUT/$b/verdict" 2>/dev/null || echo "FAIL did not finish")
    [ "$verdict" = PASS ] || failed=1
    printf '  %-15s %s\n' "$b" "$verdict"
done
echo "Wall time: $(seconds "$begin" "$(now)")"
exit "$failed"
