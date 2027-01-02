#!/usr/bin/env bash
# Shows that real-elf-check.sh fails when it should. It runs the check once on a
# freshly built image, compares edited copies of that log and of expected.txt,
# and runs the check on changed copies of the image. It also builds in scratch
# copies of the checkout, and stops the check with signals.
#
# Usage: real-elf-check-selftest.sh
#
# A pass is not an on-board result: the emulated machine has 32 KiB of RAM
# instead of 24, writable flash and no cycle counter.
#
# Needs what real-elf-check.sh needs. Exit status: 0 all cases behave, 1 one
# does not, 2 a tool is missing.
set -euo pipefail

here=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd -P)
crate=$here/../frdm-mcxa153
check=$here/real-elf-check.sh
exp=$here/expected.txt
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
trap 'exit 129' HUP
trap 'exit 130' INT
trap 'exit 143' TERM

echo "== real run"
rc=0
LOG=$tmp/log "$check" >"$tmp/out" 2>&1 || rc=$?
if [ "$rc" -ne 0 ]; then
    cat "$tmp/out"
    echo "real-elf-check-selftest.sh: real-elf-check.sh itself fails (exit $rc)" >&2
    exit "$rc"
fi

# The image that run built, where real-elf-check.sh puts it.
target_dir=$crate/target
if [ -n "${CARGO_TARGET_DIR:-}" ]; then
    case $CARGO_TARGET_DIR in /*) target_dir=$CARGO_TARGET_DIR ;; *) target_dir=$PWD/$CARGO_TARGET_DIR ;; esac
    checkout=$(printf %s "$here" | cksum)
    target_dir=$target_dir/qemu-frdm-real-${checkout%% *}
fi
cp "$target_dir/thumbv8m.main-none-eabi/release/frdm-mcxa153-measure" "$tmp/elf"

failed=0

# expect STATUS TEXT NAME COMMAND...: COMMAND must exit with STATUS and print
# TEXT.
expect() {
    local want=$1 text=$2 name=$3 rc=0
    shift 3
    "$@" >"$tmp/out" 2>&1 || rc=$?
    if [ "$rc" -eq "$want" ] && grep -qF -- "$text" "$tmp/out"; then
        echo "ok   $name"
    else
        echo "FAIL $name: exit $rc, wanted $want and '$text'"
        tail -n 20 "$tmp/out"
        failed=1
    fi
}

# edited FILE SED-SCRIPT OUTPUT: a changed copy; the script must change it.
edited() {
    sed "$2" "$1" >"$3"
    if cmp -s "$1" "$3"; then
        echo "real-elf-check-selftest.sh: '$2' changes nothing in $1" >&2
        exit 1
    fi
}

expect 0 "all 10 variants match" "saved log, kernels" "$check" --compare "$tmp/log"
expect 0 "3 match, 0 bad" "saved log, charts" "$check" --compare "$tmp/log"
expect 0 "all 10 variants match" "image passed in" "$check" "$tmp/elf"

# Any other value than the one in the file.
edited "$exp" '/^k_sin sin on /s/ [0-9a-f]\{8\} / 00000000 /' "$tmp/exp"
expect 1 "DIFF k_sin sin=on: run i=0" "edited expected fnv" \
    "$check" --compare "$tmp/log" "$tmp/exp"

edited "$exp" '/^k_rect rect off /s/[0-9]*$/1/' "$tmp/exp"
expect 1 "DIFF k_rect rect=off: run i=0" "edited expected lit" \
    "$check" --compare "$tmp/log" "$tmp/exp"

edited "$tmp/log" '/^RUN scn=k_cos .*cos=on .* i=7 /d' "$tmp/bad"
expect 1 "DIFF k_cos cos=on: missing run" "one missing run" "$check" --compare "$tmp/bad"

edited "$tmp/log" '/^RUN scn=k_rect .*rect=on /d' "$tmp/bad"
expect 1 "DIFF k_rect rect=on: missing run" "missing variant" "$check" --compare "$tmp/bad"

edited "$tmp/log" '/^RUN scn=k_line .* i=3 /p' "$tmp/bad"
expect 1 "DIFF extra run" "repeated run" "$check" --compare "$tmp/bad"

edited "$tmp/log" '/^RUN board=.* name=bar6 /d' "$tmp/bad"
expect 1 "MISSING bar6" "missing chart" "$check" --compare "$tmp/bad"

edited "$tmp/log" '/^RUN board=.* name=line32 /s/ fnv=[0-9a-f]*/ fnv=00000000/' "$tmp/bad"
expect 1 "DIFF line32" "changed chart" "$check" --compare "$tmp/bad"

edited "$tmp/log" "\$a PANIC" "$tmp/bad"
expect 1 "DIFF the log has: PANIC" "PANIC in the log" "$check" --compare "$tmp/bad"

edited "$tmp/log" '/^# commands done$/d' "$tmp/bad"
expect 1 "did not finish" "unfinished log" "$check" --compare "$tmp/bad"

# A copy of the image whose reset vector is its NMI vector, the default
# handler's endless loop: it starts, but never reaches the firmware.
python3 -I - "$tmp/elf" "$tmp/broken.elf" <<'EOF'
import struct
import sys

image = bytearray(open(sys.argv[1], "rb").read())
phoff = struct.unpack_from("<I", image, 28)[0]
phentsize, phnum = struct.unpack_from("<HH", image, 42)
for n in range(phnum):
    kind, offset, _, paddr, filesz = struct.unpack_from("<5I", image, phoff + n * phentsize)
    if kind == 1 and paddr == 0 and filesz >= 12:
        reset, nmi = image[offset + 4:offset + 8], image[offset + 8:offset + 12]
        if reset == nmi:
            sys.exit("the reset vector already is the NMI vector")
        image[offset + 4:offset + 8] = nmi
        break
else:
    sys.exit("no loaded segment with the vector table")
open(sys.argv[2], "wb").write(image)
EOF
expect 1 "no READY within 5 s" "broken image: never READY" \
    env QEMU_TIMEOUT=5 "$check" "$tmp/broken.elf"

head -c 4096 /dev/zero >"$tmp/zeros"
expect 1 "is not an ELF file" "not an ELF" "$check" "$tmp/zeros"
expect 1 "no such file" "no image" "$check" "$tmp/no-such-image"

printf '#!/bin/sh\nexit 1\n' >"$tmp/qemu-fails"
chmod +x "$tmp/qemu-fails"
expect 1 "the emulator session failed" "QEMU failure" \
    env QEMU="$tmp/qemu-fails" "$check" "$tmp/elf"
expect 2 "no-such-qemu not found" "missing tool" env QEMU=no-such-qemu "$check" "$tmp/elf"

printf '#!/bin/sh\necho "QEMU emulator version 5.2.0"\n' >"$tmp/qemu-old"
chmod +x "$tmp/qemu-old"
expect 2 "is QEMU 5.2.0, 6.0 or later is needed" "too old QEMU" \
    env QEMU="$tmp/qemu-old" "$check" "$tmp/elf"
for value in 0 nan inf abc 1.5; do
    expect 2 "QEMU_TIMEOUT must be" "QEMU_TIMEOUT=$value" \
        env QEMU_TIMEOUT="$value" "$check" "$tmp/elf"
done

# Signals during the emulator run, with a stand-in that never answers: the exit
# status, no emulator and no temporary file left. SIGINT goes to the process
# group, as from Ctrl-C; the others to the script alone.
# shellcheck disable=SC2016 # For the stand-in to expand.
printf '%s\n' '#!/bin/sh' '[ "$1" = --version ] && exit 0' \
    'echo $$ >"$STUB_PID.new"' 'mv "$STUB_PID.new" "$STUB_PID"' 'exec sleep 60' \
    >"$tmp/qemu-signalled"
chmod +x "$tmp/qemu-signalled"
cat >"$tmp/signal.py" <<'EOF'
import os, signal, subprocess, sys, time

name, want, check, elf, pid_file, scratch = sys.argv[1:]
number = getattr(signal, name)
# A caller that ignores SIGINT would keep the script from trapping it.
process = subprocess.Popen(
    [check, elf], start_new_session=True, stdout=subprocess.DEVNULL,
    preexec_fn=lambda: signal.signal(signal.SIGINT, signal.SIG_DFL),
)
try:
    end = time.monotonic() + 60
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
    status = process.wait(timeout=10)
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
EOF
for case in SIGHUP:129 SIGINT:130 SIGTERM:143; do
    name=${case%:*}
    mkdir "$tmp/$name"
    expect 0 "stopped" "$name stops the run" env TMPDIR="$tmp/$name" \
        STUB_PID="$tmp/$name.pid" QEMU="$tmp/qemu-signalled" QEMU_TIMEOUT=30 \
        python3 -I "$tmp/signal.py" "$name" "${case#*:}" "$check" "$tmp/elf" \
        "$tmp/$name.pid" "$tmp/$name"
done

# Scratch copies of what the check builds from.
root=$(cd "$here/../.." && pwd)
for tree in one two; do
    mkdir "$tmp/$tree"
    tar -C "$root" --exclude=target -cf - Cargo.toml src tests benches examples \
        hardware/run.sh hardware/chart-bench hardware/frdm-shield \
        hardware/frdm-mcxa153 hardware/qemu-frdm-firmware | tar -C "$tmp/$tree" -xf -
done

# A stand-in for QEMU that keeps a copy of the ELF.
# shellcheck disable=SC2016 # For the stand-in to expand.
printf '%s\n' '#!/bin/sh' '[ "$1" = --version ] && exit 0' \
    'while [ "$1" != -kernel ]; do shift; done' 'cp "$2" "$KEEP"' 'exit 1' \
    >"$tmp/qemu-keeps"
chmod +x "$tmp/qemu-keeps"

# build NAME CHECKOUT [VARIABLE=VALUE...]: runs CHECKOUT's check from $tmp with
# a relative CARGO_TARGET_DIR; the image it ran is kept as $tmp/NAME.elf.
build() {
    local name=$1 script=$tmp/$2/hardware/qemu-frdm-firmware/real-elf-check.sh
    shift 2
    expect 1 "the emulator session failed" "build: $name" env -C "$tmp" \
        CARGO_TARGET_DIR=shared KEEP="$tmp/$name.elf" QEMU="$tmp/qemu-keeps" \
        "$@" "$script"
}

# shared COUNT NAME FILE: COUNT directories of the shared one hold FILE.
shared() {
    local found
    found=$(find "$tmp/shared" -path "$tmp/shared/qemu-frdm-real-*/$3" | wc -l)
    expect 0 "found $1" "$2" echo "found $found"
}

mkdir "$tmp/shared"
build one one
build two two
shared 2 "each checkout has its own ELF" \
    thumbv8m.main-none-eabi/release/frdm-mcxa153-measure
for tree in one two; do
    expect 0 "3 match, 0 bad" "host reference of checkout $tree" \
        env -C "$tmp" CARGO_TARGET_DIR=shared \
        "$tmp/$tree/hardware/qemu-frdm-firmware/real-elf-check.sh" --compare "$tmp/log"
done
shared 2 "each checkout has its own host reference" debug/examples/reference

# The caller's profile and rustflags, and a parent directory's, do not count.
build profile one CARGO_PROFILE_RELEASE_OPT_LEVEL=3 CARGO_INCREMENTAL=1
expect 0 "identical" "same ELF with CARGO_PROFILE_RELEASE_OPT_LEVEL=3" \
    diff -s "$tmp/one.elf" "$tmp/profile.elf"
mkdir "$tmp/one/.cargo"
printf '[target."thumbv8m.main-none-eabi"]\nrustflags = ["-C", "opt-level=1"]\n' \
    >"$tmp/one/.cargo/config.toml"
build parent-config one
expect 0 "identical" "same ELF with a parent cargo config" \
    diff -s "$tmp/one.elf" "$tmp/parent-config.elf"

# A client that prints without end, in place of firmware that does.
printf 'while True:\n    print("x" * 1000)\n' \
    >"$tmp/two/hardware/qemu-frdm-firmware/real-elf-client.py"
expect 1 "printed 1 MiB or more" "endless output" env LOG="$tmp/flood" \
    timeout 60 "$tmp/two/hardware/qemu-frdm-firmware/real-elf-check.sh" "$tmp/elf"
expect 0 "log of 1048576 bytes" "the log stops at 1 MiB" \
    echo "log of $(wc -c <"$tmp/flood") bytes"

if [ "$failed" -ne 0 ]; then
    echo "== selftest failed" >&2
    exit 1
fi
echo "== all cases behave"
