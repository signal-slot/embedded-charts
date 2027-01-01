#!/usr/bin/env bash
# Shows that check.sh fails when it should. It copies what the check is built
# from to a scratch directory (below TMPDIR, or without it below target/), plants
# one fault at a time in the shield driver there and runs the copy's check.sh.
# Then it runs check.sh with stand-ins for QEMU, other callers' settings and
# signals. The repository's files are not changed. The cases run in three lanes at
# the same time, each with its own copy and build directory; their output is
# printed at the end.
# Needs what check.sh needs, and tar. Exit status: 0 all cases behave, 1 one does
# not, 2 a tool is missing; 129, 130 or 143 if stopped by a signal.
set -euo pipefail

here=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd -P)
root=$(cd "$here/../.." && pwd -P)
command -v tar >/dev/null || { echo "check-selftest.sh: tar not found" >&2; exit 2; }

scratch=${TMPDIR:-$here/target}
mkdir -p "$scratch"
tmp=$(mktemp -d "$(cd "$scratch" && pwd -P)/frdm-shield-selftest.XXXXXX")
# Each lane is a process group of its own (set -m), so that no build or emulator
# outlives a stopped self-test.
set -m
# shellcheck disable=SC2317,SC2329 # called by the EXIT trap
cleanup() {
    local pid
    for pid in $(jobs -p); do
        kill -TERM -- "-$pid" 2>/dev/null || true
    done
    wait
    rm -rf "$tmp"
}
trap cleanup EXIT
trap 'exit 129' HUP
trap 'exit 130' INT
trap 'exit 143' TERM

# prepare LANE: a scratch copy for this lane; the unchanged copy must pass.
prepare() {
    local name rc=0
    tmp=$tmp/$1
    tree=$tmp/tree
    mkdir -p "$tree"
    # All builds go to the scratch directory too.
    export CARGO_TARGET_DIR=$tmp/target
    tar -C "$root" --exclude=target -cf - Cargo.toml src tests benches examples \
        hardware/chart-bench hardware/frdm-shield hardware/frdm-mcxa153 \
        hardware/camera-check/render hardware/qemu-frdm-shield-pixels |
        tar -C "$tree" -xf -
    check=$tree/hardware/qemu-frdm-shield-pixels/check.sh
    driver=$tree/hardware/frdm-mcxa153/src/shield

    "$check" >"$tmp/out" 2>&1 || rc=$?
    if [ "$rc" -ne 0 ]; then
        cat "$tmp/out"
        echo "check-selftest.sh: check.sh itself fails (exit $rc)" >&2
        exit "$rc"
    fi
    for name in boot line bar pie; do
        grep -qxF "$name: 0 differing pixels of 76800" "$tmp/out" || {
            cat "$tmp/out"
            echo "check-selftest.sh: no result for $name" >&2
            exit 1
        }
    done
    echo "ok   unchanged copy: 0 differing pixels"
}

failed=0

# expect STATUS REGEX NAME COMMAND...: COMMAND must exit with STATUS and print a
# line that matches REGEX.
expect() {
    local want=$1 text=$2 name=$3 rc=0
    shift 3
    "$@" >"$tmp/out" 2>&1 || rc=$?
    if [ "$rc" -eq "$want" ] && grep -qE -- "$text" "$tmp/out"; then
        echo "ok   $name: $(grep -E -m 1 -- "$text" "$tmp/out")"
    else
        echo "FAIL $name: exit $rc, wanted $want and '$text'"
        tail -n 20 "$tmp/out"
        failed=1
        return 1
    fi
}

# edited FILE SED-SCRIPT: changes FILE, and stops if nothing changes.
edited() {
    cp "$1" "$tmp/saved"
    sed "$2" "$tmp/saved" >"$1"
    if cmp -s "$1" "$tmp/saved"; then
        echo "check-selftest.sh: '$2' changes nothing in ${1#"$tree/"}" >&2
        exit 1
    fi
}

# fault NAME FILE REGEX SED-SCRIPT: a changed driver must be noticed.
fault() {
    edited "$driver/$2" "$4"
    expect 1 "$3" "fault: $1" "$check" || true
    cp "$tmp/saved" "$driver/$2"
}

# build_stop: as fault, for a driver that must not build.
build_stop() {
    edited "$driver/$2" "$4"
    expect 1 "$3" "build stops: $1" "$check" || true
    cp "$tmp/saved" "$driver/$2"
}

differ='[1-9][0-9]* differing pixels'

picture_faults() {
    prepare picture
    fault "chart 1 pixel to the right" st7789.rs "^line: $differ" \
        '/fn fill_contiguous/,/^    }/s/self\.start(&clip);/self.start(\&Rectangle::new(clip.top_left + embedded_graphics::geometry::Point::new(1, 0), clip.size));/'
    fault "colour bytes swapped" st7789.rs "^boot: $differ" \
        's/c\.into_storage()\.to_be_bytes()/c.into_storage().to_le_bytes()/'
    fault "MADCTL 60, turned by 180 degrees" st7789.rs "^boot: $differ" \
        's/^pub const MADCTL: u8 = 0xA0;/pub const MADCTL: u8 = 0x60;/'
    fault "MADCTL 20, mirrored" st7789.rs "^boot: $differ" \
        's/^pub const MADCTL: u8 = 0xA0;/pub const MADCTL: u8 = 0x20;/'
    fault "red and blue swapped (BGR)" st7789.rs "^boot: $differ" \
        's/^pub const BGR: bool = false;/pub const BGR: bool = true;/'
    fault "inversion on" st7789.rs "^boot: 76800 differing pixels" \
        's/^pub const INVERT: bool = false;/pub const INVERT: bool = true;/'
    fault "label strip not cleared" st7789.rs "^line: $differ" \
        '/fn fill_solid/,/^    }/s/if !clip\.is_zero_sized() {/if !clip.is_zero_sized() \&\& clip.size.height != 16 {/'
}

bus_faults() {
    prepare bus
    fault "window 1 column too wide" st7789.rs "^FAULT window .* is outside" \
        's/let x1 = x0 + r\.size\.width as u16 - 1;/let x1 = x0 + r.size.width as u16;/'
    fault "unknown command" st7789.rs "^FAULT unknown panel command 14" \
        's/^const NORON: u8 = 0x13;/const NORON: u8 = 0x14;/'
    fault "18-bit colour" st7789.rs "^FAULT pixels sent with COLMOD 66" \
        's/^const COLMOD_RGB565: u8 = 0x55;/const COLMOD_RGB565: u8 = 0x66;/'
    fault "panel not cleared before it is switched on" st7789.rs \
        "^FAULT 76800 pixels were not black" '/^        d\.fill(&all, /d'
    fault "display not switched on" st7789.rs "^FAULT the display is not switched on" \
        '/^        d\.command(DISPON, /d'
    fault "no wait before D/CX changes" st7789.rs "^FAULT chip select or D/CX changed" \
        '/fn command/,/^    }/s/^        b\.flush();$//'
    fault "no wait for room in the FIFO" mcu.rs "^FAULT a byte was written to a full" \
        '/while rd(FSR) & FSR_TXCOUNT >= self\.fifo {}/d'
    fault "chip select the wrong way round" mcu.rs "^FAULT a byte was sent with chip select high" \
        's/set(CS, false);/set(CS, true);/'
}

# The build stops if the register access is not as build.rs expects it.
# shellcheck disable=SC2016 # $a is sed's.
build_stops() {
    build_stop "changed access in wr" mcu.rs "expected .unsafe { write_volatile.* exactly once, found it 0" \
        's/unsafe { write_volatile(addr as \*mut u32, v) }/unsafe { (addr as *mut u32).write_volatile(v) }/'
    build_stop "access twice" mcu.rs "expected .unsafe { read_volatile.* exactly once, found it 2" \
        '$a fn again(addr: u32) -> u32 {\n    unsafe { read_volatile(addr as *const u32) }\n}'
    build_stop "access outside wr and rd" mcu.rs "unsafe code outside" \
        '$a fn other() {\n    unsafe { write_volatile(0x4010_4044 as *mut u32, 1) }\n}'
}

# stub NAME LINE...: a stand-in for QEMU that runs the LINEs. Asked for its
# version, it gives none.
stub() {
    local name=$1
    shift
    # shellcheck disable=SC2016 # "$1" is for the stub to expand.
    printf '%s\n' '#!/bin/sh' '[ "$1" = --version ] && exit 0' "$@" >"$tmp/$name"
    chmod +x "$tmp/$name"
}

# build NAME [VARIABLE=VALUE...]: runs check.sh from $tmp with a relative
# CARGO_TARGET_DIR.
build() {
    local name=$1
    shift
    expect 1 "QEMU failed \(exit 1\)" "build: $name" env -C "$tmp" CARGO_TARGET_DIR=target \
        KEEP="$tmp/$name" QEMU="$tmp/qemu-keeps" "$@" "$check" || true
}

conditions() {
    stub qemu-silent 'exit 0'
    stub qemu-fails 'exit 1'
    stub qemu-hangs 'exec sleep 30'
    stub qemu-floods 'exec yes'
    stub qemu-long-trace 'exec cat /dev/zero >trace.bin'
    # The real one, then a cut trace.
    # shellcheck disable=SC2016 # For the stub to expand.
    stub qemu-cuts '"$REAL_QEMU" "$@" || exit' 'head -c 2000000 trace.bin >cut && mv cut trace.bin'
    printf '#!/bin/sh\necho "QEMU emulator version 5.2.0"\n' >"$tmp/qemu-old"
    chmod +x "$tmp/qemu-old"

    expect 1 "the run did not finish" "no output" env QEMU="$tmp/qemu-silent" "$check" || true
    expect 1 "QEMU failed \(exit 1\)" "QEMU failure" env QEMU="$tmp/qemu-fails" "$check" || true
    expect 1 "QEMU timed out" "timeout" env QEMU="$tmp/qemu-hangs" QEMU_TIMEOUT=1 "$check" || true
    expect 1 "wrote 32 MiB or more \(log\)" "endless output" env QEMU="$tmp/qemu-floods" "$check" || true
    expect 1 "wrote 32 MiB or more \(trace.bin\)" "endless trace" \
        env QEMU="$tmp/qemu-long-trace" "$check" || true
    expect 1 "^FAULT the trace is cut" "cut trace" \
        env REAL_QEMU="$(command -v "${QEMU:-qemu-system-arm}")" QEMU="$tmp/qemu-cuts" "$check" || true
    expect 2 "/nonexistent not found" "missing QEMU" env QEMU=/nonexistent "$check" || true
    expect 2 "is QEMU 5.2.0, 6.0 or later is needed" "too old QEMU" \
        env QEMU="$tmp/qemu-old" "$check" || true
    for value in 0 abc 1.5; do
        expect 2 "QEMU_TIMEOUT must be" "QEMU_TIMEOUT=$value" \
            env QEMU_TIMEOUT="$value" "$check" || true
    done
    expect 2 "^usage: " "an argument" "$check" --help || true

    # The build: a stand-in for QEMU keeps the path and a copy of the ELF.
    # shellcheck disable=SC2016 # For the stub to expand.
    stub qemu-keeps 'for arg; do elf=$arg; done' 'echo "$elf" >"$KEEP.path"' \
        'cp "$elf" "$KEEP.elf"' 'exit 1'
    build plain
    expect 0 "^$tmp/target/qemu-frdm-shield-pixels-[0-9]+/" "a relative CARGO_TARGET_DIR is the caller's" \
        cat "$tmp/plain.path" || true
    mkdir "$tree/.cargo"
    printf '[build]\nrustflags = ["--no-such-flag"]\n[target.thumbv8m.main-none-eabi]\nrustflags = ["-C", "opt-level=3"]\n' \
        >"$tree/.cargo/config.toml"
    build caller CARGO_PROFILE_RELEASE_OPT_LEVEL=3 CARGO_INCREMENTAL=1 RUSTFLAGS=--no-such-flag
    rm -r "$tree/.cargo"
    expect 0 "identical" "same ELF with the caller's profile and rustflags" \
        diff -s "$tmp/plain.elf" "$tmp/caller.elf" || true

    # Signals during the emulator run: the exit status, no emulator left and no
    # temporary file left. SIGINT goes to the process group, as from Ctrl-C.
    # shellcheck disable=SC2016 # For the stub to expand.
    stub qemu-signalled 'echo $$ >"$STUB_PID.new"' 'mv "$STUB_PID.new" "$STUB_PID"' 'exec sleep 30'
    cat >"$tmp/signal.py" <<'PY'
import os, signal, subprocess, sys, time

name, want, check, pid_file, scratch = sys.argv[1:]
number = getattr(signal, name)
# A caller that ignores SIGINT would keep the script from trapping it.
process = subprocess.Popen(
    [check], start_new_session=True, stdout=subprocess.DEVNULL,
    preexec_fn=lambda: signal.signal(signal.SIGINT, signal.SIG_DFL),
)
try:
    end = time.monotonic() + 300
    while not os.path.exists(pid_file):
        if process.poll() is not None or time.monotonic() > end:
            sys.exit(f"the emulator did not start (exit {process.poll()})")
        time.sleep(0.05)
    with open(pid_file) as file:
        emulator = int(file.read())
    if number == signal.SIGINT:
        os.killpg(process.pid, number)
    else:
        process.send_signal(number)
    status = process.wait(timeout=15)
    if status != int(want):
        sys.exit(f"exit {status}, wanted {want}")
    try:
        os.kill(emulator, 0)
        sys.exit("the emulator still runs")
    except ProcessLookupError:
        pass
    if os.listdir(scratch):
        sys.exit(f"left behind: {os.listdir(scratch)}")
    print("stopped")
finally:
    try:
        os.killpg(process.pid, signal.SIGKILL)
    except ProcessLookupError:
        pass
PY
    for case in SIGHUP:129 SIGINT:130 SIGTERM:143; do
        mkdir "$tmp/${case%:*}"
        expect 0 "^stopped" "${case%:*}" env TMPDIR="$tmp/${case%:*}" \
            STUB_PID="$tmp/${case%:*}.pid" QEMU="$tmp/qemu-signalled" \
            python3 -I "$tmp/signal.py" "${case%:*}" "${case#*:}" "$check" \
            "$tmp/${case%:*}.pid" "$tmp/${case%:*}" || true
    done
}

build_and_conditions() {
    prepare conditions
    build_stops
    conditions
}

lanes=(picture_faults bus_faults build_and_conditions)
pids=()
for lane in "${lanes[@]}"; do
    (
        "$lane"
        exit "$failed"
    ) </dev/null >"$tmp/$lane.log" 2>&1 &
    pids+=("$!")
done
status=0
for i in "${!lanes[@]}"; do
    rc=0
    wait "${pids[i]}" || rc=$?
    echo "== ${lanes[i]}"
    cat "$tmp/${lanes[i]}.log"
    if [ "$rc" -eq 2 ] || { [ "$rc" -ne 0 ] && [ "$status" -eq 0 ]; }; then status=$rc; fi
done

echo "== $(cat "$tmp"/*.log | grep -c '^ok   fault: ') planted driver faults noticed"
if [ "$status" -ne 0 ]; then
    echo "== selftest failed" >&2
    exit "$status"
fi
echo "== all cases behave"
