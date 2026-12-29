#!/usr/bin/env bash
# Counts the instructions of the operations in README.md, as thumbv6m-none-eabi
# code on QEMU's mps2-an385, in one or more trees. These are not board times.
#
#   count.sh <tree>...
#
# A tree is a checkout of the repository, such as the ones that `check.sh --keep`
# leaves. The probe is copied to its place in the tree if it is not there.
#
# Needs qemu-system-arm with plugin support, a C compiler, pkg-config with
# glib-2.0, and nm. $QEMU_PLUGIN_HEADER is the directory of qemu-plugin.h; else
# the header of the same QEMU version is fetched into $CONNECTED_DEPS_DIR, else
# into the directory for the builds: $TMPDIR, else target/.
#
# Exit status: 0 the counts were made and the known loop gives its expected
# counts, 1 a build, a run or the known loop failed, 2 wrong usage or a missing
# tool.
set -euo pipefail
export LC_ALL=C

here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
place=tests/no-std-run/findings/late-cost
backends=(floating-point libm-math fixed-point integer-math cordic-math)

stop() {
    echo "error: $*" >&2
    exit 2
}
[ $# -gt 0 ] || stop "usage: count.sh <tree>..."
for tool in qemu-system-arm cc pkg-config nm curl; do
    command -v "$tool" >/dev/null || stop "$tool is missing"
done

parent="${TMPDIR:-$(git -C "$here" rev-parse --show-toplevel)/target}"
mkdir -p "$parent"
work="$(mktemp -d "$parent/late-cost-count.XXXXXX")"
trap 'rm -rf "$work"' EXIT

version="$(qemu-system-arm --version | sed -n '1s/.*version \([0-9.]*\).*/\1/p')"
header="${QEMU_PLUGIN_HEADER:-${CONNECTED_DEPS_DIR:-$work}/qemu-plugin-$version}"
if [ ! -f "$header/qemu-plugin.h" ]; then
    mkdir -p "$header"
    curl -sSfL -o "$header/qemu-plugin.h" \
        "https://raw.githubusercontent.com/qemu/qemu/v$version/include/qemu/qemu-plugin.h" ||
        stop "no qemu-plugin.h for QEMU $version"
fi
read -ra glib <<<"$(pkg-config --cflags glib-2.0)"
cc -shared -fPIC -O2 -I"$header" "${glib[@]}" "$here/count.c" -o "$work/count.so"

symbol() { nm "$1" | awk -v name="$2" '$3 == name { print "0x" $1 }'; }

for tree in "$@"; do
    tree="$(cd "$tree" && pwd)" || stop "no tree"
    if [ ! -d "$tree/$place/probe" ]; then
        mkdir -p "$tree/$place"
        cp -r "$here/probe" "$tree/$place/"
    fi
    for backend in "${backends[@]}"; do
        (cd "$tree/$place/probe" && CARGO_TARGET_DIR="$work/target" cargo build --quiet \
            --release --locked --bin count --target thumbv6m-none-eabi \
            --no-default-features --features "$backend")
        elf="$work/target/thumbv6m-none-eabi/release/count"
        plugin="$work/count.so,start=$(symbol "$elf" mark_start),stop=$(symbol "$elf" mark_stop)"
        timeout 300 qemu-system-arm -M mps2-an385 -nographic -monitor none -serial none \
            -semihosting-config enable=on,target=native -kernel "$elf" \
            -plugin "$plugin,out=$work/counts" >"$work/names"
        [ "$(tail -n 1 "$work/names")" = DONE ] || {
            cat "$work/names"
            echo "FAIL  $tree, $backend: the image did not finish"
            exit 1
        }
        sed -i '$d' "$work/names"
        [ "$(wc -l <"$work/names")" = "$(wc -l <"$work/counts")" ] || {
            echo "FAIL  $tree, $backend: a different number of names and counts"
            exit 1
        }
        paste -d ' ' "$work/counts" "$work/names" |
            awk -v tree="${tree##*/}" -v backend="$backend" '
                { printf "%s %s %-12s %9d  %s\n", tree, backend, $2, $1, substr($0, index($0, $3)) }
                $3 ~ /^expected=/ { loops++; if ($3 != "expected=" $1) bad = 1 }
                END { exit bad || loops != 3 }' || {
            echo "FAIL  $tree, $backend: the known loop does not give its count"
            exit 1
        }
    done
done
