#!/usr/bin/env bash
# Boots hardware/m5stack-core-basic in Espressif's QEMU (emulated ESP32, chip
# v3.0) and checks that it starts with the floating-point backend, answers
# `list`, `scn k_sqrt` and `run 2` completely, and then answers `scn k_sqrt`
# once more without having restarted. No board is used. An emulator pass is not
# an on-board result, and the us= values it prints are not measurements.
#
#   hardware/m5stack-boot-check.sh [ELF]
#
# Without ELF the firmware is built first (cargo +esp build --release --locked),
# and the checksums of `run 2` are compared with the host's, which
# hardware/kernel-reference computes from the same commit. That needs the
# default Rust toolchain next to the esp one. With ELF the two checksums only
# have to be equal: the program may come from another commit.
#
# Exit codes: 0 started and answered; 1 did not build, did not start, restarted
# or gave a wrong answer; 2 a tool is missing or the arguments are wrong.
#
# hardware/m5stack-boot-check-selftest.sh proves that planted faults fail here.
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
# An empty argument is an unset variable, not a request to build.
[ $# -eq 0 ] || [ -n "$1" ] || usage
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
for t in timeout mkfifo mktemp head tail tr uniq wc dd grep sed; do
    command -v "$t" >/dev/null || missing "$t" "install GNU coreutils, grep and sed"
done
command -v espflash >/dev/null ||
    missing espflash "cargo install espflash --version 4.7.0 --locked"

if [ -z "$elf" ]; then
    command -v cargo >/dev/null || missing cargo "https://rustup.rs"
    cargo +esp --version >/dev/null 2>&1 ||
        missing "the esp Rust toolchain" "cargo install espup --locked && espup install"
    (cd "$here/kernel-reference" && cargo --version) >/dev/null 2>&1 ||
        missing "the default Rust toolchain" "rustup default stable"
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

# Absolute, because cargo runs in other directories and gets paths below it.
case ${TMPDIR:-/} in /*) ;; *) export TMPDIR=$PWD/$TMPDIR ;; esac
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
    for t in curl sha256sum tar xz; do
        command -v "$t" >/dev/null || missing "$t" "apt-get install curl coreutils tar xz-utils"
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
    (cd "$crate" && cargo +esp build --release --locked \
        --message-format=json-render-diagnostics) >"$tmp/build.json" || {
        echo "FAIL: the firmware does not build" >&2
        exit 1
    }
    # Cargo names the program it built. A path put together here could be an old
    # program. Two names make one string with a line break, which is no file.
    elf=$(sed -n 's/.*"executable":"\([^"]*\)".*/\1/p' "$tmp/build.json")
    [ -f "$elf" ] || {
        echo "FAIL: cargo did not name exactly one existing program" >&2
        exit 1
    }
    (cd "$here/kernel-reference" && cargo build -q --release --locked) || {
        echo "FAIL: the host reference (hardware/kernel-reference) does not build" >&2
        exit 1
    }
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
    # Anywhere in a line: the line before may have lost its end.
    if grep -E 'ERR( |$)' <<<"$answer" >/dev/null; then wrong "ERR after '$1'"; fi
}

# has <extended regex> <what>
has() {
    grep -E -- "$1" <<<"$answer" >/dev/null || wrong "$2"
}

wait_for "$boot_timeout" 1 '^READY board=m5stack-core-basic backend=' ||
    wrong "no READY within ${boot_timeout} s"
log | grep -x 'READY board=m5stack-core-basic backend=floating-point' >/dev/null ||
    wrong "READY does not end with backend=floating-point"

send list
for s in k_sqrt k_sin k_cos k_line k_rect line bar pie; do
    has "^SCN $s " "'list' does not name $s"
done
for s in line bar pie; do
    has "^SCENARIO name=[a-z0-9]+ kind=$s n=[0-9]+ radius=[0-9]+\$" \
        "'list' has no complete SCENARIO line for $s"
done
has '^END$' "'list' did not end with END"

send 'scn k_sqrt'
has '^OK scn=k_sqrt$' "'scn k_sqrt' was not accepted"

send 'run 2'
for i in 0 1; do
    has "^RUN scn=k_sqrt platform=native renderer=- i=$i us=[0-9]+ fnv=[0-9a-f]{8}\$" \
        "'run 2' printed no complete RUN line i=$i"
done
[ "$(grep -c '^RUN ' <<<"$answer")" = 2 ] || wrong "'run 2' did not print exactly 2 RUN lines"
[ "$(sed -n 's/^RUN .* fnv=//p' <<<"$answer" | uniq | wc -l)" = 1 ] ||
    wrong "the 2 runs of k_sqrt have different checksums"
has '^END n=2$' "'run 2' did not end with END n=2"

# A firmware that restarts or stops right after the last run does not give this
# answer. One start prints one line from the ROM (rst:0x...) and one READY.
send 'scn k_sqrt'
has '^OK scn=k_sqrt$' "'scn k_sqrt' was not accepted after 'run 2'"
[ "$(log | grep -cE '^(rst:0x|READY )')" = 2 ] || wrong "the firmware restarted"

if grep -qE 'PANIC |^ERR([[:space:]]|$)' "$tmp/serial.log"; then wrong "PANIC or ERR in the serial log"; fi
if [ $# -eq 0 ]; then
    (cd "$here/kernel-reference" &&
        cargo run -q --release --locked -- m5stack-core-basic check "$tmp/serial.log") ||
        wrong "the checksums differ from the host's (hardware/kernel-reference)"
fi
echo "OK: started, answered list, scn k_sqrt and run 2 (emulator, not a board)"
