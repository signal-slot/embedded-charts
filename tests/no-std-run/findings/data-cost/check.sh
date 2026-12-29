#!/usr/bin/env bash
# Shows that the patches of this directory end the repeated scans of the median,
# of LTTB and of the streaming buffer, and that they change no result.
#
#   check.sh [--host-only] [--self-test] [<library tree>]
#
# <library tree> is a checkout of embedded-charts (default: the one that holds
# this directory). It is only read: copies under $TMPDIR are built without and
# with the patches. A patch that the tree has already is taken out of the copy
# "before". All expected values come from "before"; none is stored.
#
#   --host-only  no image sizes and no QEMU mps2-an385 (a Cortex-M3 running
#                thumbv6m code)
#   --self-test  only prove that the check fails: with damaged patch files, with
#                faults put into the patched code, and without a gain
#
# Environment: TMPDIR (required), RUN_TIMEOUT (seconds for one program, default
# 120), QEMU_SYSTEM_ARM.
#
# Exit status:
#   0  no difference, and no repeated scans (--self-test: everything noticed)
#   1  a difference, a repeated scan, a failed test, or a patch that does not
#      apply (--self-test: something was not noticed)
#   2  wrong usage, or a tool is missing
#   3  build error
#   4  a program failed or timed out, or a step of this script failed
set -Eeuo pipefail
export LC_ALL=C
trap 'echo "check.sh: line $LINENO failed" >&2; exit 4' ERR

here=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
parts=("$here/01-aggregation.patch" "$here/02-streaming.patch")
variant=$here/03-median-nan.with-part-1.patch
library_patch=$here/../library-patches/03-median-nan.patch
backends=(floating-point libm-math fixed-point integer-math cordic-math)
# The backend of the counts and of the image sizes
counted=libm-math
target=thumbv6m-none-eabi
# Fewer random cases than this prove nothing.
min_cases=100000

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
[ -f "$library_patch" ] || die "$library_patch is missing"
host=$(rustc -vV | sed -n 's/^host: //p')
arm=${QEMU_SYSTEM_ARM:-qemu-system-arm}
if [ "$images" = yes ]; then
    "$arm" -machine help 2>/dev/null | grep '^mps2-an385 ' >/dev/null ||
        die "$arm does not run or has no mps2-an385 machine (or use --host-only)"
    command -v size >/dev/null || die "size not found (binutils; or use --host-only)"
fi

work=$(mktemp -d "$TMPDIR/data-cost.XXXXXX")
work=$(cd "$work" && pwd)
trap 'rm -rf "$work"' EXIT
mkdir "$work/out" "$work/built"
# Settings from outside that would change what is built.
unset CARGO_BUILD_TARGET RUSTFLAGS CARGO_ENCODED_RUSTFLAGS CARGO_BUILD_RUSTFLAGS CARGO_TARGET_DIR
export CARGO_TERM_COLOR=never CARGO_INCREMENTAL=0 CARGO_BUILD_JOBS=2 CARGO_PROFILE_DEV_DEBUG=0

# make_copy <name> [<copy to start from>]: the library in <name>/lib, this
# program in <name>/program
make_copy() {
    mkdir -p "$work/$1/lib" "$work/$1/program"
    if [ $# = 2 ]; then
        cp -r "$work/$2/lib/." "$work/$1/lib"
    else
        (cd "$tree" && tar -c Cargo.toml README.md src tests/*.rs benches examples) |
            tar -x -C "$work/$1/lib"
        # Without the dev-dependencies: no SDL, and no `std` in the library
        awk '/^\[/ { skip = ($0 == "[dev-dependencies]") } !skip' \
            "$tree/Cargo.toml" >"$work/$1/lib/Cargo.toml"
        grep -q '^\[workspace\]' "$work/$1/lib/Cargo.toml" ||
            printf '\n[workspace]\n' >>"$work/$1/lib/Cargo.toml"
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
must_apply() {
    if ! apply "$@"; then
        cat "$work/out/apply.log"
        echo "FAIL: ${2##*/} does not apply to $tree"
        exit 1
    fi
}

# edit <copy> <file> <text> <replacement>: the text must be there exactly once,
# so that a changed library is noticed.
edit() {
    FROM=$3 TO=$4 perl -0pi -e '
        my $n = s/\Q$ENV{FROM}\E/$ENV{TO}/g;
        $n == 1 or do { print STDERR "check.sh: $n places, not 1: $ENV{FROM}\n"; print; exit 1 }
    ' "$work/$1/lib/$2"
}

# count_visits <copy>: every point that is read from the window adds 1.
count_visits() {
    local add='.inspect(|_| { crate::VISITS.fetch_add(1, core::sync::atomic::Ordering::Relaxed); })'
    printf '\n#[doc(hidden)]\n#[allow(missing_docs)]\npub static VISITS: core::sync::atomic::AtomicU32 = core::sync::atomic::AtomicU32::new(0);\n' \
        >>"$work/$1/lib/src/lib.rs"
    if grep -q 'older.iter().chain(newer).copied()' "$work/$1/lib/src/memory.rs"; then
        edit "$1" src/memory.rs 'older.iter().chain(newer).copied()' "older.iter().chain(newer).copied()$add"
    else
        edit "$1" src/memory.rs 'self.buffer[(start_idx + i) % N])' "self.buffer[(start_idx + i) % N])$add"
    fi
}

# At most as many jobs as processors. job <name> <command>...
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

# cargo_in <copy> <kind: host, target or test> <target directory> <arguments>...
cargo_in() {
    local copy=$1 kind=$2 dir=$3 options=()
    shift 3
    case $kind in
        # Only the images need link-time optimisation.
        host) options=(build --release --bin data-cost --target "$host") ;;
        target) options=(build --release --target "$target") ;;
        test) options=(test) ;;
    esac
    # The second variable overrides a shared build directory of the caller.
    export CARGO_TARGET_DIR=$dir CARGO_BUILD_BUILD_DIR=$dir
    if [ "$kind" = target ]; then export CARGO_PROFILE_RELEASE_LTO=true; else export CARGO_PROFILE_RELEASE_LTO=off; fi
    if [ "$kind" = test ]; then cd "$work/$copy/lib"; else cd "$work/$copy/program"; fi
    cargo "${options[@]}" --no-default-features "$@"
}

# Builds every dependency once, for the other builds to copy.
warm_up() {
    local kind
    for kind in "$@"; do
        if [ "$kind" = test ]; then
            job "warm-$kind" cargo_in before "$kind" "$work/warm-$kind" --no-run \
                --features floating-point,basic-charts,animations --test "$some_test"
        else
            job "warm-$kind" cargo_in before "$kind" "$work/warm-$kind" \
                --features "$(IFS=, && echo "${backends[*]}")"
        fi
    done
    finish 3
}

# build <copy> <backend> <host or target>: leaves built/<copy>-<backend>-<kind>
build() {
    local dir=$work/build-$1-$2-$3 triple=$host features=$2 bins=()
    cp -a "$work/warm-$3" "$dir"
    [ "$3" = host ] || triple=$target
    # The size of the images and the counts are for one backend only.
    if [ "$3" = target ]; then
        if [ "$2" = "$counted" ]; then features=$2,count; else bins=(--bin data-cost); fi
    fi
    if [[ $1 = *-counted ]]; then export RUSTFLAGS="--cfg counted"; fi
    (cargo_in "$1" "$3" "$dir" --features "$features" "${bins[@]}")
    mkdir "$work/built/$1-$2-$3"
    # Moved, so that a later step cannot find the program of a failed build
    find "$dir/$triple/release" -maxdepth 1 -type f ! -name '*.*' -exec mv -t "$work/built/$1-$2-$3" {} +
    rm -rf "$dir"
}
any_end() { timeout -k 5 "$limit" "$1" trace || true; }
program() { echo "$work/built/$1-$2-host/data-cost"; }

# same_trace <reference> <copy> <backend>: whether both do the same. Prints the
# first difference.
same_trace() {
    local a=$work/out/trace-$1-$3 b=$work/out/trace-$2-$3 line
    line=$(cmp "$a" "$b" 2>&1 | sed -n 's/.* line \([0-9]*\)$/\1/p') || true
    if [ -n "$line" ]; then
        sed -n "${line}{s/^/    $1: /p;q}" "$a"
        sed -n "${line}{s/^/    $2: /p;q}" "$b"
        return 1
    fi
    cmp -s "$a" "$b"
}

# The rows in which the repeated scans must be there before and gone after:
# <file before> <file after> <what>. The reads per point must stay the same when
# the size grows from the first to the last, and must have grown before.
gone() {
    paste -d '|' "$1" "$2" | awk -F '|' -v what="$3" '
        $2 != $6 || $3 != $7 { print "FAIL: the rows differ"; bad = 1; exit }
        $2 == "median to 16" || $2 == "lttb, second half NaN" || $2 == "lttb, all y NaN" ||
        $2 == "rising x, random y" || $2 == "rising x, constant y" || $2 == "constant x, random y" {
            if (!($2 in first)) { first[$2] = $3; from[$2] = $4; to[$2] = $8; n++ }
            size[$2] = $3; before[$2] = $4; after[$2] = $8
        }
        # A full scan now also looks for the order of x: see "What costs more"
        $1 == "visits" && $8 > 1.25 * $4 + 4 { print "FAIL: more points visited: " $0; bad = 1 }
        END {
            for (row in first) {
                printf "%s, %s, %d to %d points: before %.1f to %.1f, after %.1f to %.1f\n",
                    what, row, first[row], size[row], from[row], before[row], to[row], after[row]
                if (before[row] < 4 * from[row]) { print "FAIL: no repeated scan before: " row; bad = 1 }
                # The median halves a range, which grows with the logarithm
                if (after[row] > 2.5 * to[row] || after[row] * 2.5 > before[row]) {
                    print "FAIL: a repeated scan after: " row; bad = 1 }
            }
            if (n != 3) { print "FAIL: only " n " rows"; bad = 1 }
            exit bad
        }'
}

# before: without the patches; after: with both; part1 and part2: with one
make_copy before
for patch in "${parts[@]}"; do
    if apply before "$patch" --check; then
        echo "${patch##*/}: applies to $tree"
    elif apply before "$patch" --check --reverse; then
        apply before "$patch" --reverse
        echo "${patch##*/}: already in $tree"
    else
        cat "$work/out/apply.log"
        echo "FAIL: ${patch##*/} does not apply to $tree"
        exit 1
    fi
done
make_copy part1 before
must_apply part1 "${parts[0]}"
make_copy part2 before
must_apply part2 "${parts[1]}"
make_copy after part1
must_apply after "${parts[1]}"
# The two ways to repair the median of NaNs: without part 1, and with it
make_copy nan-before before
must_apply nan-before "$library_patch"
make_copy nan-after after
must_apply nan-after "$variant"
some_test=$(basename "$(find "$work/before/lib/tests" -maxdepth 1 -name 'aggregation*.rs' | sort | head -n 1)" .rs)

if [ "$self_test" = yes ]; then
    status=0
    missed() {
        echo "SELF-TEST FAILED: $*"
        status=1
    }
    # Damaged patch files: the whole script must fail on them.
    mkdir "$work/library-patches"
    cp "$library_patch" "$work/library-patches"
    for file in "${parts[@]}" "$variant"; do
        name=${file##*/}
        for damage in changed cut empty; do
            rm -rf "$work/finding"
            mkdir "$work/finding"
            cp -r "$here"/{*.patch,Cargo.toml,Cargo.lock,build.rs,memory.x,src,check.sh} "$work/finding"
            case $damage in
                changed) sed 's/^-\( *\)\([a-z/]\)/-\1x\2/' "$file" ;;
                cut) head -n 25 "$file" ;;
                empty) ;;
            esac >"$work/finding/$name"
            rc=0
            text=$(bash "$work/finding/check.sh" --host-only "$tree" 2>&1) || rc=$?
            if [ "$rc" = 1 ] && [[ $text == *"FAIL: $name does not apply"* ]]; then
                echo "noticed: $name, $damage"
            else
                missed "$name, $damage: status $rc"
            fi
        done
    done
    agg=src/data/aggregation.rs
    stream=src/data/streaming.rs
    # name | file | text in the patched code | replacement; "~" separates them
    faults=(
        "negative-order~$agg~bits ^ (((bits >> 31) as u32) >> 1) as i32~bits"
        "last-of-equals~$agg~points.iter().position(|p| rank(p) == lo)~points.iter().rposition(|p| rank(p) == lo)"
        "first-not-finite~$agg~Some(points[0]).filter(is_finite)~Some(points[0])"
        "previous-not-finite~$agg~if is_finite(&points[selected_idx]) {~if true {"
        "later-not-finite~$agg~while points.get(later_idx).is_some_and(|p| !is_finite(p)) {~while false {"
        "later-too-early~$agg~later_idx = later_idx.max(end_idx);~"
        "x-steps-back~$stream~added.is_some_and(|p| p.x >= b.max_x)~added.is_some()"
        "x-order-not-seen~$stream~is_valid(&p) && p.x >= last_x~is_valid(&p)"
        "highest-x-leaves~$stream~b.max_x = oldest.x;~"
        "early-end~$stream~if p.y == bound {~if p.y.is_finite() {"
        "half-a-nan~$stream~!point.x.is_nan() && !point.y.is_nan()~!point.x.is_nan()"
        "wrong-half-first~src/memory.rs~older.iter().chain(newer)~newer.iter().chain(older)"
    )
    for fault in "${faults[@]}"; do
        IFS='~' read -r name file from to <<<"$fault"
        make_copy "$name" after
        edit "$name" "$file" "$from" "$to"
    done
    make_copy before-counted before
    count_visits before-counted
    warm_up host
    job build-before build before "$counted" host
    job build-before-counted build before-counted "$counted" host
    for fault in "${faults[@]}"; do job "build-${fault%%~*}" build "${fault%%~*}" "$counted" host; done
    finish 3
    job "trace-before-$counted" timeout -k 5 "$limit" "$(program before "$counted")" trace
    job reads-before timeout -k 5 "$limit" "$(program before "$counted")" reads
    job visits-before timeout -k 5 "$limit" "$(program before-counted "$counted")" visits
    for fault in "${faults[@]}"; do
        # A fault may also panic: the lines up to then are compared.
        job "trace-${fault%%~*}-$counted" any_end "$(program "${fault%%~*}" "$counted")"
    done
    finish 4
    for fault in "${faults[@]}"; do
        name=${fault%%~*}
        if same_trace before "$name" "$counted" >/dev/null; then
            missed "fault $name"
        else
            echo "noticed: fault $name"
        fi
    done
    # Without the patches there is no gain.
    for what in "reads per point" "visits per push"; do
        rows=$work/out/${what%% *}-before
        if gone "$rows" "$rows" "$what" >/dev/null; then
            missed "no gain in $what"
        else
            echo "noticed: no gain in $what"
        fi
    done
    [ "$status" = 0 ] && echo "Result: everything was noticed"
    exit "$status"
fi

for copy in before after; do
    make_copy "$copy-counted" "$copy"
    count_visits "$copy-counted"
done
# The tests of the patches, also on the code without them
make_copy tests-before before
must_apply tests-before "${parts[0]}" --include='tests/*'
must_apply tests-before "${parts[1]}" --include='tests/*'
make_copy nan-missing after
must_apply nan-missing "$variant" --include='tests/*'

if [ "$images" = yes ]; then warm_up host test target; else warm_up host test; fi

# run_tests <copy> <arguments of cargo test>...
run_tests() {
    local copy=$1
    shift
    cp -a "$work/warm-test" "$work/build-test-$copy"
    # Cargo takes the library of two trees for the same one, and the patched
    # files are older than the build that was copied: build it again.
    CARGO_TARGET_DIR=$work/build-test-$copy CARGO_BUILD_BUILD_DIR=$work/build-test-$copy \
        cargo clean --manifest-path "$work/$copy/lib/Cargo.toml" -p embedded-charts
    cargo_in "$copy" test "$work/build-test-$copy" --no-fail-fast \
        --features floating-point,basic-charts,animations "$@"
}
job test-tests-before run_tests tests-before --test data_path_linear --test streaming_bounds_rising_x
job test-part1 run_tests part1 --test data_path_linear
job test-part2 run_tests part2 --test streaming_bounds_rising_x
job test-after run_tests after --lib --test data_path_linear --test streaming_bounds_rising_x
job test-nan-missing run_tests nan-missing --test aggregation_median_nan
job test-nan-after run_tests nan-after --test data_path_linear --test aggregation_median_nan
# Judged below: some of these must fail.
names=()

for copy in before after; do
    for backend in "${backends[@]}"; do
        [ "$images" = no ] || job "build-$copy-$backend-target" build "$copy" "$backend" target
        job "build-$copy-$backend" build "$copy" "$backend" host
    done
    job "build-$copy-counted" build "$copy-counted" "$counted" host
    job "build-nan-$copy" build "nan-$copy" "$counted" host
done
finish 3

for copy in before after; do
    for backend in "${backends[@]}"; do
        run=$(program "$copy" "$backend")
        job "trace-$copy-$backend" timeout -k 5 "$limit" "$run" trace
        job "sums-$copy-$backend" timeout -k 5 "$limit" "$run" sums
        [ "$images" = no ] || job "target-$copy-$backend" timeout -k 5 "$limit" "$arm" \
            -machine mps2-an385 -nographic -monitor none -serial none \
            -semihosting-config enable=on,target=native -icount shift=0 \
            -kernel "$work/built/$copy-$backend-target/data-cost"
    done
    run=$(program "$copy" "$counted")
    job "reads-$copy" timeout -k 5 "$limit" "$run" reads
    job "bytes-$copy" timeout -k 5 "$limit" "$run" bytes
    job "visits-$copy" timeout -k 5 "$limit" "$(program "$copy-counted" "$counted")" visits
    job "trace-nan-$copy-$counted" timeout -k 5 "$limit" "$(program "nan-$copy" "$counted")" trace
done
finish 4

bad=0
fail() {
    echo "FAIL: $*"
    bad=1
}

echo
echo "Regression tests"
# expect <copy> <0 or 1> <text>: the run ended so; every named test is listed
expect() {
    local got log=$work/out/test-$1
    got=$(<"$log.rc")
    if ! grep -q '^test result: ' "$log"; then
        tail -n 20 "$log.err"
        fail "$1: no test result"
    elif [ "$2" = 0 ] && [ "$got" = 0 ]; then
        echo "  pass: $3 ($(grep -c '^test .* ok$' "$log") tests)"
    elif [ "$2" = 1 ] && [ "$got" != 0 ]; then
        echo "  fail, as they should: $3"
    else
        grep '^test .*FAILED$' "$log" || true
        fail "$3: status $got"
    fi
}
expect tests-before 1 "tests of both parts without the patches"
failed=$(sed -n 's/^test \(.*\) \.\.\. FAILED$/\1/p' "$work/out/test-tests-before" | sort | tr '\n' ' ')
[ "$failed" = "lttb_reads_missing_values_a_bounded_number_of_times median_reads_each_point_a_bounded_number_of_times " ] ||
    fail "other tests fail without the patches: $failed"
expect part1 0 "part 1 alone"
expect part2 0 "part 2 alone"
expect after 0 "both parts, and the unit tests of the library"
expect nan-missing 1 "test of patch 03 with both parts"
expect nan-after 0 "tests of part 1 and of patch 03 with the variant"

echo
echo "Repeated scans"
gone "$work/out/reads-before" "$work/out/reads-after" "reads per point" || bad=1
gone "$work/out/visits-before" "$work/out/visits-after" "visits per push" || bad=1

echo
echo "Random cases"
cases=$(wc -l <"$work/out/trace-before-$counted")
[ "$cases" -ge "$min_cases" ] || fail "only $cases cases"
for backend in "${backends[@]}"; do
    if ! same_trace before after "$backend"; then
        fail "$backend: the patches change a result on the host"
        continue
    fi
    text="$cases on the host equal"
    if [ "$images" = yes ]; then
        for copy in before after; do
            [ "$(tail -n 1 "$work/out/target-$copy-$backend")" = end ] || fail "the $copy $backend image did not finish"
        done
        # backend|<type> and sum|<cases>|<any NaN>|<every bit>
        mapfile -t a < <(grep -E '^(backend|sum)\|' "$work/out/target-before-$backend")
        mapfile -t b < <(grep -E '^(backend|sum)\|' "$work/out/target-after-$backend")
        mapfile -t h <"$work/out/sums-after-$backend"
        if [ "${#h[@]}" = 2 ] && [ "${a[*]}" = "${b[*]}" ] && [ "${b[0]}" = "${h[0]}" ] &&
            [ "${b[1]%|*}" = "${h[1]%|*}" ]; then
            IFS='|' read -r _ small sum _ <<<"${b[1]}"
            text+=", the $small of the emulated run equal, and equal to the host ($sum)"
        else
            fail "$backend: the target differs: ${a[*]} / ${b[*]} / host ${h[*]}"
        fi
    fi
    echo "  $backend: $text"
done
# Every backend must have been the one asked for: five types
types=$(cat "$work"/out/sums-after-* | grep -c '^backend|' || true)
kinds=$(cat "$work"/out/sums-after-* | grep '^backend|' | sort -u | wc -l)
[ "$types/$kinds" = 5/5 ] || fail "$kinds different maths backends, not 5"
if ! same_trace nan-before nan-after "$counted"; then
    fail "the variant differs from library patch 03"
elif same_trace after nan-after "$counted" >/dev/null; then
    fail "the variant changes nothing"
else
    echo "  variant: $cases equal to library patch 03 without the parts"
fi

echo
echo "Reads of a coordinate per point (aggregation) and visited points per push into a full buffer"
printf '%-32s %6s %9s %9s\n' input points before after
paste -d '|' <(cat "$work"/out/{reads,visits}-before) <(cat "$work"/out/{reads,visits}-after) |
    awk -F '|' '{ printf "%-32s %6d %9.1f %9.1f\n", $2, $3, $4, $8 }'

if [ "$images" = yes ]; then
    echo
    echo "Emulated instructions, $counted"
    printf '%-32s %6s %9s %9s\n' aggregation points before after
    old=$work/out/target-before-$counted new=$work/out/target-after-$counted
    paste -d '|' <(grep '^aggregate|' "$old") <(grep '^aggregate|' "$new") |
        awk -F '|' '{ printf "%-32s %6d %9d %9d\n", $2, $3, $4, $8 }'
    printf '%-32s %6s | %6s %6s | %6s %6s | %6s %6s\n' "per push or point" size free "" full "" read ""
    paste -d '|' <(grep '^stream|' "$old") <(grep '^stream|' "$new") |
        awk -F '|' '{ printf "%-32s %6d | %6d %6d | %6d %6d | %6d %6d\n", $2, $3, $4, $10, $5, $11, $6, $12 }'
    echo
    echo "Flash of an image with one use, $counted"
    for image in size-median size-lttb size-stream; do
        for copy in before after; do
            size "$work/built/$copy-$counted-target/$image" | awk 'NR == 2 { print $1 + $2 }'
        done | xargs printf "  $image: %d -> %d bytes\n"
    done
fi

echo
echo "Sizes of public types"
for side in bytes target; do
    [ "$side" = bytes ] || [ "$images" = yes ] || continue
    where=host suffix=
    [ "$side" = bytes ] || where=target suffix=-$counted
    paste -d '|' <(grep '^bytes|' "$work/out/$side-before$suffix") <(grep '^bytes|' "$work/out/$side-after$suffix") |
        awk -F '|' -v where="$where" '
            { printf "  %s, %s: %d -> %d bytes\n", $2, where, $3, $6; if ($3 != $6) bad = 1; n++ }
            END { exit bad || n != 5 }' || fail "a public type changed its size"
done
echo
[ "$bad" = 0 ] || exit 1
echo "Result: no difference, and no repeated scans ($SECONDS s)"
