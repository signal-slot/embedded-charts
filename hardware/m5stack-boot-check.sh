#!/usr/bin/env bash
# Boots hardware/m5stack-core-basic in Espressif's QEMU (emulated ESP32, chip
# v3.0) and checks that it starts, answers on the serial port and computes the
# line, bar and pie scenarios of `std` like the host: the serial log is compared
# with the reference by hardware/run.sh check, which builds it from
# hardware/chart-bench with the host's cargo (not the esp toolchain). No board
# is used. An emulator pass is not an on-board result, and the us= values it
# prints are not measurements.
#
#   hardware/m5stack-boot-check.sh [ELF]
#
# Without ELF the firmware is built first (cargo +esp build --release --locked).
# The host's cargo is needed with and without ELF.
#
# Exit codes: 0 started, answered and matched; 1 did not build (firmware or
# reference), did not start or gave a wrong answer; 2 a tool is missing or the
# arguments are wrong.
#
# Environment (all optional):
#   QEMU_XTENSA     qemu-system-xtensa to use; otherwise the pinned release is
#                   downloaded (x86_64 Linux only) and its SHA-256 checked
#   QEMU_CACHE_DIR  where the downloaded archive is kept
#                   (default: ${XDG_CACHE_HOME:-~/.cache}/esp-qemu)
#   BOOT_TIMEOUT    seconds to wait for READY (default 30)
#   ANSWER_TIMEOUT  seconds to wait for each END (default 60)
#   BOOT_LOG        file that receives a copy of the serial log
set -euo pipefail

qemu_tag=esp-develop-9.2.2-20261109
qemu_file='qemu-xtensa-softmmu-esp_develop_9.2.2_20261109-x86_64-linux-gnu.tar.xz'
qemu_url=https://github.com/espressif/qemu/releases/download/$qemu_tag/$qemu_file
qemu_sha256=fbc3bffa9fa71192847969a627a584aabe2e86d85bed4902a096ff06c2b8a815

here=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
crate=$here/m5stack-core-basic
boot_timeout=${BOOT_TIMEOUT:-30}
answer_timeout=${ANSWER_TIMEOUT:-60}

tmp=
qemu_pid=

cleanup() {
    local rc=$?
    if [ -n "$qemu_pid" ]; then
        kill "$qemu_pid" 2>/dev/null || true
        wait "$qemu_pid" 2>/dev/null || true
    fi
    if [ -n "$tmp" ]; then
        if [ -n "${BOOT_LOG:-}" ] && [ -f "$tmp/serial.log" ]; then
            cp "$tmp/serial.log" "$BOOT_LOG" || true
        fi
        rm -rf "$tmp"
    fi
    exit "$rc"
}
trap cleanup EXIT
trap 'exit 130' INT
trap 'exit 143' TERM

# missing <tool> <how to get it>
missing() {
    printf 'missing tool: %s\n  get it: %s\n' "$1" "$2" >&2
    exit 2
}

usage() {
    printf 'usage: %s [ELF]\n' "${0##*/}" >&2
    exit 2
}

# Last lines of a file, without carriage returns, on stderr.
show_tail() {
    printf -- '--- last lines of %s ---\n' "$2" >&2
    tail -n 25 "$1" | tr -d '\r' >&2
    printf -- '--- end ---\n' >&2
}

wrong() {
    printf 'FAIL: %s\n' "$1" >&2
    show_tail "$tmp/serial.log" "the serial log"
    exit 1
}

# -------------------------------------------------------------- arguments
[ $# -le 1 ] || usage
elf=${1:-}
case $elf in -*) usage ;; esac
if [ -n "$elf" ] && [ ! -f "$elf" ]; then
    printf 'no such file: %s\n' "$elf" >&2
    exit 2
fi
for t in "$boot_timeout" "$answer_timeout"; do
    [[ $t =~ ^[1-9][0-9]*$ ]] || { echo "timeouts must be whole seconds" >&2; exit 2; }
done

# ------------------------------------------------------------------ tools
for t in timeout mkfifo tail tr dd grep awk; do
    command -v "$t" >/dev/null || missing "$t" "install GNU coreutils and grep"
done
command -v espflash >/dev/null ||
    missing espflash "cargo install espflash --version 4.7.0 --locked"
# For the host reference, and to build the firmware.
command -v cargo >/dev/null || missing cargo "https://rustup.rs"

if [ -z "$elf" ]; then
    cargo +esp --version >/dev/null 2>&1 ||
        missing "the esp Rust toolchain" "cargo install espup --locked && espup install"
    if ! command -v xtensa-esp32-elf-gcc >/dev/null; then
        export_file=${ESPUP_EXPORT_FILE:-$HOME/export-esp.sh}
        if [ -f "$export_file" ]; then
            # shellcheck disable=SC1090
            . "$export_file"
        fi
    fi
    command -v xtensa-esp32-elf-gcc >/dev/null ||
        missing xtensa-esp32-elf-gcc "espup install, then: . ~/export-esp.sh"
fi

scratch=${TMPDIR:-$crate/target}
mkdir -p "$scratch"
tmp=$(mktemp -d "$scratch/m5-boot-check.XXXXXX")

qemu=${QEMU_XTENSA:-}
if [ -n "$qemu" ]; then
    command -v "$qemu" >/dev/null ||
        missing "$qemu (QEMU_XTENSA)" "point QEMU_XTENSA at Espressif's qemu-system-xtensa, or unset it to download"
else
    [ "$(uname -s)-$(uname -m)" = Linux-x86_64 ] ||
        missing qemu-system-xtensa "download a build of $qemu_tag from https://github.com/espressif/qemu/releases and set QEMU_XTENSA"
    for t in curl sha256sum xz; do
        command -v "$t" >/dev/null || missing "$t" "apt-get install curl coreutils xz-utils"
    done
    cache=${QEMU_CACHE_DIR:-${XDG_CACHE_HOME:-$HOME/.cache}/esp-qemu}
    mkdir -p "$cache"
    archive=$cache/$qemu_file
    if [ ! -f "$archive" ]; then
        echo "downloading $qemu_url"
        curl -fsSL --retry 3 --max-time 600 -o "$archive.part.$$" "$qemu_url" || {
            rm -f "$archive.part.$$"
            missing qemu-system-xtensa "the download failed; fetch $qemu_url into $cache"
        }
        mv "$archive.part.$$" "$archive"
    fi
    echo "$qemu_sha256  $archive" | sha256sum -c --status || {
        rm -f "$archive"
        missing qemu-system-xtensa "SHA-256 mismatch, archive deleted; run again"
    }
    tar -xJf "$archive" -C "$tmp"
    qemu=$tmp/qemu/bin/qemu-system-xtensa
fi
if ! "$qemu" --version >"$tmp/qemu-version" 2>&1; then
    cat "$tmp/qemu-version" >&2
    missing "a library that QEMU needs" "apt-get install libgcrypt20 libglib2.0-0 libpixman-1-0 libsdl2-2.0-0 libslirp0"
fi
machines=$("$qemu" -machine help 2>/dev/null) || machines=
grep -q '^esp32 ' <<<"$machines" ||
    missing "QEMU with the esp32 machine" "use Espressif's build ($qemu_tag), not the distribution's"

# ------------------------------------------------------------------ build
if [ -z "$elf" ]; then
    echo "building $crate"
    (cd "$crate" && cargo +esp build --release --locked) || {
        echo "FAIL: the firmware does not build" >&2
        exit 1
    }
    target_dir=${CARGO_TARGET_DIR:-target}
    case $target_dir in /*) ;; *) target_dir=$crate/$target_dir ;; esac
    elf=$target_dir/xtensa-esp32-none-elf/release/m5stack-core-basic-demo
fi

# ----------------------------------------------------------------- images
if ! espflash save-image --chip esp32 --merge --flash-size 4mb "$elf" "$tmp/flash.bin" \
    >"$tmp/espflash.log" 2>&1; then
    echo "FAIL: espflash cannot make an image from $elf" >&2
    show_tail "$tmp/espflash.log" "espflash's output"
    exit 1
fi
# eFuse block for chip revision v3.0 (an all-zero file reads as v0.0, which
# the bootloader refuses): 124 bytes, byte 13 = 0x80, byte 22 = 0x10.
dd if=/dev/zero of="$tmp/efuse.bin" bs=124 count=1 status=none
printf '\200' | dd of="$tmp/efuse.bin" bs=1 seek=13 conv=notrunc status=none
printf '\020' | dd of="$tmp/efuse.bin" bs=1 seek=22 conv=notrunc status=none

# --------------------------------------------------------------- emulator
mkfifo "$tmp/in"
# Read-write, so that neither this open nor QEMU's blocks.
exec 3<>"$tmp/in"
: >"$tmp/serial.log"
# The outer timeout stops QEMU even if this script is killed with SIGKILL.
timeout --kill-after=5 $((boot_timeout + 4 * answer_timeout + 30)) \
    "$qemu" -nographic -machine esp32 \
    -drive "file=$tmp/flash.bin,if=mtd,format=raw" \
    -drive "file=$tmp/efuse.bin,if=none,format=raw,id=efuse" \
    -global driver=nvram.esp32.efuse,property=drive,value=efuse \
    -serial stdio -monitor none \
    <"$tmp/in" >"$tmp/serial.log" 2>&1 3>&- &
qemu_pid=$!

log() { tr -d '\r' <"$tmp/serial.log"; }

# wait_for <seconds> <first line> <extended regex>
# Waits for a matching complete line at or after <first line> of the log.
wait_for() {
    local deadline=$((SECONDS + $1 + 1)) lines
    while :; do
        # head drops a last line that is still being written.
        lines=$(head -n "$(wc -l <"$tmp/serial.log")" "$tmp/serial.log" | tail -n "+$2" | tr -d '\r')
        if grep -qE -- "$3" <<<"$lines"; then return 0; fi
        if grep -q 'PANIC ' "$tmp/serial.log"; then wrong "the firmware panicked"; fi
        kill -0 "$qemu_pid" 2>/dev/null || wrong "the emulator stopped by itself"
        [ "$SECONDS" -lt "$deadline" ] || return 1
        sleep 0.1
    done
}

# send <command>: writes it, waits for its END and leaves the answer in $answer.
send() {
    local first
    first=$(($(wc -l <"$tmp/serial.log") + 1))
    printf '%s\n' "$1" >&3
    wait_for "$answer_timeout" "$first" '^END( n=[0-9]+)?$' ||
        wrong "no END within ${answer_timeout} s after '$1'"
    answer=$(log | tail -n "+$first")
    if grep -E '^ERR( |$)' <<<"$answer" >/dev/null; then wrong "ERR after '$1'"; fi
}

# has <extended regex> <what>
has() {
    grep -E -- "$1" <<<"$answer" >/dev/null || wrong "$2"
}

wait_for "$boot_timeout" 1 '^READY board=m5stack-core-basic backend=' ||
    wrong "no READY within ${boot_timeout} s"

send list
has '^SCN k_sqrt ' "'list' does not name k_sqrt"
has '^END$' "'list' did not end with END"

send 'scn k_sqrt'
has '^OK scn=k_sqrt$' "'scn k_sqrt' was not accepted"

send 'run 2'
for i in 0 1; do
    has "^RUN scn=k_sqrt platform=native renderer=- i=$i us=[0-9]+ fnv=[0-9a-f]{8}\$" \
        "'run 2' printed no complete RUN line i=$i"
done
[ "$(grep -c '^RUN ' <<<"$answer")" = 2 ] || wrong "'run 2' did not print exactly 2 RUN lines"
has '^END n=2$' "'run 2' did not end with END n=2"

send std
has '^END$' "'std' did not end with END"

if grep -qE 'PANIC |^ERR([[:space:]]|$)' "$tmp/serial.log"; then wrong "PANIC or ERR in the serial log"; fi

# ------------------------------------------------------------- comparison
# The host reference is built with the normal host toolchain and for the default
# math backend: whatever in the environment selects another one is dropped.
# run.sh puts its scratch files into TMPDIR.
rc=0
report=$(env -u RUSTUP_TOOLCHAIN -u RUSTC -u CARGO -u CARGO_BUILD_TARGET -u RUN_FEATURES \
    TMPDIR="$tmp" bash "$here/run.sh" check m5stack-core-basic "$tmp/serial.log") || rc=$?
[ -z "$report" ] || printf '%s\n' "$report"
# With these arguments, run.sh exits 2 only when the reference fails.
if [ "$rc" = 2 ]; then
    echo "FAIL: the host reference (hardware/chart-bench) does not build or run" >&2
    exit 1
fi
if [ "$rc" != 0 ] ||
    ! grep -qxF 'check m5stack-core-basic: 3 match, 0 bad (0 missing)' <<<"$report"; then
    wrong "line, bar and pie do not match the host reference"
fi
echo "OK: started, answered list, scn k_sqrt, run 2 and std; line, bar and pie match the host reference (emulator, not a board)"
