#!/usr/bin/env bash
# Measures up to which display size each chart is drawn right with each maths
# backend, and compares the result with the table in README.md.
#
#   check.sh [--backend <name>]... [--readme <file>] [--no-qemu]
#
# The host program runs the whole ladder of sizes. Then each backend's
# thumbv6m-none-eabi image runs 320x240 on QEMU mps2-an385 (a Cortex-M3 running
# Cortex-M0 code); its lines must be those of the host. --no-qemu leaves that
# out and says so.
#
# Environment: RUN_TIMEOUT (seconds for one backend's run, default 900),
# QEMU_SYSTEM_ARM.
#
# Exit status:
#   0  the documented limits were found again
#   1  a limit, a 320x240 verdict or the emulated output differs
#   2  wrong usage, or a tool is missing
#   3  build error
#   5  a run failed or timed out, or a step of this script failed
set -Eeuo pipefail
export LC_ALL=C
trap 'echo "check.sh: line $LINENO failed" >&2; exit 5' ERR

here=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
all=(floating-point libm-math fixed-point integer-math cordic-math)
target=thumbv6m-none-eabi
charts=16
sizes=11

die() {
    echo "check.sh: $*" >&2
    exit 2
}

backends=()
readme=$here/README.md
qemu=true
while [ $# -gt 0 ]; do
    case $1 in
        --backend)
            if [ $# -lt 2 ] || [[ " ${all[*]} " != *" $2 "* ]]; then
                die "--backend needs one of: ${all[*]}"
            fi
            backends+=("$2")
            shift
            ;;
        --readme)
            if [ $# -lt 2 ] || [ ! -r "$2" ]; then die "--readme needs a readable file"; fi
            readme=$(cd "$(dirname "$2")" && pwd)/$(basename "$2")
            shift
            ;;
        --no-qemu) qemu=false ;;
        -h | --help)
            sed -n '2,/^set /{/^set /d;s/^# \{0,1\}//;p}' "${BASH_SOURCE[0]}"
            exit 0
            ;;
        *) die "unknown argument '$1'" ;;
    esac
    shift
done
[ "${#backends[@]}" -gt 0 ] || backends=("${all[@]}")
limit=${RUN_TIMEOUT:-900}
[[ $limit =~ ^[1-9][0-9]*$ ]] || die "RUN_TIMEOUT is not a positive number"

command -v cargo >/dev/null || die "cargo not found"
arm=${QEMU_SYSTEM_ARM:-qemu-system-arm}
if $qemu; then
    "$arm" -machine help 2>/dev/null | grep '^mps2-an385 ' >/dev/null ||
        die "$arm does not run or has no mps2-an385 machine (Debian/Ubuntu: qemu-system-arm)"
fi
host=$(rustc -vV | sed -n 's/^host: //p')

mkdir -p "$here/target"
exec 9>"$here/target/lock"
flock -n 9 || die "another check runs in this directory"
# No output or program of an earlier run is used.
out=$here/target/check
rm -rf "${here:?}/target/check"
mkdir -p "$out"

# Settings from outside that would change what is built.
unset CARGO_BUILD_TARGET RUSTFLAGS CARGO_ENCODED_RUSTFLAGS CARGO_BUILD_RUSTFLAGS

# build <backend> <triple>
build() {
    if ! (cd "$here" && cargo build --release --locked --no-default-features \
        --features "$1" --target "$2" --target-dir "$out/cargo-$1") >"$out/build.log" 2>&1; then
        cat "$out/build.log"
        echo "check.sh: build error ($1, $2)" >&2
        exit 3
    fi
}

failed=0
for backend in "${backends[@]}"; do
    build "$backend" "$host"
    echo "$backend: host, $sizes sizes"
    if ! timeout -k 5 "$limit" "$out/cargo-$backend/$host/release/display-size" \
        >"$out/$backend.txt"; then
        echo "check.sh: the host program failed or timed out ($backend)" >&2
        exit 5
    fi
    if [ "$(grep -c "^RESULT backend=$backend " "$out/$backend.txt")" -ne $((charts * sizes)) ] ||
        [ "$(tail -n 1 "$out/$backend.txt")" != "END count=$((charts * sizes))" ]; then
        echo "check.sh: the host output is incomplete ($backend)" >&2
        exit 5
    fi
    $qemu || continue
    build "$backend" "$target"
    echo "$backend: $target on QEMU mps2-an385, 320x240"
    if ! timeout -k 5 "$limit" "$arm" -machine mps2-an385 -nographic -monitor none -serial none \
        -semihosting-config enable=on,target=native \
        -kernel "$out/cargo-$backend/$target/release/display-size" \
        >"$out/$backend.qemu" 2>&1 </dev/null; then
        cat "$out/$backend.qemu"
        echo "check.sh: the image failed or timed out ($backend)" >&2
        exit 5
    fi
    if [ "$(tail -n 1 "$out/$backend.qemu")" != "END count=$charts" ]; then
        echo "check.sh: the image's output is incomplete ($backend)" >&2
        exit 5
    fi
    if ! diff <(grep ' size=320x240 ' "$out/$backend.txt") <(grep '^RESULT ' "$out/$backend.qemu"); then
        echo "DIFF: $backend: the image (>) does not give the host's lines (<) at 320x240"
        failed=1
    fi
done

# The table of the measured limits, and the list of faults at 320x240.
measured() {
    awk -v backends="${backends[*]}" -f "$here/table.awk" \
        "${backends[@]/%/.txt}"
}
faults320() {
    local backend
    for backend in "${backends[@]}"; do
        sed -n "s/^RESULT backend=$backend chart=\([a-z_]*\) size=320x240 verdict=WRONG .*/- \1, $backend/p" \
            "$backend.txt"
    done | sort
}

# documented <file>: the table rows of the backends asked for, and the faults
# at 320x240 that the file lists.
documented() {
    awk -F'|' -v backends="${backends[*]}" -v all="${all[*]}" '
        BEGIN { split(backends, want, " "); split(all, names, " ")
                for (i in names) column[names[i]] = i + 2 }
        /^<!-- limits -->/ { inside = 1; next }
        /^<!-- \/limits -->/ { inside = 0 }
        inside && /^\| [a-z_]+ \|/ && $2 != " chart " {
            row = "|" $2 "|"
            for (j = 1; j in want; j++) row = row $(column[want[j]]) "|"
            print row
        }' "$1"
}
documented320() {
    local backend
    for backend in "${backends[@]}"; do
        sed -n '/^<!-- faults320 -->/,/^<!-- \/faults320 -->/p' "$1" |
            grep -x -- "- [a-z_]*, $backend" || true
    done | sort
}

# compare <readme>: 0 if it documents what was measured.
compare() {
    local status=0
    diff <(documented "$1") <(cd "$out" && measured) || status=1
    diff <(documented320 "$1") <(cd "$out" && faults320) || status=1
    return "$status"
}

echo "Measured (${backends[*]}):"
(cd "$out" && measured)
if ! compare "$readme"; then
    echo "DIFF: $readme (<) does not document what was measured (>)"
    failed=1
elif [ "$failed" -eq 0 ]; then
    # The comparison must notice a changed limit: change one and try.
    sed '/^<!-- limits -->/,/^<!-- \/limits -->/s/^\(| line |\).*/\1 1x1 \/ - | 1x1 \/ - | 1x1 \/ - | 1x1 \/ - | 1x1 \/ - |/' \
        "$readme" >"$out/changed.md"
    if compare "$out/changed.md" >/dev/null; then
        echo "check.sh: a changed limit was not noticed" >&2
        exit 5
    fi
fi

$qemu || echo "NOT RUN: the emulated processor (--no-qemu)"
if [ "$failed" -ne 0 ]; then exit 1; fi
echo "OK: the documented limits were found again"
