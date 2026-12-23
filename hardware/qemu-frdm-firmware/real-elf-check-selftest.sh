#!/usr/bin/env bash
# Shows that real-elf-check.sh fails when it should. It runs the check once on a
# freshly built image, compares edited copies of that log and of expected.txt,
# and runs the check on changed copies of the image.
#
# A pass is not an on-board result: the emulated machine has 32 KiB of RAM
# instead of 24, writable flash and no cycle counter.
#
# Needs what real-elf-check.sh needs. Exit status: 0 all cases behave, 1 one
# does not, 2 a tool is missing.
set -euo pipefail

here=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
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

# The image that run built.
target_dir=${CARGO_TARGET_DIR:-target}
case $target_dir in /*) ;; *) target_dir=$crate/$target_dir ;; esac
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

if [ "$failed" -ne 0 ]; then
    echo "== selftest failed" >&2
    exit 1
fi
echo "== all cases behave"
