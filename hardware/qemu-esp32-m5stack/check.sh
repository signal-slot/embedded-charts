#!/usr/bin/env bash
# Builds the M5Stack Core Basic firmware, boots it in Espressif's QEMU (machine
# esp32), sends `std` and compares the RUN lines with the host through
# `hardware/run.sh check m5stack-core-basic`. An emulator pass only; see
# README.md.
#
#   QEMU_XTENSA=<qemu-system-xtensa> check.sh [--patched]
#   QEMU_XTENSA=<qemu-system-xtensa> check.sh --image <flash-image>
#   check.sh --log <serial-log>
#
#   --patched  apply esp-hal-1.3.patch to the copy before building
#   --image    boot a ready flash image instead of building one
#   --log      only judge a saved serial log; builds the host reference only
#
# Exit status: 0 pass, 1 the check failed, 2 it could not run (usage, missing
# tool, patch or build failure).
#
# Environment: QEMU_XTENSA (required to boot), BOOT_TIMEOUT (seconds until
# READY, 60), CMD_TIMEOUT (seconds until END after `std`, 120), ESP_EXPORT
# (~/export-esp.sh, sourced if present), ESPFLASH (espflash), ESP_TOOLCHAIN
# (rustup name of the esp Rust toolchain, esp; the firmware's rust-toolchain.toml
# is overridden).
#
# Nothing is edited outside target/ here. The script downloads no tools; cargo
# may fetch the crates of the lock files.
set -euo pipefail

here=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
root=$(cd "$here/../.." && pwd)
out=$here/target
patch=$here/esp-hal-1.3.patch
board=m5stack-core-basic

BOOT_TIMEOUT=${BOOT_TIMEOUT:-60}
CMD_TIMEOUT=${CMD_TIMEOUT:-120}
ESP_EXPORT=${ESP_EXPORT:-$HOME/export-esp.sh}
ESPFLASH=${ESPFLASH:-espflash}
ESP_TOOLCHAIN=${ESP_TOOLCHAIN:-esp}

say() { printf 'check.sh: %s\n' "$*" >&2; }
die() { say "$*"; exit 2; }
fail() { printf 'FAIL: %s\n' "$*"; }

# ------------------------------------------------------------------- verdict

# Judges a serial log. Returns 1 and prints a FAIL line for each reason.
verdict() {
    local log=$1
    if grep -a -q 'PANIC' "$log"; then
        fail "PANIC line: $(grep -a -m1 'PANIC' "$log" | tr -d '\r')"
        return 1
    fi
    if ! grep -a -q "^READY board=$board " "$log"; then
        fail "READY is missing (no 'READY board=$board' line)"
        return 1
    fi
    if ! tr -d '\r' <"$log" |
        awk -v b="READY board=$board " \
            'index($0, b) == 1 { r = 1 } r && $0 == "END" { e = 1 } END { exit !e }'; then
        fail "END is missing (std did not finish)"
        return 1
    fi
    # The firmware is built with its default backend, floating-point, and so
    # must the reference be. Times are not among the compared fields.
    local rc=0
    env -u RUN_FEATURES "$root/hardware/run.sh" check "$board" "$log" || rc=$?
    if [ "$rc" != 0 ]; then
        fail "the RUN lines do not match the host (run.sh check exit $rc)"
        return 1
    fi
}

# --------------------------------------------------------------------- build

# Copies what the firmware build needs into $out/<variant>/tree and leaves the
# flash image in $out/<variant>/fw.bin.
build() {
    local variant=$1 dir tree crate elf
    dir=$out/$variant
    tree=$dir/tree
    crate=$tree/hardware/$board

    # shellcheck disable=SC1090 # written by espup
    [ ! -r "$ESP_EXPORT" ] || . "$ESP_EXPORT"
    command -v "$ESPFLASH" >/dev/null || die "'$ESPFLASH' not found"
    rustc "+$ESP_TOOLCHAIN" -V >/dev/null 2>&1 ||
        die "no Rust toolchain '$ESP_TOOLCHAIN' (espup install; see hardware/README.md)"

    rm -rf "$tree" "$dir/fw.bin"
    mkdir -p "$tree"
    # Tracked and new files as they are in the working tree, no build outputs.
    (cd "$root" &&
        git ls-files -z --cached --others --exclude-standard -- \
            Cargo.toml src benches examples tests \
            hardware/chart-bench "hardware/$board" |
        tar --null -T - -cf -) | tar -xf - -C "$tree"

    if [ "$variant" = patched ]; then
        # The ceiling keeps git from finding this repository above the copy,
        # where `git apply` would skip the paths without an error.
        if (cd "$tree" && GIT_CEILING_DIRECTORIES=$dir git apply "$patch" 2>"$dir/apply.err"); then
            say "applied ${patch##*/}"
        elif (cd "$tree" && GIT_CEILING_DIRECTORIES=$dir git apply --reverse --check "$patch" 2>/dev/null); then
            say "the firmware crate already has ${patch##*/}; building it as it is"
        else
            cat "$dir/apply.err" >&2
            die "${patch##*/} no longer applies"
        fi
    fi

    say "building $variant firmware with $(rustc "+$ESP_TOOLCHAIN" -V), $(
        awk '$0 == "name = \"esp-hal\"" { getline; gsub(/"/, ""); print "esp-hal " $3 }' \
            "$crate/Cargo.lock"
    )"
    # From inside the crate: its .cargo/config.toml sets target and flags.
    # RUSTFLAGS in the environment would replace those flags.
    (cd "$crate" &&
        env -u RUSTFLAGS -u CARGO_ENCODED_RUSTFLAGS CARGO_TARGET_DIR="$dir/cargo" \
            cargo "+$ESP_TOOLCHAIN" build --release --locked) || die "build failed"
    elf=$dir/cargo/xtensa-esp32-none-elf/release/$board-demo
    "$ESPFLASH" save-image --chip esp32 --flash-size 4mb --merge "$elf" "$dir/fw.bin" >&2 ||
        die "espflash save-image failed"
}

# ---------------------------------------------------------------------- boot

qemu_pid=
stop_qemu() {
    [ -n "$qemu_pid" ] || return 0
    kill "$qemu_pid" 2>/dev/null || true
    local _
    for _ in $(seq 50); do
        kill -0 "$qemu_pid" 2>/dev/null || break
        sleep 0.1
    done
    kill -KILL "$qemu_pid" 2>/dev/null || true
    wait "$qemu_pid" 2>/dev/null || true
    qemu_pid=
}

# Waits up to $2 seconds for a whole line matching $1 in $log.
wait_line() {
    local pattern=$1 limit=$2 start=$SECONDS
    while :; do
        if tr -d '\r' <"$log" | grep -a -q -- "$pattern"; then
            return 0
        fi
        if grep -a -q 'PANIC' "$log"; then
            sleep 1 # let the line finish
            return 1
        fi
        if ! kill -0 "$qemu_pid" 2>/dev/null; then
            say "QEMU ended early"
            return 1
        fi
        if [ $((SECONDS - start)) -ge "$limit" ]; then
            say "timeout: nothing after ${limit}s"
            return 1
        fi
        sleep 0.2
    done
}

boot() {
    local dir=$1
    log=$dir/serial.log
    # A chip revision v3.0 eFuse block: esp-hal refuses older silicon.
    head -c 124 /dev/zero >"$dir/efuse.bin"
    printf '\200' | dd of="$dir/efuse.bin" bs=1 seek=13 conv=notrunc status=none
    printf '\020' | dd of="$dir/efuse.bin" bs=1 seek=22 conv=notrunc status=none

    rm -f "$dir/in"
    mkfifo "$dir/in"
    : >"$log"
    exec 3<>"$dir/in"
    trap stop_qemu EXIT
    trap 'exit 130' INT
    trap 'exit 143' TERM
    say "booting $dir/fw.bin in $("$QEMU_XTENSA" --version | head -n 1)"
    # Relative file names: a comma in the path would break -drive.
    (cd "$dir" && exec "$QEMU_XTENSA" -nographic -monitor none -serial stdio -machine esp32 \
        -drive file=fw.bin,if=mtd,format=raw \
        -drive file=efuse.bin,if=none,format=raw,id=efuse \
        -global driver=nvram.esp32.efuse,property=drive,value=efuse) <&3 >"$log" 2>&1 &
    qemu_pid=$!

    if wait_line "^READY board=$board " "$BOOT_TIMEOUT"; then
        sleep 1
        printf 'std\n' >&3
        wait_line '^END$' "$CMD_TIMEOUT" || true
    fi
    stop_qemu
    exec 3>&-
    say "serial log: $log"
    tr -d '\r' <"$log" | grep -a -E '^(READY|RUN|ERR|END|PANIC)' || true
}

# ---------------------------------------------------------------------- main

variant=stock
image=
judge=
while [ $# -gt 0 ]; do
    case $1 in
    --patched) variant=patched ;;
    --image)
        [ $# -ge 2 ] || die "--image needs a file"
        image=$2
        shift
        ;;
    --log)
        [ $# -ge 2 ] || die "--log needs a file"
        judge=$2
        shift
        ;;
    -h | --help)
        sed -n '2,/^set -/{/^#/s/^# \{0,1\}//p}' "${BASH_SOURCE[0]}"
        exit 0
        ;;
    *) die "unknown argument '$1' (try --help)" ;;
    esac
    shift
done

if [ -n "$judge" ]; then
    [ -r "$judge" ] || die "cannot read log '$judge'"
    verdict "$judge" || exit 1
    echo "PASS"
    exit 0
fi

[ -n "${QEMU_XTENSA:-}" ] || die "set QEMU_XTENSA to Espressif's qemu-system-xtensa"
command -v "$QEMU_XTENSA" >/dev/null || die "QEMU_XTENSA: '$QEMU_XTENSA' is not a program"
# boot() changes directory, so a relative path must be resolved first.
QEMU_XTENSA=$(realpath "$(command -v "$QEMU_XTENSA")")

[ -z "$image" ] || variant=image
mkdir -p "$out/$variant"
# Two checks at once would overwrite each other's programs and logs.
exec 9>"$out/$variant.lock"
flock 9

if [ -n "$image" ]; then
    [ -r "$image" ] || die "cannot read image '$image'"
    mkdir -p "$out/image"
    cp "$image" "$out/image/fw.bin"
    variant=image
else
    build "$variant"
fi

boot "$out/$variant"
verdict "$out/$variant/serial.log" || exit 1
echo "PASS (emulator: $variant)"
