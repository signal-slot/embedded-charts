#!/usr/bin/env bash
# Shows that ring-push.patch leaves everything that a caller of RingBuffer sees
# as it is, and that pushes into a full buffer visit fewer points with it.
#
#   check.sh [--host-only] [--self-test] [<library tree>]
#
# <library tree> is a checkout of embedded-charts (default: the one that holds
# this directory). It is only read. Copies under $TMPDIR are built without and
# with the patch. If the tree has the patch already, it is taken out of the copy
# "before". All expected values come from "before"; none is stored.
#
#   --host-only  no image sizes and no QEMU mps2-an385 (a Cortex-M3 running
#                thumbv6m code)
#   --self-test  only prove that the check fails: with a patch that does not
#                apply, and with faults put into the patched code
#
# Environment: TMPDIR (required), RUN_TIMEOUT (seconds for one program, default
# 120), QEMU_SYSTEM_ARM.
#
# Exit status:
#   0  no difference, and fewer visited points (--self-test: all faults noticed)
#   1  a difference, no gain, or the patch does not apply (--self-test: a fault
#      was not noticed)
#   2  wrong usage, or a tool is missing
#   3  build error
#   4  a program failed or timed out, or a step of this script failed
set -Eeuo pipefail
export LC_ALL=C
trap 'echo "check.sh: line $LINENO failed" >&2; exit 4' ERR

here=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
patch=$here/ring-push.patch
target=thumbv6m-none-eabi
ring=src/data/ring_buffer.rs
# Fewer random operations than this prove nothing.
min_operations=100000

die() {
    echo "check.sh: $*" >&2
    exit 2
}

images=yes
self_test=no
tree=
while [ $# -gt 0 ]; do
    case $1 in
        --host-only) images=no ;;
        --self-test) self_test=yes images=no ;;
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
limit=${RUN_TIMEOUT:-120}
[[ $limit =~ ^[1-9][0-9]*$ ]] || die "RUN_TIMEOUT is not a positive number"
tree=${tree:-$here/../../../..}
grep -qx 'name = "embedded-charts"' "$tree/Cargo.toml" 2>/dev/null ||
    die "$tree is not a checkout of embedded-charts"
tree=$(cd "$tree" && pwd)
for tool in cargo git tar perl; do
    command -v "$tool" >/dev/null || die "$tool not found"
done
host=$(rustc -vV | sed -n 's/^host: //p')
arm=${QEMU_SYSTEM_ARM:-qemu-system-arm}
if [ "$images" = yes ]; then
    "$arm" -machine help 2>/dev/null | grep '^mps2-an385 ' >/dev/null ||
        die "$arm does not run or has no mps2-an385 machine (or use --host-only)"
    command -v size >/dev/null || die "size not found (binutils; or use --host-only)"
fi

work=$(mktemp -d "$TMPDIR/ring-push.XXXXXX")
work=$(cd "$work" && pwd)
trap 'rm -rf "$work"' EXIT
mkdir "$work/out"
# Settings from outside that would change what is built.
unset CARGO_BUILD_TARGET RUSTFLAGS CARGO_ENCODED_RUSTFLAGS CARGO_BUILD_RUSTFLAGS CARGO_TARGET_DIR
export CARGO_TERM_COLOR=never CARGO_INCREMENTAL=0 CARGO_BUILD_JOBS=2

# make_copy <name> [<copy to start from>]: the library in <name>/lib, this
# program in <name>/program
make_copy() {
    mkdir -p "$work/$1/lib" "$work/$1/program"
    if [ $# = 2 ]; then
        cp -r "$work/$2/lib/." "$work/$1/lib"
    else
        (cd "$tree" && tar -c Cargo.toml README.md src tests/*.rs benches examples) |
            tar -x -C "$work/$1/lib"
    fi
    cp -r "$here"/{Cargo.lock,build.rs,memory.x,src} "$work/$1/program"
    sed 's|path = "\.\./\.\./\.\./\.\."|path = "../lib"|' "$here/Cargo.toml" >"$work/$1/program/Cargo.toml"
    grep -q 'path = "../lib"' "$work/$1/program/Cargo.toml"
}

# apply <copy> <patch file> [git apply options]. The ceiling keeps git from
# taking the copy for a part of a repository around it.
apply() {
    local copy=$1 file=$2
    shift 2
    (cd "$work/$copy/lib" && GIT_CEILING_DIRECTORIES=$work git apply "$@" "$file") 2>>"$work/out/apply.log"
}

# edit <copy> <file> <number of places> <text> <replacement>: the text must be
# there that often, so that a changed library is noticed.
edit() {
    COUNT=$3 FROM=$4 TO=$5 perl -0pi -e '
        my $n = s/\Q$ENV{FROM}\E/$ENV{TO}/g;
        $n == $ENV{COUNT} or do { print STDERR "check.sh: $n places, not $ENV{COUNT}: $ENV{FROM}\n"; print; exit 1 }
    ' "$work/$1/lib/$2"
}

# count_visits <copy>: every point that a scan for bounds visits adds 1.
count_visits() {
    local add='crate::VISITS.fetch_add(1, core::sync::atomic::Ordering::Relaxed);'
    printf '\n#[doc(hidden)]\n#[allow(missing_docs)]\npub static VISITS: core::sync::atomic::AtomicU32 = core::sync::atomic::AtomicU32::new(0);\n' \
        >>"$work/$1/lib/src/lib.rs"
    edit "$1" "$ring" 1 'let (first, rest) = stored.split_first()?;' "let (first, rest) = stored.split_first()?; $add"
    edit "$1" "$ring" 1 'fresh.include(point);' "fresh.include(point); $add"
    edit "$1" src/data/bounds.rs 1 $'for point in points {\n' "for point in points { $add"
    if grep -q '^fn search_touched_sides' "$work/$1/lib/$ring"; then
        edit "$1" "$ring" 1 'let point = sides_of(point);' "let point = sides_of(point); $add"
    fi
}

# build <copy> <target triple> [rustc flags]
build() {
    local copy=$1 triple=$2 flags=${3:-} lto=true bins=()
    # Only the images need link-time optimisation.
    [ "$triple" = "$target" ] || lto=off bins=(--bin ring-push)
    (cd "$work/$copy/program" && RUSTFLAGS=$flags CARGO_PROFILE_RELEASE_LTO=$lto \
        cargo build --release "${bins[@]}" --target "$triple" --target-dir "$work/$copy/target-$triple")
}

# At most as many jobs as processors; every build has a target directory of its
# own. job <name> <command>...
names=()
job() {
    local name=$1
    shift
    while [ "$(jobs -rp | wc -l)" -ge "$(nproc)" ]; do wait -n || true; done
    names+=("$name")
    {
        rc=0
        "$@" >"$work/out/$name" 2>"$work/out/$name.err" </dev/null || rc=$?
        echo "$rc" >"$work/out/$name.rc"
    } &
}
# finish <exit status of this script for a failed job>
finish() {
    local name
    wait
    for name in "${names[@]}"; do
        if [ "$(<"$work/out/$name.rc")" != 0 ]; then
            tail -n 30 "$work/out/$name.err" "$work/out/$name" >&2
            echo "check.sh: $name failed with status $(<"$work/out/$name.rc")" >&2
            exit "$1"
        fi
    done
    names=()
}
program() { echo "$work/$1/target-$host/$host/release/ring-push"; }

make_copy before
if apply before "$patch" --check; then
    make_copy after before
    apply after "$patch"
    echo "Patch: applies to $tree"
elif apply before "$patch" --check --reverse; then
    make_copy after before
    apply before "$patch" --reverse
    echo "Patch: already in $tree"
else
    cat "$work/out/apply.log"
    echo "FAIL: the patch does not apply to $tree"
    exit 1
fi

# same_trace <copy>: whether it does what "before" does. Prints the first
# difference.
same_trace() {
    local line
    line=$(cmp "$work/out/trace-before" "$work/out/trace-$1" 2>&1 | sed -n 's/.* line \([0-9]*\)$/\1/p') || true
    if [ -n "$line" ]; then
        echo "  first difference, operation $line:"
        sed -n "${line}{s/^/    before: /p;q}" "$work/out/trace-before"
        sed -n "${line}{s/^/    $1: /p;q}" "$work/out/trace-$1"
        return 1
    fi
    cmp -s "$work/out/trace-before" "$work/out/trace-$1"
}

if [ "$self_test" = yes ]; then
    status=0
    # A damaged patch file: a line of the library that it expects is changed.
    sed 's/^-fn rescan_after_removal(/-fn rescan_after_the_removal(/' "$patch" >"$work/damaged.patch"
    if cmp -s "$patch" "$work/damaged.patch"; then
        echo "SELF-TEST FAILED: the patch file could not be damaged"
        status=1
    elif apply before "$work/damaged.patch" --check; then
        echo "SELF-TEST FAILED: a damaged patch file applies"
        status=1
    else
        echo "noticed: a damaged patch file does not apply"
    fi
    # name | text in the patched code | replacement
    faults=(
        "always-in-order|*rising as usize >= stored.len()|*rising > 0"
        "x-steps-back|Some(x) if x <= added.x =>|Some(_) =>"
        "minus-zero-pushed|if has_minus_zero(added) {|if false {"
        "minus-zero-scanned|*rising = !minus_zero as u32;|*rising = 1;"
        "nan-left|(!fresh.has_nan()).then_some(fresh)|Some(fresh)"
        "plain-push|        self.rising = 0;
        if let Some(evicted)|        if let Some(evicted)"
        "wrong-newest|oldest.checked_sub(1).unwrap_or(stored.len() - 1)|oldest"
        "early-end|if value.to_bits() == limits[side].to_bits() {|if value.is_finite() {"
        "event-lost|self.rescan_quietly_without(removed);
        self.report_bounds_change(before);|self.rescan_quietly_without(removed);"
        "point-lost|if let (false, false, Some(tracked)) =|if let (true, false, Some(tracked)) ="
    )
    for fault in "${faults[@]}"; do
        name=${fault%%|*}
        rest=${fault#*|}
        # The texts hold closure bars: split at the last bar but none inside.
        to=${rest##*|}
        from=${rest%|*}
        make_copy "$name" after
        edit "$name" "$ring" 1 "$from" "$to"
    done
    job "build-before" build before "$host"
    finish 3
    # The dependencies are the same: start from the built ones.
    for fault in "${faults[@]}"; do cp -rp "$work/before/target-$host" "$work/${fault%%|*}/"; done
    for fault in "${faults[@]}"; do job "build-${fault%%|*}" build "${fault%%|*}" "$host"; done
    finish 3
    job trace-before timeout -k 5 "$limit" "$(program before)" trace
    for fault in "${faults[@]}"; do
        # A fault may also panic: the lines up to then are compared.
        job "trace-${fault%%|*}" bash -c 'timeout -k 5 "$1" "$2" trace || true' _ "$limit" "$(program "${fault%%|*}")"
    done
    finish 4
    for fault in "${faults[@]}"; do
        name=${fault%%|*}
        if same_trace "$name"; then
            echo "SELF-TEST FAILED: fault $name was not noticed"
            status=1
        else
            echo "noticed: fault $name"
        fi
    done
    [ "$status" = 0 ] && echo "Result: every fault was noticed"
    exit "$status"
fi

for copy in before after; do
    make_copy "$copy-counted" "$copy"
    count_visits "$copy-counted"
done
for copy in before after; do
    job "build-$copy" build "$copy" "$host"
    job "build-$copy-counted" build "$copy-counted" "$host" "--cfg counted"
    [ "$images" = no ] || job "build-$copy-target" build "$copy" "$target"
done
finish 3
for copy in before after; do
    [ "$images" = no ] || job "target-$copy" timeout -k 5 "$limit" "$arm" -machine mps2-an385 \
        -nographic -monitor none -serial none -semihosting-config enable=on,target=native \
        -icount shift=0 -kernel "$work/$copy/target-$target/$target/release/ring-push"
    job "trace-$copy" timeout -k 5 "$limit" "$(program "$copy")" trace
    job "visits-$copy" timeout -k 5 "$limit" "$(program "$copy-counted")" visits
    job "bytes-$copy" timeout -k 5 "$limit" "$(program "$copy")" bytes
done
finish 4

bad=0
fail() {
    echo "FAIL: $*"
    bad=1
}

operations=$(wc -l <"$work/out/trace-before")
[ "$operations" -ge "$min_operations" ] || fail "only $operations operations"
if same_trace after; then
    echo "Host: $operations random operations, no difference"
else
    fail "the patched buffer behaves differently on the host"
fi
if [ "$images" = yes ]; then
    for copy in before after; do
        [ "$(tail -n 1 "$work/out/target-$copy")" = end ] || fail "the $copy image did not finish"
    done
    sums=$(grep -h '^operations|' "$work/out/target-before" "$work/out/target-after")
    if [ "$(sort -u <<<"$sums" | wc -l)" = 1 ] && [ "$(wc -l <<<"$sums")" = 2 ] &&
        grep -q "^operations|$operations|" <<<"$sums"; then
        echo "Target: the same operations, equal checksums (${sums##*|})"
    else
        fail "the patched buffer behaves differently on the target: $sums"
    fi
fi

# Rows of visits: visits|type|input|capacity|scans, points while filling|scans, points when full
echo
echo "Scans per 100 pushes and visited points per push, into a full buffer"
printf '%-17s %-28s %8s | %7s %7s | %7s %7s\n' type input capacity before "" after ""
paste -d '|' "$work/out/visits-before" "$work/out/visits-after" | awk -F '|' '
    $2 != $10 || $3 != $11 || $4 != $12 { exit 1 }
    { printf "%-17s %-28s %8d | %7.1f %7.1f | %7.1f %7.1f\n", $2, $3, $4, $7, $8, $15, $16 }'
# The patch must not touch the other types, and no input may cost more points.
awk -F '|' '
    FILENAME == ARGV[1] { filling[$2,$3,$4] = $6; full[$2,$3,$4] = $8; next }
    { n++; key = $2 SUBSEP $3 SUBSEP $4 }
    !(key in full) { print "FAIL: no row before:", $0; bad = 1 }
    $2 == "ring" && $6 + filling[key] != 0 { print "FAIL: visits while filling:", $0; bad = 1 }
    $2 != "ring" && $8 != full[key] { print "FAIL: another type changed:", $0; bad = 1 }
    $2 == "ring" && $8 > full[key] { print "FAIL: more visits:", $0; bad = 1 }
    $2 == "ring" && $3 == "rising x, random y" && $8 * 1.5 > full[key] {
        print "FAIL: no gain for a rising x:", $0; bad = 1 }
    END { if (n != 108) { print "FAIL: " n " rows, not 108"; bad = 1 } exit bad }
' "$work/out/visits-before" "$work/out/visits-after" || bad=1

if [ "$images" = yes ]; then
    echo
    echo "Emulated instructions per push, free space and full buffer"
    printf '%-28s %8s | %7s %7s | %7s %7s\n' input capacity before "" after ""
    paste -d '|' <(grep '^instructions|' "$work/out/target-before") \
        <(grep '^instructions|' "$work/out/target-after") |
        awk -F '|' '{ printf "%-28s %8d | %7d %7d | %7d %7d\n", $2, $3, $4, $5, $9, $10 }'
    for image in size-stream size-all; do
        for copy in before after; do
            size "$work/$copy/target-$target/$target/release/$image" |
                awk -v name="$image $copy" 'NR == 2 { print name ": " $1 + $2 " bytes of flash" }'
        done
    done
fi
echo
for copy in before after; do
    echo "PointRingBuffer<32> $copy: $(sed 's/.*|//' "$work/out/bytes-$copy") bytes on the host$(
        [ "$images" = no ] || sed -n 's/^bytes|\(.*\)/, \1 on the target/p' "$work/out/target-$copy"
    )"
done
[ "$bad" = 0 ] || exit 1
echo "Result: no difference, and fewer visited points"
