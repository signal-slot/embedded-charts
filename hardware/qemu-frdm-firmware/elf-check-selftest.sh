#!/usr/bin/env bash
# Proves that elf-check.sh rejects a bad image: builds the firmware, then
# patches bytes or renames a section in copies of its ELF. It also shows that
# the caller's profile and rustflags variables do not change the build.
#
# Usage: elf-check-selftest.sh
# Exit codes: 0 pass, 1 the check did not behave as expected, 2 a tool or file
# is missing.
set -euo pipefail
export LC_ALL=C

here=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
check=$here/elf-check.sh
elf=$here/../frdm-mcxa153/target/thumbv8m.main-none-eabi/release/frdm-mcxa153-measure

command -v objcopy >/dev/null || {
    echo "selftest: objcopy (binutils) not found" >&2
    exit 2
}

work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT

# The unpatched firmware must pass, or the rejections below prove nothing.
bash "$check" || {
    status=$?
    echo "selftest: FAIL: elf-check.sh does not pass on the firmware" >&2
    exit "$status"
}

# The caller's settings do not change the image.
cp "$elf" "$work/clean.elf"
# same NAME VARIABLE=VALUE: the check with it builds the same image.
same() {
    local status=0
    env "$2" bash "$check" >"$work/out" 2>&1 || status=$?
    echo "--- $1: exit $status"
    if [ "$status" -ne 0 ] || ! cmp -s "$work/clean.elf" "$elf"; then
        cat "$work/out"
        echo "selftest: FAIL: $1: $2 changes the build" >&2
        exit 1
    fi
}
same "caller's profile" CARGO_PROFILE_RELEASE_OPT_LEVEL=3
same "caller's RUSTFLAGS" "RUSTFLAGS=-C opt-level=1"
same "caller's encoded rustflags" CARGO_ENCODED_RUSTFLAGS=-Copt-level=1
same "caller's target rustflags" \
    "CARGO_TARGET_THUMBV8M_MAIN_NONE_EABI_RUSTFLAGS=-C opt-level=1"

# Index and file offset of .vector_table, and the section header table offset.
read -r index offset < <(readelf -S -W "$elf" |
    sed -n 's/^ *\[ *\([0-9]*\)\] *\.vector_table  *[A-Z_]*  *[0-9a-f]*  *\([0-9a-f]*\) .*/\1 \2/p')
shoff=$(readelf -h "$elf" | awk '/Start of section headers:/ { print $5 }')
shentsize=$(readelf -h "$elf" | awk '/Size of section headers:/ { print $5 }')
# Only plain numbers may reach the arithmetic below.
[[ $index =~ ^[0-9]+$ && $offset =~ ^[0-9a-f]+$ && $shoff =~ ^[0-9]+$ &&
    $shentsize =~ ^[0-9]+$ ]] || {
    echo "selftest: FAIL: cannot read the section headers of $elf" >&2
    exit 1
}
offset=$((16#$offset))

# patch FILE OFFSET WORD: writes a 32-bit little-endian word.
patch() {
    local bytes
    printf -v bytes '\\x%02x\\x%02x\\x%02x\\x%02x' \
        $(($3 & 255)) $(($3 >> 8 & 255)) $(($3 >> 16 & 255)) $(($3 >> 24 & 255))
    printf '%b' "$bytes" | dd of="$1" bs=1 seek="$2" conv=notrunc status=none
}

failed=0

# expect STATUS MESSAGE NAME FILE: runs the check on FILE.
expect() {
    local status=0 output
    output=$(bash "$check" "$4" 2>&1) || status=$?
    echo "--- $3: exit $status"
    printf '%s\n' "$output"
    if [ "$status" -ne "$1" ] || ! grep -qF -- "$2" <<<"$output"; then
        echo "selftest: FAIL: $3: expected exit $1 and \"$2\"" >&2
        failed=1
    fi
}

# reject NAME MESSAGE OFFSET WORD: patches a copy, which must be rejected.
reject() {
    cp "$elf" "$work/bad.elf"
    patch "$work/bad.elf" "$3" "$4"
    expect 1 "$2" "$1" "$work/bad.elf"
}

reject "stack pointer outside RAM" "the stack pointer is outside RAM" \
    "$offset" $((0x20006008))
reject "reset vector without the Thumb bit" "has no Thumb bit" \
    $((offset + 4)) $((0x44))
# sh_addr is the fourth word of a section header.
reject "vector table at another address" "is not at address 0x00000000" \
    $((shoff + index * shentsize + 12)) $((0x100))
reject "misaligned stack pointer" "is not 8-byte aligned" \
    "$offset" $((0x20005ffc))
reject "reset vector outside .text" "is outside .text" \
    $((offset + 4)) $((0x20000001))
# A section name whose spaces put a command where the address of .text is read.
# It must be rejected without running the command, which would create a file.
# shellcheck disable=SC2016 # the command is meant to stay unexpanded
objcopy -I elf32-little -O elf32-little \
    --rename-section '.text=.text X 0+BASH_VERSINFO[$(>injected)] 0 4' \
    "$elf" "$work/name.elf"
cd "$work"
expect 1 "malformed .text section header" "command in a section name" name.elf
if [ -e injected ]; then
    echo "selftest: FAIL: a command in a section name was run" >&2
    failed=1
fi
expect 2 "no readable file" "missing ELF" "$work/absent.elf"

[ "$failed" -eq 0 ] || exit 1
echo "selftest: PASS"
