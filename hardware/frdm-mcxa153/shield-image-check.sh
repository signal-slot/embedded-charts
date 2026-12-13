#!/usr/bin/env bash
# shield-image-check.sh - size and symbol check of the FRDM-MCXA153 images.
#
# Purpose (acceptance): the default measurement image must NOT contain the
# ST7789 shield driver, so it stays small enough to flash over USB/IP. The
# script builds the default image, prints its text/data/bss sizes, and fails if
# any symbol contains "shield" (frdm_mcxa153::shield, frdm_shield, st7789).
# If Cargo.toml has a `shield` feature it also builds that image, prints its
# sizes and the difference, and requires a shield symbol there, so the check
# is not vacuous. Without the feature it prints "SKIP: no shield feature yet"
# and exits 0.
#
# Output: one `IMAGE <name> text=.. data=.. bss=.. flash=..` line per image
# (flash = text + data, in bytes). Needs the thumbv8m.main-none-eabi target and
# llvm-tools (`rustup component add llvm-tools`).
set -euo pipefail

case "${1:-}" in
    -h|--help)
        sed -n '2,15p' "${BASH_SOURCE[0]}" | sed 's/^# \{0,1\}//'
        echo
        echo "Usage: $0 [-h|--help]   (no other arguments)"
        exit 0 ;;
    "") ;;
    *) echo "unknown argument: $1 (see --help)" >&2; exit 2 ;;
esac

cd "$(dirname "${BASH_SOURCE[0]}")"
TARGET=thumbv8m.main-none-eabi

find_tool() { # name... -> first of PATH or the rustup llvm-tools bin dir
    local n d
    for n in "$@"; do
        if command -v "$n" >/dev/null 2>&1; then command -v "$n"; return 0; fi
    done
    for d in "$(rustc --print sysroot)"/lib/rustlib/*/bin; do
        for n in "$@"; do
            if [ -x "$d/$n" ]; then echo "$d/$n"; return 0; fi
        done
    done
    return 1
}

find_or_install() {
    find_tool "$@" && return 0
    rustup component add llvm-tools >&2 || rustup component add llvm-tools-preview >&2 || true
    find_tool "$@" || { echo "FAIL: none of '$*' found; install llvm-tools" >&2; exit 1; }
}

SIZE=$(find_or_install llvm-size rust-size arm-none-eabi-size)
NM=$(find_or_install llvm-nm rust-nm)

# build <features> -> prints the ELF path on stdout
build() {
    local out
    out=$(cargo build --release --locked --target "$TARGET" ${1:+--features "$1"} \
        --message-format=json 2>&2) || { echo "FAIL: build ($1) failed" >&2; exit 1; }
    printf '%s\n' "$out" | grep '"executable":"' | tail -n 1 \
        | sed 's/.*"executable":"\([^"]*\)".*/\1/'
}

# sizes <elf> -> "text data bss"  (SysV-neutral: berkeley format, 1 line)
sizes() {
    "$SIZE" --format=berkeley "$1" | awk 'NR==2 {print $1, $2, $3}'
}

# shield_syms <elf> -> matching demangled symbols
shield_syms() {
    "$NM" --demangle "$1" | grep -iE 'shield|st7789' || true
}

report() { # name elf -> sets T D B
    read -r T D B <<<"$(sizes "$2")"
    echo "== $1: $2"
    "$SIZE" --format=berkeley "$2"
    echo "IMAGE $1 text=$T data=$D bss=$B flash=$((T + D))"
}

echo "== building default image"
DEF_ELF=$(build "")
[ -n "$DEF_ELF" ] || { echo "FAIL: no executable in cargo output" >&2; exit 1; }
report default "$DEF_ELF"
DT=$T DD=$D DB=$B

hits=$(shield_syms "$DEF_ELF")
if [ -n "$hits" ]; then
    echo "FAIL: the default image contains shield symbols; the shield driver must stay behind the \`shield\` feature:" >&2
    printf '%s\n' "$hits" | head -n 20 >&2
    exit 1
fi
echo "OK: default image has no shield/st7789 symbols"

if ! grep -qE '^shield[[:space:]]*=' Cargo.toml; then
    echo "SKIP: no shield feature yet"
    exit 0
fi

echo "== building shield image"
SH_ELF=$(build shield)
[ -n "$SH_ELF" ] || { echo "FAIL: no executable in cargo output" >&2; exit 1; }
report shield "$SH_ELF"
echo "DIFF shield-default text=$((T - DT)) data=$((D - DD)) bss=$((B - DB)) flash=$(((T + D) - (DT + DD)))"

if [ -z "$(shield_syms "$SH_ELF")" ]; then
    echo "FAIL: the shield image has no shield/st7789 symbol; the check would be vacuous (is the feature wired in?)" >&2
    exit 1
fi
echo "OK: shield image contains shield symbols"
