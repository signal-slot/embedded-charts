#!/usr/bin/env bash
# Runs the FRDM-MCXA153 firmware with its `shield` feature on an emulated
# Cortex-M33 (QEMU mps2-an505, FPU and DSP off), records what the shield driver
# writes to the SPI and GPIO registers, decodes that into the picture on the
# panel and compares it with the host picture of the same commit
# (../camera-check/render): boot, line, bar and pie, the whole 320x240 panel.
# README.md says what is replaced. A pass is not an on-board result.
#
#   check.sh
#
# Environment: QEMU=<program> replaces qemu-system-arm, QEMU_TIMEOUT=<seconds>
# (a whole number above 0, default 60). A CARGO_TARGET_DIR, relative to the
# caller, gets one subdirectory per checkout. CARGO_PROFILE_* and rustflags from
# the caller are not used. The trace and the pictures go to a temporary
# directory below TMPDIR (without it, below the target directory); each file the
# emulator writes is limited to 32 MiB.
#
# Exit status: 0 no differing pixel; 1 a differing pixel, a fault in what the
# driver sends, ERR, PANIC or HARDFAULT, a timeout, too much output, or a build
# or QEMU failure; 2 a tool is missing, QEMU is older than 6.0, or wrong usage.
# 129, 130 or 143 if stopped by SIGHUP, SIGINT or SIGTERM.
#
# Needs: cargo, the Rust target thumbv8m.main-none-eabi, qemu-system-arm 6.0 or
# later, timeout, python3 3.11 or later.
set -euo pipefail

here=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd -P)
target=thumbv8m.main-none-eabi

fail() {
    echo "check.sh: $*" >&2
    exit 1
}

missing() {
    echo "check.sh: $* not found" >&2
    exit 2
}

if [ "$#" -ne 0 ]; then
    echo "usage: check.sh" >&2
    exit 2
fi

qemu=${QEMU:-qemu-system-arm}
qemu_timeout=${QEMU_TIMEOUT:-60}
# Bytes; `ulimit -f` below counts KiB. A good trace is about 7 MB.
size_limit=$((32 * 1024 * 1024))

# 0 would switch the limit off.
if ! [[ $qemu_timeout =~ ^0*[1-9][0-9]*$ ]]; then
    echo "check.sh: QEMU_TIMEOUT must be a whole number of seconds above 0" >&2
    exit 2
fi
for tool in cargo rustc timeout cksum python3 "$qemu"; do
    command -v "$tool" >/dev/null || missing "$tool"
done
python3 -I -c 'import tomllib' 2>/dev/null || missing "python3 3.11 or later (tomllib)"
# QEMU is started in another directory.
qemu=$(command -v "$qemu")
case $qemu in /*) ;; *) qemu=$PWD/$qemu ;; esac

# As in ../qemu-frdm-firmware/check.sh: before 6.0, QEMU does not take the
# firmware's accesses to the DWT registers. An unreadable version is left to the
# run.
qemu_version=$(timeout -k 5 5 "$qemu" --version 2>/dev/null </dev/null) || qemu_version=
if [[ $qemu_version =~ ^QEMU\ emulator\ version\ (([0-9]+)\.[0-9.]+) ]] &&
    [ "${BASH_REMATCH[2]}" -lt 6 ]; then
    echo "check.sh: $qemu is QEMU ${BASH_REMATCH[1]}, 6.0 or later is needed" >&2
    exit 2
fi

# In a shared target directory, another checkout could replace the ELF or
# camera-ref before it is run. So each checkout gets its own directory there.
target_dir=$here/target
if [ -n "${CARGO_TARGET_DIR:-}" ]; then
    case $CARGO_TARGET_DIR in /*) ;; *) CARGO_TARGET_DIR=$PWD/$CARGO_TARGET_DIR ;; esac
    checkout=$(printf %s "$here" | cksum)
    target_dir=$CARGO_TARGET_DIR/qemu-frdm-shield-pixels-${checkout%% *}
fi
# Newer cargo can keep intermediate files elsewhere, shared between checkouts.
export CARGO_BUILD_BUILD_DIR=$target_dir
# The caller's profile settings must not change what is built.
for var in "${!CARGO_PROFILE_@}"; do unset "$var"; done
export CARGO_INCREMENTAL=0

scratch=${TMPDIR:-$target_dir}
case $scratch in /*) ;; *) scratch=$PWD/$scratch ;; esac

tmp=
# Stops the emulator, if it still runs, and removes the temporary files.
# shellcheck disable=SC2317,SC2329 # called by the EXIT trap
cleanup() {
    local pid
    for pid in $(jobs -p); do
        kill "$pid" 2>/dev/null || true
    done
    wait
    [ -z "$tmp" ] || rm -rf "$tmp"
}
trap cleanup EXIT
# A signal must end the run with a failure, also while a child handles it.
trap 'exit 129' HUP
trap 'exit 130' INT
trap 'exit 143' TERM

# Cargo reads .cargo/config.toml, and rustup the toolchain, from here.
cd "$here"
libdir=$(rustc --print target-libdir --target "$target") || fail "rustc failed"
compgen -G "$libdir/libcore-*.rlib" >/dev/null ||
    missing "Rust target $target (rustup target add $target)"
host=$(rustc -vV | sed -n 's/^host: //p')
[ -n "$host" ] || fail "rustc does not name its host"

# The build gets the rustflags of .cargo/config.toml and no others:
# CARGO_ENCODED_RUSTFLAGS replaces every other variable and config file.
rustflags=$(python3 -I -c '
import sys, tomllib
with open(".cargo/config.toml", "rb") as file:
    flags = tomllib.load(file)["target"][sys.argv[1]]["rustflags"]
print("\x1f".join(flags), end="")
' "$target") || fail "cannot read the rustflags of .cargo/config.toml"

echo "== build the firmware with the recorder (release, $target)"
CARGO_ENCODED_RUSTFLAGS=$rustflags cargo build --quiet --release --locked \
    --target "$target" --target-dir "$target_dir" || fail "build failed"
elf=$target_dir/$target/release/frdm-shield-pixels

echo "== build and run camera-ref (host)"
# From hardware/, so that this crate's .cargo/config.toml does not apply.
(cd .. && CARGO_ENCODED_RUSTFLAGS='' cargo build --quiet --release --locked \
    --manifest-path camera-check/render/Cargo.toml \
    --target "$host" --target-dir "$target_dir") || fail "build of camera-ref failed"
mkdir -p "$scratch"
tmp=$(mktemp -d "$scratch/frdm-shield-pixels.XXXXXX")
mkdir "$tmp/host" "$tmp/run"
"$target_dir/$host/release/camera-ref" --screen frdm-mcxa153 --out "$tmp/host" >"$tmp/camera-ref.log" || {
    cat "$tmp/camera-ref.log"
    fail "camera-ref failed"
}

echo "== QEMU mps2-an505, cortex-m33, FPU and DSP off"
log=$tmp/log
trace=$tmp/run/trace.bin
rc=0
# In the background, so that a signal interrupts `wait` and cleanup stops it.
# ulimit: a firmware that prints or draws without end would otherwise fill the
# disk. With SIGXFSZ ignored, writes past the limit fail instead of dumping core.
(
    trap '' XFSZ
    ulimit -f $((size_limit / 1024))
    cd "$tmp/run"
    exec timeout -k 5 "$qemu_timeout" "$qemu" -machine mps2-an505 -cpu cortex-m33 \
        -global iotkit.CPU0_FPU=off -global iotkit.CPU0_DSP=off \
        -nographic -semihosting-config enable=on,target=native \
        -kernel "$elf" </dev/null >"$log" 2>&1
) &
wait "$!" || rc=$?
for file in "$log" "$trace"; do
    if [ -f "$file" ] && [ "$(wc -c <"$file")" -ge "$size_limit" ]; then
        head -c 2000 "$log"
        fail "the emulator wrote 32 MiB or more (${file##*/})"
    fi
done
cat "$log"
case $rc in
0) ;;
124 | 137) fail "QEMU timed out after $qemu_timeout s" ;;
*) fail "QEMU failed (exit $rc)" ;;
esac

# After a failed run, the panel would show the picture before it.
if grep -aE 'ERR |PANIC|HARDFAULT' "$log" >/dev/null; then
    fail "the firmware reports a fault, see its output above"
fi
for line in 'READY frdm-mcxa153' '# commands done'; do
    grep -aqxF "$line" "$log" || fail "no '$line' line: the run did not finish"
done
for name in line bar pie; do
    grep -aq "^RUN scn=$name " "$log" || fail "the firmware did not run scn=$name"
done
[ -s "$trace" ] || fail "the emulator wrote no trace"

echo "== panel, compared with camera-ref --screen frdm-mcxa153"
python3 -I "$here/panel.py" "$trace" "$tmp/host" ||
    fail "what the driver sends does not give the host picture"
echo "== boot, line, bar and pie match the host picture (emulator, not a board)"
