#!/usr/bin/env bash
# Shows that pie-cost.patch changes no picture and saves work. Two copies of the
# library, one with the patch, draw the same pies: fixed ones and seeded random
# ones, on the host and as thumbv6m-none-eabi code on QEMU mps2-an385 (a
# Cortex-M3 running Cortex-M0 code, not a board), with each maths backend. The
# checksums of the pixels and of the draw calls are compared. Prints edge tests,
# instructions, stack and flash without and with the patch.
#
#   check.sh [--backend <name>]... [--random <n>] [--patch <file>] [<library tree>]
#
#   --backend  one of floating-point libm-math fixed-point integer-math
#              cordic-math; default: all five
#   --random   random pies per backend on the host (default 20000, at least
#              150; the emulated image always draws the first 150)
#   --patch    another patch than pie-cost.patch, for example a damaged one
#
# <library tree> is another checkout of embedded-charts (default: the one that
# holds this directory). It is only read. Scratch files go to a new directory
# under $TMPDIR, else under target/ here, which is removed at the end.
# RUN_TIMEOUT: seconds for one run (default 120). QEMU_SYSTEM_ARM: another
# qemu-system-arm. JOBS: builds at the same time (default: number of cores).
#
# Exit status:
#   0  all pictures are the same and the patch saves work
#   1  a picture changed, or the patch does not save work
#   2  wrong usage, or a tool is missing
#   3  build error (or a build ran out of memory or disk)
#   4  a run failed or timed out
#   5  the patch does not apply, or a step of this script failed
#   6  the library already has the patch: nothing to compare
set -Eeuo pipefail
export LC_ALL=C
unset CDPATH
trap 'echo "check.sh: line $LINENO failed" >&2; exit 5' ERR

here=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
crate=tests/no-std-run/findings/pie-cost
target=thumbv6m-none-eabi
all=(floating-point libm-math fixed-point integer-math cordic-math)
fixed=130    # pictures of `fixed` in src/lib.rs
emulated=150 # RANDOM in src/bin/pictures.rs

die() {
    echo "check.sh: $*" >&2
    exit 2
}

backends=()
random=20000
patch=$here/pie-cost.patch
tree=
while [ $# -gt 0 ]; do
    case $1 in
        --backend | --random | --patch)
            [ $# -ge 2 ] || die "$1 needs a value"
            case $1 in
                --backend)
                    [[ " ${all[*]} " == *" $2 "* ]] || die "unknown backend '$2' (${all[*]})"
                    [[ " ${backends[*]-} " != *" $2 "* ]] || die "backend '$2' is named twice"
                    backends+=("$2")
                    ;;
                --random) random=$2 ;;
                --patch) patch=$(realpath -e -- "$2" 2>/dev/null) || die "no file '$2'" ;;
            esac
            shift
            ;;
        -h | --help)
            sed -n '2,/^set /{/^set /d;s/^# \{0,1\}//;p}' "${BASH_SOURCE[0]}"
            exit 0
            ;;
        -*) die "unknown option '$1'" ;;
        *)
            [ -z "$tree" ] || die "only one library tree"
            tree=$1
            ;;
    esac
    shift
done
[ "${#backends[@]}" -gt 0 ] || backends=("${all[@]}")
limit=${RUN_TIMEOUT:-120}
jobs=${JOBS:-$(nproc)}
[[ $limit =~ ^[1-9][0-9]{0,5}$ ]] || die "RUN_TIMEOUT is not a positive number"
[[ $jobs =~ ^[1-9][0-9]{0,3}$ ]] || die "JOBS is not a positive number"
[[ $random =~ ^[1-9][0-9]{0,6}$ && $random -ge $emulated ]] ||
    die "--random needs a number from $emulated to 9999999"
tree=${tree:-$here/../../../..}
grep -qx 'name = "embedded-charts"' "$tree/Cargo.toml" 2>/dev/null ||
    die "$tree is not a checkout of embedded-charts"
tree=$(cd "$tree" && pwd)
for tool in cargo git tar timeout; do
    command -v "$tool" >/dev/null || die "$tool not found"
done
qemu=${QEMU_SYSTEM_ARM:-qemu-system-arm}
machines=$("$qemu" -machine help 2>/dev/null) || die "$qemu does not run"
grep -q '^mps2-an385 ' <<<"$machines" || die "$qemu has no mps2-an385 machine"
[ -d "$(rustc --print target-libdir --target "$target")" ] ||
    die "no Rust target $target (rustup target add $target)"
size=
for name in size llvm-size rust-size "$(rustc --print sysroot)"/lib/rustlib/*/bin/llvm-size; do
    if [ -z "$size" ] && command -v "$name" >/dev/null; then size=$name; fi
done
[ -n "$size" ] || die "no size (binutils, or rustup component add llvm-tools)"

# Settings from outside that would change what is built or where
unset CARGO_BUILD_TARGET CARGO_TARGET_DIR CARGO_BUILD_TARGET_DIR RUSTFLAGS \
    CARGO_ENCODED_RUSTFLAGS CARGO_BUILD_RUSTFLAGS "${!CARGO_PROFILE_RELEASE_@}"

base=${TMPDIR:-$here/target}
mkdir -p "$base"
work=$(mktemp -d "$base/pie-cost.XXXXXX")
trap 'rm -rf "${work:?}"' EXIT
mkdir "$work/out"

# --- The copies ----------------------------------------------------------------

mkdir -p "$work/without/$crate"
tar -C "$tree" -cf - Cargo.toml README.md src benches examples |
    tar -C "$work/without" -xf -
cp -r "$here"/{Cargo.toml,Cargo.lock,build.rs,memory.x,src} "$work/without/$crate"
cp -r "$work/without" "$work/with"
# The ceiling keeps git from taking the copy for a part of a repository above
# it, in which case it would silently skip the patch.
apply() { (cd "$work/$1" && GIT_CEILING_DIRECTORIES=$work git apply "${@:2}" "$patch"); }
if ! apply with 2>"$work/apply.log" ||
    cmp -s "$work/without/src/chart/pie.rs" "$work/with/src/chart/pie.rs"; then
    if apply without --reverse --check 2>/dev/null; then
        echo "check.sh: the library already has the patch" >&2
        exit 6
    fi
    cat "$work/apply.log" >&2
    echo "check.sh: ${patch##*/} does not apply" >&2
    exit 5
fi

# Two more copies count the slices looked at and the edges evaluated.
for copy in without with; do
    cp -r "$work/$copy" "$work/$copy-count"
    sed -i 's/^mod pie;$/pub mod pie;/' "$work/$copy-count/src/chart/mod.rs"
    awk '
        /^    fn contains(_run)?\(/ { print; print "        LOOKS.fetch_add(1, Relaxed);"; next }
        /^        let after_start = start\.0/ { print "        EDGES.fetch_add(2, Relaxed);" }
        { print }
        /^fn holds\(/ { print "    EDGES.fetch_add(1, Relaxed);" }
        END {
            print "use core::sync::atomic::{AtomicU32, Ordering::Relaxed};"
            print "/// Slices looked at."
            print "pub static LOOKS: AtomicU32 = AtomicU32::new(0);"
            print "/// Edges evaluated."
            print "pub static EDGES: AtomicU32 = AtomicU32::new(0);"
        }' "$work/$copy/src/chart/pie.rs" >"$work/$copy-count/src/chart/pie.rs"
done

# --- Builds and runs -----------------------------------------------------------

# job <copy> <backend> <target directory>: builds and runs everything of one
# pair. Writes the exit status that the script should have into <...>.status,
# last.
job() {
    local copy=$1 backend=$2 out=$work/out/$1.$2 dir=$3 rc=0
    local features=$backend program
    [[ $copy != *-count ]] || features+=,count
    local build=(cargo build --quiet --release --locked --jobs 1 --target-dir "$dir"
        --no-default-features --features "$features")
    # No program of an earlier build of this worker may be left over.
    rm -f "$dir"/{,"$target"/}release/{pictures,size}
    if ! (
        # `set -e` has no effect in a condition.
        cd "$work/$copy/$crate" &&
            "${build[@]}" --bin pictures &&
            [[ $copy == *-count ]] || "${build[@]}" --bins --target "$target"
    ) >"$out.log" 2>&1; then
        echo 3 >"$out.status"
        return
    fi
    timeout -k 5 "$limit" "$dir/release/pictures" "$random" >"$out.host" 2>>"$out.log" || rc=4
    if [[ $copy != *-count ]]; then
        program=$dir/$target/release
        "$size" --format=berkeley "$program/size" | awk 'NR == 2 { print $1 + $2 }' >"$out.flash"
        # -icount makes the emulated clock count instructions.
        timeout -k 5 "$limit" "$qemu" -machine mps2-an385 -display none -monitor none \
            -serial none -semihosting-config enable=on,target=native -icount shift=0 \
            -kernel "$program/pictures" </dev/null >"$out.emulated" 2>&1 || rc=4
    fi
    echo "$rc" >"$out.status"
}

# worker <n>: every <jobs>-th pair, from the <n>-th on. They share a target
# directory, so that the dependencies are built once per worker.
worker() {
    local i
    for ((i = $1; i < ${#pairs[@]}; i += jobs)); do
        job "${pairs[i]% *}" "${pairs[i]#* }" "$work/target-$1"
    done
}

echo "Library $tree, ${patch##*/}, $(rustc --version)"
echo "$("$qemu" --version | sed -n 1p), mps2-an385"
pairs=()
for backend in "${backends[@]}"; do
    pairs+=("without $backend" "with $backend")
done
pairs+=("without-count ${backends[0]}" "with-count ${backends[0]}")
for ((n = 0; n < jobs && n < ${#pairs[@]}; n++)); do worker "$n" & done
wait

worst=0
for pair in "${pairs[@]}"; do
    out=$work/out/${pair% *}.${pair#* }
    status=$(cat "$out.status" 2>/dev/null || echo 5)
    [ "$status" -ne 0 ] || continue
    echo "FAIL  ${pair/ /, }: status $status" >&2
    tail -n 20 "$out.log" >&2
    [ ! -s "$out.emulated" ] || tail -n 3 "$out.emulated" >&2
    [ "$worst" -ne 0 ] || worst=$status
done
[ "$worst" -eq 0 ] || exit "$worst"

# --- Comparison ----------------------------------------------------------------

failed=0
fail() {
    echo "FAIL  $*"
    failed=1
}

# complete <file> <backend> <random pies>: all pictures are there and drawn.
complete() {
    local lines good
    lines=$(sed -n '/^end$/q;p' "$1" | wc -l)
    good=$(grep -cE '^(fixed|random)-[^ ]+ ok pixels=[0-9a-f]{16} calls=[0-9a-f]{16} lit=[0-9]+$' "$1" || true)
    [ "$(sed -n 1p "$1")" = "backend $2" ] && grep -qx end "$1" &&
        [ "$lines" -eq $((fixed + $3 + 1)) ] && [ "$good" -eq $((lines - 1)) ] &&
        # Pies wholly outside the target light nothing; most do.
        [ "$(grep -c ' lit=0$' "$1" || true)" -lt $((lines / 4)) ]
}

# compare <what> <file> <file>
compare() {
    if ! cmp -s "$2" "$3"; then
        fail "$1: $(diff "$2" "$3" | grep -c '^>' || true) lines differ, the first ones:"
        diff "$2" "$3" | sed -n 1,6p || true
    fi
}

for backend in "${backends[@]}"; do
    before=$failed
    failed=0
    for copy in without with; do
        out=$work/out/$copy.$backend
        complete "$out.host" "$backend" "$random" || fail "$backend host, $copy: pictures are missing"
        complete "$out.emulated" "$backend" "$emulated" ||
            fail "$backend emulated, $copy: pictures are missing"
        [ "$(tail -n 1 "$out.emulated")" = "done" ] || fail "$backend emulated, $copy: no end"
        sed '/^end$/q' "$out.emulated" >"$out.pictures"
        { sed -n "1,$((fixed + emulated + 1))p" "$out.host" && echo end; } >"$out.first"
        compare "$backend $copy the patch, host against emulated" "$out.first" "$out.pictures"
    done
    compare "$backend host, without against with the patch" "$work/out/"{without,with}".$backend.host"
    compare "$backend emulated, without against with the patch" \
        "$work/out/"{without,with}".$backend.pictures"
    [ "$failed" -ne 0 ] ||
        echo "same  $backend: $((fixed + random)) pictures on the host, $((fixed + emulated)) emulated"
    failed=$((failed | before))
done
for copy in without with; do
    compare "the counting copy ($copy)" "$work/out/$copy.${backends[0]}.host" \
        <(grep -v '^count ' "$work/out/$copy-count.${backends[0]}.host")
done

# value <file> <line start> <key>
value() { sed -n "s/^$2 .*\b$3=\([0-9]*\).*/\1/p" "$1"; }

# row <label> <before> <after> <must be less: yes or no>
row() {
    if ! [[ $2 =~ ^[1-9][0-9]*$ && $3 =~ ^[1-9][0-9]*$ ]]; then
        fail "$1: no number ('$2', '$3')"
        return
    fi
    printf '%-44s %10d %10d %+10d\n' "$1" "$2" "$3" $(($3 - $2))
    if [ "$4" = yes ] && [ "$3" -ge "$2" ]; then fail "$1: not less than before"; fi
}

echo
printf '%-44s %10s %10s %10s\n' "Pie of radius 50" without with change
for key in slices edges; do
    for n in 2 4 8 16; do
        row "$n slices: $key tested (host)" \
            "$(value "$work/out/without-count.${backends[0]}.host" "count $n" "$key")" \
            "$(value "$work/out/with-count.${backends[0]}.host" "count $n" "$key")" yes
    done
done
for backend in "${backends[@]}"; do
    a=$work/out/without.$backend
    b=$work/out/with.$backend
    for n in 2 4 8 16; do
        row "$backend, $n slices: instructions" "$(value "$a.emulated" "cost $n" instructions)" \
            "$(value "$b.emulated" "cost $n" instructions)" yes
    done
    row "$backend: stack of draw, bytes" "$(value "$a.emulated" "cost 16" stack)" \
        "$(value "$b.emulated" "cost 16" stack)" no
    row "$backend: flash of a one-pie image, bytes" "$(<"$a.flash")" "$(<"$b.flash")" no
done

echo
if [ "$failed" -ne 0 ]; then
    echo "FAIL ($SECONDS s)"
    exit 1
fi
echo "PASS: no picture changed, and the patch saves work ($SECONDS s)"
