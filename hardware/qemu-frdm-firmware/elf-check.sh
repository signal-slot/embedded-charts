#!/usr/bin/env bash
# Checks that the FRDM-MCXA153 firmware ELF, the image a person flashes, can
# start: the vector table is at address 0, the initial stack pointer is in the
# 24 KiB RAM and the reset vector is a Thumb address inside .text.
#
# Usage: elf-check.sh [ELF]
#   Without an argument it builds the firmware in ../frdm-mcxa153 and checks it.
#   The build does not use CARGO_PROFILE_* or rustflags variables of the caller.
# Exit codes: 0 pass, 1 a check or the build failed, 2 a tool or file is missing.
set -euo pipefail
export LC_ALL=C

missing() { echo "elf-check: $*" >&2; exit 2; }

[ $# -le 1 ] || missing "usage: elf-check.sh [ELF]"
command -v readelf >/dev/null || missing "readelf (binutils) not found"

if [ $# -eq 1 ]; then
    elf=$1
else
    command -v cargo >/dev/null || missing "cargo not found"
    crate=$(cd "$(dirname "${BASH_SOURCE[0]}")/../frdm-mcxa153" && pwd) ||
        missing "hardware/frdm-mcxa153 not found"
    # Build from inside the crate: its .cargo/config.toml only applies there.
    # --target-dir keeps a CARGO_TARGET_DIR from the environment from leaving
    # an older ELF at the path checked below.
    # Without these, the caller's settings would change what is built.
    (
        cd "$crate"
        for var in "${!CARGO_PROFILE_@}"; do unset "$var"; done
        unset RUSTFLAGS CARGO_ENCODED_RUSTFLAGS CARGO_TARGET_THUMBV8M_MAIN_NONE_EABI_RUSTFLAGS
        export CARGO_INCREMENTAL=0
        cargo build --release --locked --target-dir target
    ) || {
        echo "elf-check: FAIL: the firmware build failed" >&2
        exit 1
    }
    elf=$crate/target/thumbv8m.main-none-eabi/release/frdm-mcxa153-measure
fi
if [ ! -f "$elf" ] || [ ! -r "$elf" ]; then missing "no readable file: $elf"; fi

failed=0
fail() { echo "elf-check: FAIL: $*" >&2; failed=1; }

echo "elf-check: $elf"
sections=$(readelf -S -W "$elf") || { fail "readelf cannot read the file"; exit 1; }

# Prints "address size" (hex, no prefix) of a section, nothing if it is absent.
section() {
    sed -n 's/^ *\[ *[0-9]*\] *//p' <<<"$sections" |
        awk -v name="$1" '$1 == name { print $3, $5 }'
}

read -r table_addr table_size < <(section .vector_table) || true
read -r text_addr text_size < <(section .text) || true

[ -n "${table_addr:-}" ] || { fail "no .vector_table section"; exit 1; }
# Section names come from the file and may contain spaces, which shifts the
# fields, and bash runs command substitutions found in arithmetic: use only
# plain hex numbers.
hex() { [[ $1 =~ ^[0-9a-f]+$ ]]; }
if ! hex "$table_addr" || ! hex "${table_size:-}"; then
    fail "malformed .vector_table section header"
    exit 1
fi
if [ -n "${text_addr:-}" ]; then
    if ! hex "$text_addr" || ! hex "${text_size:-}"; then
        fail "malformed .text section header"
        exit 1
    fi
fi
printf '  .vector_table: address 0x%08x, size 0x%x\n' "0x$table_addr" "0x$table_size"
((16#$table_addr == 0)) || fail ".vector_table is not at address 0x00000000"
((16#$table_size > 0)) || { fail ".vector_table is empty"; exit 1; }
((16#$table_size >= 8)) || { fail ".vector_table is too small for two words"; exit 1; }

# The first line of the hex dump holds the bytes in file order, in groups of 4.
read -r _ word0 word1 _ < <(readelf -x .vector_table "$elf" | grep '^ *0x') || true
[[ ${word0:-} =~ ^[0-9a-f]{8}$ && ${word1:-} =~ ^[0-9a-f]{8}$ ]] ||
    { fail "cannot read the first two words of .vector_table"; exit 1; }
# Little-endian: reverse the bytes of a group to get the word.
le() { echo $((16#${1:6:2}${1:4:2}${1:2:2}${1:0:2})); }
sp=$(le "$word0")
reset=$(le "$word1")

printf '  initial stack pointer: 0x%08x\n' "$sp"
((sp > 0x20000000 && sp <= 0x20006000)) ||
    fail "the stack pointer is outside RAM (above 0x20000000, at most 0x20006000)"
((sp % 8 == 0)) || fail "the stack pointer is not 8-byte aligned"

printf '  reset vector: 0x%08x\n' "$reset"
((reset & 1)) || fail "the reset vector has no Thumb bit (bit 0)"
if [ -n "${text_addr:-}" ]; then
    start=$((16#$text_addr))
    end=$((start + 16#$text_size))
    printf '  .text: 0x%08x up to 0x%08x\n' "$start" "$end"
    target=$((reset & ~1))
    ((target >= start && target < end)) || fail "the reset vector is outside .text"
else
    fail "no .text section"
fi

[ "$failed" -eq 0 ] || exit 1
echo "elf-check: PASS"
