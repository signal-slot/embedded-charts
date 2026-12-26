#!/usr/bin/env bash
# Shows that LineChart draws large x and y values wrongly, and that
# line-large-values.patch repairs it without changing pictures of small values.
#
#   check.sh [--full] [--host-only] [<library tree>]
#
# <library tree> is a checkout of embedded-charts (default: the one that holds
# this directory). It is only read: two copies under $TMPDIR are built, one of
# them patched, with all five maths backends for the host and for
# thumbv6m-none-eabi. The images run on QEMU mps2-an385, a Cortex-M3 running
# Cortex-M0 code.
#
#   --full       draw every window up to 2^24; the default draws every one up to
#                300 000 and every 997th after that
#   --host-only  neither image sizes nor QEMU
#
# Environment: TMPDIR (required), RUN_TIMEOUT (seconds for one program, default
# 120, with --full 1800), QEMU_SYSTEM_ARM.
#
# Exit status:
#   0  the library tree draws large values correctly
#   1  the known fault is still in the library tree, and the patch repairs it
#   2  wrong usage, or a tool is missing
#   3  build error
#   4  a program timed out
#   5  unexpected result: another limit, a changed picture of small values, the
#      patch does not apply or does not help, or a step of this script failed
set -Eeuo pipefail
export LC_ALL=C
trap 'echo "check.sh: line $LINENO failed" >&2; exit 5' ERR

here=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
patch=$here/line-large-values.patch
backends=(floating-point libm-math fixed-point integer-math cordic-math)
target=thumbv6m-none-eabi

die() {
    echo "check.sh: $*" >&2
    exit 2
}

stride=997
images=yes
tree=
while [ $# -gt 0 ]; do
    case $1 in
        --full) stride=1 ;;
        --host-only) images=no ;;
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
[ -n "${TMPDIR:-}" ] || die "TMPDIR is not set; the copies and builds go there"
[ -d "$TMPDIR" ] || die "TMPDIR is not a directory"
limit=${RUN_TIMEOUT:-$([ "$stride" = 1 ] && echo 1800 || echo 120)}
[[ $limit =~ ^[1-9][0-9]*$ ]] || die "RUN_TIMEOUT is not a positive number"
tree=${tree:-$here/../../../..}
grep -qx 'name = "embedded-charts"' "$tree/Cargo.toml" 2>/dev/null ||
    die "$tree is not a checkout of embedded-charts"
tree=$(cd "$tree" && pwd)
for tool in cargo git; do
    command -v "$tool" >/dev/null || die "$tool not found"
done
host=$(rustc -vV | sed -n 's/^host: //p')
triples=("$host")
if [ "$images" = yes ]; then
    arm=${QEMU_SYSTEM_ARM:-qemu-system-arm}
    "$arm" -machine help 2>/dev/null | grep '^mps2-an385 ' >/dev/null ||
        die "$arm does not run or has no mps2-an385 machine (or use --host-only)"
    command -v size >/dev/null || die "size not found (binutils; or use --host-only)"
    triples+=("$target")
fi

work=$(mktemp -d "$TMPDIR/large-x-fix.XXXXXX")
trap 'rm -rf "$work"' EXIT
mkdir "$work/out"
# Settings from outside that would change what is built.
unset CARGO_BUILD_TARGET RUSTFLAGS CARGO_ENCODED_RUSTFLAGS CARGO_BUILD_RUSTFLAGS CARGO_TARGET_DIR
export CARGO_TERM_COLOR=never CARGO_INCREMENTAL=0

# make_copy <name>: the library in <name>/lib, this program in <name>/program
make_copy() {
    mkdir -p "$work/$1/lib" "$work/$1/program"
    (cd "$tree" && tar -c Cargo.toml Cargo.lock README.md src tests/*.rs benches examples) |
        tar -x -C "$work/$1/lib"
    # Without dev-dependencies the regression test needs no SDL.
    awk '/^\[/ { skip = ($0 == "[dev-dependencies]") } !skip' \
        "$tree/Cargo.toml" >"$work/$1/lib/Cargo.toml"
    cp -r "$here"/{Cargo.lock,build.rs,memory.x,src} "$work/$1/program"
    awk '{ sub(/path = "\.\.\/\.\.\/\.\.\/\.\."/, "path = \"../lib\"") } 1' \
        "$here/Cargo.toml" >"$work/$1/program/Cargo.toml"
    grep -q 'path = "../lib"' "$work/$1/program/Cargo.toml"
}

# apply [git apply options]: on the copy "after". The ceiling keeps git from
# taking the copy for a part of a repository around it.
apply() {
    (cd "$work/after/lib" && GIT_CEILING_DIRECTORIES=$work git apply "$@" "$patch") 2>>"$work/out/apply.log"
}

make_copy before
make_copy after
copies=(before after)
if apply; then
    echo "Patch: applies to $tree"
    # The copy "before" gets the regression test alone.
    cp "$work/after/lib/tests/line_large_values.rs" "$work/before/lib/tests/"
elif apply --reverse --check; then
    echo "Patch: already in $tree"
    copies=(before)
else
    echo "Patch: does not apply to $tree"
    copies=(before)
fi

# build <copy> <target triple>: both programs with every backend
build() {
    local copy=$1 triple=$2 b p lto=true
    # Only the images need link-time optimisation; it is slow on the host.
    [ "$triple" = "$target" ] || lto=off
    for b in "${backends[@]}"; do
        (cd "$work/$copy/program" && CARGO_PROFILE_RELEASE_LTO=$lto cargo build --release \
            --no-default-features --features "$b" --target "$triple" \
            --target-dir "$work/$copy/target-$triple") || return 1
        for p in large-x-fix size; do
            mv "$work/$copy/target-$triple/$triple/release/$p" "$work/out/$copy-$b-$triple-$p" || return 1
        done
    done
}

# build_test <copy>: the regression test of the patch
build_test() {
    local b
    for b in fixed-point integer-math; do
        (cd "$work/$1/lib" && cargo test --no-run --no-default-features --features "line,$b" \
            --test line_large_values --target-dir "$work/$1/target-test") || return 1
    done
}

# Side by side: every job has a target directory of its own. The lock file of
# the program is settled first, so that the jobs do not rewrite it.
declare -A pids
job() {
    local name=$1
    shift
    "$@" >"$work/out/build-$name.log" 2>&1 &
    pids[$name]=$!
}
collect() {
    local name
    for name in "${!pids[@]}"; do
        if ! wait "${pids[$name]}"; then
            tail -n 40 "$work/out/build-$name.log" >&2
            echo "check.sh: build error ($name)" >&2
            exit 3
        fi
    done
    pids=()
}
export CARGO_BUILD_JOBS=2
for copy in "${copies[@]}"; do
    job "lock-$copy" cargo metadata --format-version 1 --manifest-path "$work/$copy/program/Cargo.toml"
done
collect
for copy in "${copies[@]}"; do
    for triple in "${triples[@]}"; do job "$copy-$triple" build "$copy" "$triple"; done
done
collect
for copy in "${copies[@]}"; do
    [ ! -f "$work/$copy/lib/tests/line_large_values.rs" ] || job "test-$copy" build_test "$copy"
done
collect

# start <name> <command>...: output to out/<name>, exit status to out/<name>.rc;
# as many at a time as there are processors
start() {
    local name=$1
    shift
    while [ "$(jobs -rp | wc -l)" -ge "$(nproc)" ]; do wait -n || true; done
    {
        rc=0
        timeout -k 5 "$limit" "$@" >"$work/out/$name" 2>&1 </dev/null || rc=$?
        echo "$rc" >"$work/out/$name.rc"
    } &
}

for copy in "${copies[@]}"; do
    for b in "${backends[@]}"; do
        program=$work/out/$copy-$b-$host-large-x-fix
        for axis in x y; do start "$copy-$b.$axis" "$program" scan "$axis" "$stride"; done
        start "$copy-$b.pictures" "$program" pictures
        start "$copy-$b.host" "$program" probes
        [ "$images" = no ] || start "$copy-$b.target" "$arm" -machine mps2-an385 -nographic \
            -monitor none -serial none -semihosting-config enable=on,target=native \
            -icount shift=0 -kernel "$work/out/$copy-$b-$target-large-x-fix"
    done
done
wait

unexpected=0
timeouts=0
wrong=0
bad() {
    echo "UNEXPECTED $*"
    unexpected=$((unexpected + 1))
}
for rc in "$work"/out/*.rc; do
    name=$(basename "$rc" .rc)
    case $(<"$rc") in
        0) ;;
        124 | 137)
            echo "TIMEOUT $name after $limit s"
            timeouts=$((timeouts + 1))
            ;;
        *) bad "$name: exit status $(<"$rc"): $(tail -n 2 "$work/out/$name")" ;;
    esac
done
[ "$timeouts" = 0 ] || exit 4
[ "$unexpected" = 0 ] || exit 5

provider() {
    case $1 in
        floating-point) echo FloatingPointBackend ;;
        libm-math) echo LibmBackend ;;
        fixed-point) echo FixedPointBackend ;;
        integer-math) echo IntegerBackend ;;
        cordic-math) echo CordicBackend ;;
    esac
}
# The first wrong value without the patch
known() {
    case $1.$2 in
        fixed-point.*) echo 32769 ;;
        integer-math.x) echo 134219 ;;
        integer-math.y) echo 268441 ;;
        *) echo 16777217 ;;
    esac
}

for copy in "${copies[@]}"; do
    for b in "${backends[@]}"; do
        out=$work/out/$copy-$b
        text="$copy $b:"
        grep -q "^backend .*::$(provider "$b")\$" "$out.host" || bad "$copy $b: another maths backend"
        for axis in x y; do
            first=$(sed -n 's/^scan .* first_wrong=\([0-9a-z]*\) .*/\1/p' "$out.$axis")
            text+=" first wrong $axis $first,"
            case $copy.$first in
                *.16777217) ;;
                before."$(known "$b" "$axis")") wrong=$((wrong + 1)) ;;
                *) bad "$copy $b: first wrong $axis is $first" ;;
            esac
        done
        if [ "$images" = yes ]; then
            count=$(sed -n 's/^count instructions_per_frame=\([0-9]*\) .*/\1/p' "$out.target")
            [ -n "$count" ] || bad "$copy $b: no instruction count"
            bytes=$(size "$out-$target-size" | awk 'NR == 2 { print $1 + $2 }')
            text+=" image $bytes bytes, $count emulated instructions per frame,"
            if ! cmp -s <(grep -e '^probe' -e '^backend' "$out.target") "$out.host"; then
                bad "$copy $b: the emulated image draws other pictures than the host"
            fi
        fi
        if [ "$copy" = after ]; then
            changed=$(paste -d '|' "$work/out/before-$b.pictures" "$out.pictures" |
                awk -F '|' '$1 != $2 { n++ } END { print n + 0 }')
            total=$(wc -l <"$out.pictures")
            text+=" $changed of $total small pictures changed,"
            if [ "$changed" != 0 ] || [ "$total" != 15000 ]; then
                bad "$b: pictures of small values changed"
            fi
        fi
        echo "${text%,}"
    done
done

for copy in "${copies[@]}"; do
    [ -f "$work/$copy/lib/tests/line_large_values.rs" ] || continue
    for b in fixed-point integer-math; do
        rc=0
        (cd "$work/$copy/lib" && timeout -k 5 "$limit" cargo test --no-default-features \
            --features "line,$b" --test line_large_values --target-dir "$work/$copy/target-test") \
            >"$work/out/test.log" 2>&1 || rc=$?
        result=$(sed -n 's/^test result: \([A-Za-z]*\)\. \([0-9]* passed; [0-9]* failed\).*/\1, \2/p' "$work/out/test.log")
        echo "$copy $b: tests/line_large_values.rs $result"
        case ${#copies[@]}.$copy.$rc.$result in
            2.before.101."FAILED, 0 passed; 2 failed" | 2.after.0."ok, 2 passed; 0 failed") ;;
            1.before.0."ok, 2 passed; 0 failed") ;;
            *) bad "$copy $b: this result of the regression test" ;;
        esac
    done
done

if [ "$wrong" != 0 ] && [ "${#copies[@]}" = 1 ]; then
    bad "the fault is there, but the patch does not apply or is in the tree without effect"
fi
if [ "$unexpected" != 0 ]; then exit 5; fi
if [ "$wrong" != 0 ]; then
    echo "Result: the fault is in the library tree; the patch repairs it"
    exit 1
fi
echo "Result: the library tree draws large values correctly"
