#!/usr/bin/env bash
# Boots hardware/m5stack-core-basic in Espressif's QEMU (emulated ESP32, chip
# v3.0) and checks that it starts with the floating-point backend, answers
# completely, does not restart and computes like the host:
#   - `list` names every scenario;
#   - `run 2` (k_sqrt, and k_line with both renderers) gives the same checksum
#     twice and, for a firmware built here, that of hardware/kernel-reference;
#   - the line, bar and pie scenarios of `std`: that part of the serial log is
#     compared with the reference by hardware/run.sh check;
#   - the largest line, bar and pie charts: name, kind, n, radius, ok and draw
#     of each are compared with the reference;
#   - k_line: `opt renderer tft` gives the same fnv as `opt renderer none`;
#   - for a firmware built here, the commands of hardware/m5stack-kernels
#     (commands.txt) run all 17 kernel variants twice each, and its compare.sh
#     finds the checksums of all 17 in expected.txt there;
#   - for a firmware built here, QEMU's virtual time (-icount) shows that the
#     k_line and k_rect switches change the code that runs, that every kernel and
#     `run 1` of each chart scenario is timed and that reps=4 prints a mean;
#   - a line of 81 bytes is refused with `ERR line too long`, and the next
#     command still answers. Any other ERR fails the check.
# The references are built during the check from hardware/chart-bench and
# hardware/kernel-reference with the host's cargo (not the esp toolchain). No
# board is used. An emulator pass is not an on-board result, and the us= values
# it prints are not measurements.
#
#   hardware/m5stack-boot-check.sh [ELF]
#
# Without ELF the firmware is built first (cargo +esp build --release --locked),
# and the checksums of `run 2` are compared with the host's, which
# hardware/kernel-reference computes from the same commit, and the 17 kernel
# variants with the stored host values of hardware/m5stack-kernels. With ELF the
# two checksums of a run only have to be equal, and the commands of commands.txt
# are not sent: the program may come from another commit.
# The default Rust toolchain is needed with and without ELF, the esp one only
# without.
#
# Exit codes: 0 started, answered and matched; 1 did not build (firmware or
# reference), did not start, restarted or gave a wrong answer; 2 a tool is
# missing or the arguments are wrong.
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
#   PIXEL_TRACE     file that receives QEMU's trace of all register writes (about
#                   120 MB, overwritten; the caller removes it). If set, the
#                   largest line, bar and pie charts are drawn before `std`, the
#                   session ends 2 s after the END of `std` and exit code 0 only
#                   says that the firmware got that far: none of the comparisons
#                   above is made and nothing after `std` is sent.
#                   hardware/m5stack-pixels/check.sh uses it.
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
for t in timeout mkfifo mktemp head tail tr sort uniq wc dd grep sed awk; do
    command -v "$t" >/dev/null || missing "$t" "install GNU coreutils, grep, sed and awk"
done
command -v espflash >/dev/null ||
    missing espflash "cargo install espflash --version 4.7.0 --locked"
# For the host reference, and to build the firmware.
command -v cargo >/dev/null || missing cargo "https://rustup.rs"

if [ -z "$elf" ]; then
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

# ------------------------------------------------------------- references
# The host references are built with the normal host toolchain and for the
# default math backend: whatever in the environment selects another one is
# dropped.
host() {
    env -u RUSTUP_TOOLCHAIN -u RUSTC -u CARGO -u CARGO_BUILD_TARGET -u RUN_FEATURES "$@"
}

reference_failed() {
    echo "FAIL: the host reference (hardware/chart-bench) does not build or run" >&2
    exit 1
}

# The compared fields of each chart RUN line on stdin.
chart_fields() {
    awk '$1 == "RUN" && $2 ~ /^board=/ {
        split("", f)
        for (i = 2; i <= NF; i++) {
            eq = index($i, "=")
            if (eq > 1) f[substr($i, 1, eq - 1)] = substr($i, eq + 1)
        }
        print "name=" f["name"] " kind=" f["kind"] " n=" f["n"] \
            " radius=" f["radius"] " ok=" f["ok"] " draw=" f["draw"]
    }'
}

# The largest charts. Their values are computed here, not stored: they change
# with the chart drawing. Done before the emulator starts, so that a build of
# the reference does not count against its time limit.
charts=(
    'run kind=line n=256'
    'run kind=bar n=256'
    'run kind=pie n=16 radius=54'
)
chart_refs=()
for c in "${charts[@]}"; do
    # shellcheck disable=SC2086 # the command's words are separate arguments
    out=$(cd "$here/.." && host cargo run -q --manifest-path hardware/chart-bench/Cargo.toml \
        --example reference -- m5stack-core-basic $c) || reference_failed
    ref=$(chart_fields <<<"$out")
    fields='^name=[^ ]+ kind=[^ ]+ n=[0-9]+ radius=[0-9]+ ok=[01] draw=[0-9a-f]{8}$'
    [[ $ref =~ $fields ]] || {
        echo "FAIL: the host reference printed no single complete RUN line for '$c'" >&2
        exit 1
    }
    chart_refs+=("$ref")
done

# --------------------------------------------------------------- emulator
mkfifo "$tmp/in"
# Read-write, so that neither this open nor QEMU's blocks.
exec 3<>"$tmp/in"
: >"$tmp/serial.log"
trace_args=()
if [ -n "${PIXEL_TRACE:-}" ]; then
    trace_args=(-trace memory_region_ops_write -D "$PIXEL_TRACE")
fi
# The commands that run all kernel variants. With ELF they are not sent.
kernels=$here/m5stack-kernels
kernel_commands=()
if [ $# -eq 0 ]; then
    mapfile -t kernel_commands <"$kernels/commands.txt"
fi
# -icount shift=7 counts 128 ns of virtual time per instruction. The ROM and the
# bootloader wait in virtual time, so a smaller shift makes the start cost more
# host instructions: with shift=3, READY took 6 to 18 s on 4 idle CPUs (with
# shift=7, 2 to 3 s), more than the self-test's BOOT_TIMEOUT.
# The outer timeout stops QEMU even if this script is killed with SIGKILL.
# 23 is the most `send` commands below outside the loop over kernel_commands,
# those of run_twice and the other loops included.
commands=$((23 + ${#kernel_commands[@]}))
timeout --kill-after=5 $((boot_timeout + commands * answer_timeout + 30)) \
    "$qemu" -nographic -machine esp32 \
    -drive "file=$tmp/flash.bin,if=mtd,format=raw" \
    -drive "file=$tmp/efuse.bin,if=none,format=raw,id=efuse" \
    -global driver=nvram.esp32.efuse,property=drive,value=efuse \
    -serial stdio -monitor none -icount shift=7 \
    ${trace_args[@]+"${trace_args[@]}"} \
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

# send <command> [<ERR line>]: writes it, waits for its END and leaves the
# answer in $answer. The answer must have no ERR line, or exactly the given one.
send() {
    local first
    first=$(($(wc -l <"$tmp/serial.log") + 1))
    printf '%s\n' "$1" >&3
    wait_for "$answer_timeout" "$first" '^END( n=[0-9]+)?$' ||
        wrong "no END within ${answer_timeout} s after '$1'"
    answer=$(log | tail -n "+$first")
    # Anywhere in a line: the line before may have lost its end.
    local errors
    errors=$(grep -E 'ERR( |$)' <<<"$answer") || true
    if [ "$errors" != "${2:-}" ]; then
        [ -n "${2:-}" ] || wrong "ERR after '$1'"
        wrong "expected '$2' and no other ERR after '$1'"
    fi
}

# has <extended regex> <what>
has() {
    grep -E -- "$1" <<<"$answer" >/dev/null || wrong "$2"
}

# One start prints one line from the ROM (rst:0x...) and one READY.
no_restart() {
    [ "$(log | grep -cE '^(rst:0x|READY )')" = 2 ] || wrong "the firmware restarted"
}

# run_twice <renderer>: `run 2` of k_line; leaves the common checksum in $fnv.
run_twice() {
    local i sums
    send 'run 2'
    for i in 0 1; do
        has "^RUN scn=k_line platform=[a-z-]+ renderer=$1 i=$i us=[0-9]+ fnv=[0-9a-f]{8}\$" \
            "'run 2' printed no complete k_line RUN line i=$i with renderer=$1"
    done
    [ "$(grep -c '^RUN ' <<<"$answer")" = 2 ] || wrong "'run 2' did not print exactly 2 RUN lines"
    has '^END n=2$' "'run 2' did not end with END n=2"
    sums=$(sed -n 's/^RUN .* fnv=//p' <<<"$answer" | sort -u)
    [[ $sums =~ ^[0-9a-f]{8}$ ]] || wrong "the two k_line runs with renderer=$1 differ"
    fnv=$sums
    printf '%s\n' "$answer" >>"$tmp/kernels.log"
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
printf '%s\n' "$answer" >"$tmp/kernels.log"

if [ -n "${PIXEL_TRACE:-}" ]; then
    # Larger charts first: `std` must clear what they drew.
    for c in "${charts[@]}"; do
        send "$c"
        has '^END$' "'$c' did not end with END"
    done
fi
send std
has '^END$' "'std' did not end with END"
if [ -n "${PIXEL_TRACE:-}" ]; then
    # `std` draws its label after END. A later chart would draw over these.
    sleep 2
    if grep -q 'PANIC ' "$tmp/serial.log"; then wrong "the firmware panicked"; fi
    kill -0 "$qemu_pid" 2>/dev/null || wrong "the emulator stopped by itself"
    echo "OK: started and answered std; pixel trace recorded, nothing compared (emulator, not a board)"
    exit 0
fi
printf '%s\n' "$answer" >"$tmp/std.log"

# A firmware that restarts or stops right after the last run does not give this
# answer.
send 'scn k_sqrt'
has '^OK scn=k_sqrt$' "'scn k_sqrt' was not accepted after 'std'"
no_restart

for i in "${!charts[@]}"; do
    send "${charts[i]}"
    has '^END$' "'${charts[i]}' did not end with END"
    got=$(chart_fields <<<"$answer")
    [ "$got" = "${chart_refs[i]}" ] ||
        wrong "'${charts[i]}' does not match the host reference: got '$got', want '${chart_refs[i]}'"
done

# The TFTRenderer path, which no chart runs, against the platform's own.
send 'opt renderer none'
has '^OK opt renderer=none$' "'opt renderer none' was not accepted"
send 'scn k_line'
has '^OK scn=k_line$' "'scn k_line' was not accepted"
run_twice none
fnv_none=$fnv
send 'opt renderer tft'
has '^OK opt renderer=tft$' "'opt renderer tft' was not accepted"
run_twice tft
[ "$fnv" = "$fnv_none" ] ||
    wrong "k_line: fnv=$fnv with renderer=tft, fnv=$fnv_none with renderer=none"

# All kernel variants. commands.txt sets the renderer and platform it needs,
# whatever is on by now, and leaves the defaults (none, native). Only its
# answers are compared with expected.txt: the runs above would otherwise stand
# in for a run that it lacks. compare.sh reads the backend from READY.
if [ $# -eq 0 ]; then
    log | grep 'READY board=' >"$tmp/all-kernels.log"
    for c in "${kernel_commands[@]}"; do
        send "$c"
        if [ "$c" = 'run 2' ]; then
            [ "$(grep -c '^RUN ' <<<"$answer")" = 2 ] || wrong "'run 2' did not print exactly 2 RUN lines"
            has '^END n=2$' "'run 2' did not end with END n=2"
        fi
        printf '%s\n' "$answer" >>"$tmp/all-kernels.log"
    done
    no_restart

    # value <key> <RUN line>
    value() { sed -n "s/.* $1=\([^ ]*\).*/\1/p" <<<"$2"; }
    # near <us> <us of std> <what>: within 20 %.
    near() {
        if ! [[ $1 =~ ^[0-9]+$ && $2 =~ ^[0-9]+$ ]] ||
            [ $(($1 * 10)) -lt $(($2 * 8)) ] || [ $(($1 * 10)) -gt $(($2 * 12)) ]; then
            wrong "$3: us=$1, but us=$2 in 'std'"
        fi
    }
    # The chart scenarios of the switches, which nothing above runs.
    for k in line bar pie; do
        std_line=$(tr -d '\r' <"$tmp/std.log" | grep "^RUN .* kind=$k ")
        send "scn $k"
        has "^OK scn=$k\$" "'scn $k' was not accepted"
        send 'run 1'
        line=$(grep "^RUN scn=$k " <<<"$answer") || wrong "no RUN line for 'scn $k'"
        [ "$(value fnv "$line")" = "$(value draw "$std_line")" ] ||
            wrong "'scn $k': fnv differs from draw= in 'std'"
        near "$(value us "$line")" "$(value us "$std_line")" "'scn $k', 'run 1'"
    done
    # reps= is the mean of that many draws, not less.
    std_line=$(tr -d '\r' <"$tmp/std.log" | grep '^RUN .* kind=bar ')
    send 'run kind=bar reps=4'
    line=$(grep '^RUN ' <<<"$answer") || wrong "no RUN line for 'run kind=bar reps=4'"
    near "$(value us "$line")" "$(value us "$std_line")" "'run kind=bar reps=4'"
fi

# 81 bytes, one more than a command may have.
printf -v long '%81s' ''
send "${long// /x}" 'ERR line too long'
[ "$answer" = $'ERR line too long\nEND' ] ||
    wrong "the answer to a line of 81 bytes is not just 'ERR line too long' and END"
send 'scn k_sqrt'
has '^OK scn=k_sqrt$' "no valid answer after the line of 81 bytes"
# A panic or hang shortly after the last answer.
sleep 2
send list
has '^END$' "no complete answer to the last 'list'"
no_restart

# The one ERR of the whole session is the one asked for.
if grep -q 'PANIC ' "$tmp/serial.log" ||
    [ "$(log | grep -E '^ERR([[:space:]]|$)')" != 'ERR line too long' ]; then
    wrong "PANIC or an unexpected ERR in the serial log"
fi

# ------------------------------------------------------------- comparison
# Only the answers to `run 2`: kernel-reference counts the ERR asked for above as
# a fault. Partial, because not every kernel scenario is run.
if [ $# -eq 0 ]; then
    (cd "$here/kernel-reference" &&
        cargo run -q --release --locked -- m5stack-core-basic check --partial "$tmp/kernels.log") ||
        wrong "the checksums differ from the host's (hardware/kernel-reference)"
fi
# Only the answer to `std`: run.sh counts a RUN line without a reference line as
# bad. run.sh puts its scratch files into TMPDIR.
rc=0
report=$(host TMPDIR="$tmp" bash "$here/run.sh" check m5stack-core-basic "$tmp/std.log") || rc=$?
[ -z "$report" ] || printf '%s\n' "$report"
# With these arguments, run.sh exits 2 only when the reference fails.
[ "$rc" != 2 ] || reference_failed
if [ "$rc" != 0 ] ||
    ! grep -qxF 'check m5stack-core-basic: 3 match, 0 bad (0 missing)' <<<"$report"; then
    wrong "line, bar and pie do not match the host reference"
fi
kernel_result=
if [ $# -eq 0 ]; then
    rc=0
    report=$(bash "$kernels/compare.sh" "$tmp/all-kernels.log") || rc=$?
    [ -z "$report" ] || printf '%s\n' "$report"
    if [ "$rc" != 0 ] || ! grep -qxF 'kernels: 17 match, 0 bad (0 missing)' <<<"$report"; then
        wrong "the kernel checksums differ from hardware/m5stack-kernels/expected.txt or a variant is missing"
    fi
    # Equal checksums cannot show which code ran or what was timed. us= follows
    # the instruction count here (-icount): compare the lowest of each variant.
    # These are emulator instruction counts, not speeds of a board. Only a
    # difference is asked for, not which variant is lower: that moves with how
    # the compiler inlines (a change of the library turned math from 21 % above
    # k_line native into 2 % below it). The same code gives the same us= to
    # within 1, so 0.5 % tells it apart. The margins are small (about 1.8 % for
    # k_line and 2.3 % for k_rect), so an intended change of a kernel or of the
    # toolchain may need new rules. k_line native and generic run the same
    # number of instructions, so these rules cannot tell those two apart.
    report=$(tr -d '\r' <"$tmp/all-kernels.log" | awk '
        $1 == "RUN" && $2 ~ /^scn=k_/ {
            split("", f)
            for (i = 2; i <= NF; i++) { eq = index($i, "="); f[substr($i, 1, eq - 1)] = substr($i, eq + 1) }
            k = f["scn"] " " f["platform"] " " f["renderer"]
            if (!(k in low) || f["us"] + 0 < low[k]) low[k] = f["us"] + 0
        }
        function differ(a, b,    d) {
            d = low[a] - low[b]
            if (d < 0) d = -d
            if (!(d * 200 > low[b]))
                print a " (us=" low[a] ") is within 0.5 % of " b " (us=" low[b] ")"
        }
        END {
            for (k in low) if (low[k] < 100) print k ": us=" low[k] ", the kernel was not timed"
            differ("k_line native none", "k_line - tft")
            differ("k_line native none", "k_line math none")
            differ("k_line generic none", "k_line math none")
            differ("k_rect generic none", "k_rect native none")
        }') || wrong "the kernel times cannot be read"
    [ -z "$report" ] || wrong "kernel times: $report"
    kernel_result='; 17 kernel variants match the host values'
fi
echo "OK: started, answered list, scn k_sqrt, run 2 and std; line, bar and pie match the host reference;" \
    "largest line, bar and pie match it; k_line has the same fnv with renderer tft and none;" \
    "81 bytes refused and the next command answered${kernel_result} (emulator, not a board)"
