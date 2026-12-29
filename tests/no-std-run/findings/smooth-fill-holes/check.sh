#!/usr/bin/env bash
# Shows the holes in the area under a smoothed line that turns back in x, and
# that fill-from-the-top.patch closes them.
#
#   check.sh [--patch <file>] [<library tree>]
#   check.sh --self-test
#
# <library tree> is a checkout of embedded-charts (default: the one that holds
# this directory). It is only read: two copies under $TMPDIR are built, one
# without and one with the patch, with each of the five maths backends. In both,
# the regression test runs on the host, and the pictures are drawn on the host
# and on QEMU mps2-an385: a Cortex-M3 running Cortex-M0 code (thumbv6m-none-eabi),
# not a board. Expected checksums come from the host build of the same copy.
#
#   --patch      another text of the fix, such as on-fill-cost.patch with a tree
#                it is made for; the test always comes from fill-from-the-top.patch
#   --self-test  damage the patch in several ways and expect status 1 each time
#
# Environment: TMPDIR (required), RUN_TIMEOUT (seconds for one program, default
# 120), QEMU_SYSTEM_ARM.
#
# Exit status:
#   0  the test fails without the patch and passes with it, and host and target
#      draw the same; or the fix is in the library tree already, which is said,
#      and the same checks pass on the tree as it is
#   1  the patch does not apply or does not help, or host and target differ
#   2  wrong usage, or a tool is missing
#   3  build error
#   4  a program timed out
#   5  a program or a step of this script failed
set -Eeuo pipefail
export LC_ALL=C
trap 'echo "check.sh: line $LINENO failed" >&2; exit 5' ERR

here=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
main_patch=$here/fill-from-the-top.patch
patch=$main_patch
test=smoothed_fill_turning_back
backends=(floating-point libm-math fixed-point integer-math cordic-math)
target=thumbv6m-none-eabi

die() {
    echo "check.sh: $*" >&2
    exit 2
}

self_test=no
tree=
while [ $# -gt 0 ]; do
    case $1 in
        --self-test) self_test=yes ;;
        --patch)
            [ -f "${2:-}" ] || die "--patch needs a file"
            patch=$(realpath "$2")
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
[ -n "${TMPDIR:-}" ] || die "TMPDIR is not set; the copies and builds go there"
[ -d "$TMPDIR" ] || die "TMPDIR is not a directory"
limit=${RUN_TIMEOUT:-120}
[[ $limit =~ ^[1-9][0-9]*$ ]] || die "RUN_TIMEOUT is not a positive number"
tree=${tree:-$here/../../../..}
grep -qx 'name = "embedded-charts"' "$tree/Cargo.toml" 2>/dev/null ||
    die "$tree is not a checkout of embedded-charts"
tree=$(cd "$tree" && pwd)
for tool in cargo git rustc size timeout; do
    command -v "$tool" >/dev/null || die "$tool not found"
done
arm=${QEMU_SYSTEM_ARM:-qemu-system-arm}
"$arm" -machine help 2>/dev/null | grep '^mps2-an385 ' >/dev/null ||
    die "$arm does not run or has no mps2-an385 machine"

# Everything is built in here: a second run has a directory of its own.
work=$(mktemp -d "$TMPDIR/smooth-fill-holes.XXXXXX")
trap 'rm -rf "$work"' EXIT
mkdir "$work/out"

if [ "$self_test" = yes ]; then
    bad=0
    # refuses <name> <sed command>: a copy of the patch with one thing changed
    refuses() {
        local rc=0 reason
        sed "$2" "$patch" >"$work/$1.patch"
        ! cmp -s "$patch" "$work/$1.patch" || die "self-test: '$1' changes nothing in the patch"
        "${BASH_SOURCE[0]}" --patch "$work/$1.patch" "$tree" >"$work/out/$1" 2>&1 || rc=$?
        reason=$(grep '^FAIL' "$work/out/$1" | head -n 1) || true
        if [ "$rc" = 1 ] && [ -n "$reason" ]; then
            echo "ok    $1: refused: ${reason#FAIL  }"
        else
            echo "FAIL  $1: status $rc instead of 1"
            tail -n 5 "$work/out/$1"
            bad=1
        fi
    }
    refuses cut-off "40,\$d"
    refuses other-context 's/^     \(.*\)Clip curve_y/     \1Cut curve_y/'
    refuses lowest-pass 's/^+\( *\)top = top\.min(/+\1top = top.max(/'
    refuses last-pass 's/^+\( *\)top = top\.min(\(.*\));$/+\1top = \2;/'
    exit "$bad"
fi

# Settings from outside that would change what is built or where.
unset CARGO_BUILD_TARGET RUSTFLAGS CARGO_ENCODED_RUSTFLAGS CARGO_BUILD_RUSTFLAGS
export CARGO_TERM_COLOR=never CARGO_INCREMENTAL=0 CARGO_PROFILE_DEV_DEBUG=0
host=$(rustc -vV | sed -n 's/^host: //p')

failed=0
bad() {
    echo "FAIL  $*"
    failed=1
}
finish() {
    echo
    echo "Result: $1 ($SECONDS s)"
    exit "$failed"
}

# apply <copy> <patch> [git apply options]. The ceiling keeps git from taking
# the copy for a part of a repository around it.
apply() {
    (cd "$work/$1/lib" && GIT_CEILING_DIRECTORIES=$work git apply "${@:3}" "$2") 2>>"$work/out/apply.log"
}

# make_copy <name>: the library in <name>/lib, with a counted area fill in
# <name>/counted, and this program in <name>/program
make_copy() {
    mkdir -p "$work/$1/lib/tests" "$work/$1/program"
    (cd "$tree" && tar -c Cargo.toml Cargo.lock README.md src benches examples) | tar -x -C "$work/$1/lib"
    # Without dev-dependencies the test needs no SDL, and the library is built
    # without `std`, as on a small processor.
    awk '/^\[/ { skip = ($0 == "[dev-dependencies]") } !skip' "$tree/Cargo.toml" >"$work/$1/lib/Cargo.toml"
    grep -q '^\[workspace\]' "$work/$1/lib/Cargo.toml" || printf '\n[workspace]\n' >>"$work/$1/lib/Cargo.toml"
    cp -r "$here"/{Cargo.lock,build.rs,memory.x,src} "$work/$1/program"
    awk '{ sub(/path = "\.\.\/\.\.\/\.\.\/\.\."/, "path = \"../lib\"") } 1' \
        "$here/Cargo.toml" >"$work/$1/program/Cargo.toml"
    grep -q 'path = "../lib"' "$work/$1/program/Cargo.toml"
    if ! apply "$1" "$main_patch" "--include=tests/$test.rs" || [ ! -f "$work/$1/lib/tests/$test.rs" ]; then
        cat "$work/out/apply.log"
        bad "$(basename "$main_patch") is damaged: the regression test cannot be taken from it"
        finish "the patch must not be used"
    fi
}

make_copy before
make_copy after
copies=(before after)
if apply after "$patch" '--include=src/*' && ! cmp -s "$work/before/lib/src/chart/line.rs" "$work/after/lib/src/chart/line.rs"; then
    echo "Patch: $(basename "$patch") applies to $tree"
else
    # Either the tree is fixed, in these or other words, or the patch is no
    # good. The regression test on the tree as it is tells which.
    copies=(before)
fi

# The program for the host is built against a third copy, whose area fill calls
# the counters of src/main.rs. The images and the test do not contain them.
count_in() {
    local line=$work/$1/counted/src/chart/line.rs
    cp -r "$work/$1/lib" "$work/$1/counted"
    awk '{ print }
        /^    fn draw_area_fill</ { here = 1 }
        here && /^    \{$/ {
            print "        #[allow(unsafe_code)]"
            print "        let screen_points = || {"
            print "            extern \"Rust\" { fn smooth_fill_holes_run(); fn smooth_fill_holes_point(); }"
            print "            unsafe { smooth_fill_holes_run() };"
            print "            screen_points().inspect(|_| unsafe { smooth_fill_holes_point() })"
            print "        };"
            here = 0; n++
        }
        END { exit n != 1 }' "$work/$1/lib/src/chart/line.rs" >"$line"
    cp -r "$work/$1/program" "$work/$1/counting"
    sed -i 's|path = "../lib"|path = "../counted"|' "$work/$1/counting/Cargo.toml"
}

# cargo_in <target directory> <cargo arguments>: the second variable overrides
# a build directory that the caller's cargo settings share between builds
cargo_in() {
    CARGO_TARGET_DIR=$1 CARGO_BUILD_BUILD_DIR=$1 cargo "${@:2}"
}

# The three kinds of build. Each has a target directory for all backends and is
# moved away before the next one.
build_test() {
    local copy=$1 b log program dir=$work/target-test-$1
    cargo_in "$dir" metadata --format-version 1 --manifest-path "$work/$copy/lib/Cargo.toml" >/dev/null || return 1
    for b in "${backends[@]}"; do
        log=$work/out/$copy-$b.test-build
        cargo_in "$dir" test --no-run --manifest-path "$work/$copy/lib/Cargo.toml" \
            --no-default-features --features "line,$b" --test "$test" >"$log" 2>&1 || { cat "$log"; return 1; }
        program=$(sed -n "s|^ *Executable tests/$test.rs (\(.*\))\$|\1|p" "$log")
        mv "$program" "$work/out/$copy-$b-test" || return 1
    done
}
build_pictures() {
    local copy=$1 b dir=$work/target-host-$1
    for b in "${backends[@]}"; do
        CARGO_PROFILE_RELEASE_LTO=off cargo_in "$dir" build --release --locked --target "$host" \
            --manifest-path "$work/$copy/counting/Cargo.toml" --no-default-features --features "$b" \
            --bin smooth-fill-holes || return 1
        mv "$dir/$host/release/smooth-fill-holes" "$work/out/$copy-$b-host" || return 1
    done
}
build_images() {
    local copy=$1 b p dir=$work/target-image-$1
    for b in "${backends[@]}"; do
        cargo_in "$dir" build --release --locked --target "$target" \
            --manifest-path "$work/$copy/program/Cargo.toml" --no-default-features --features "$b" || return 1
        for p in smooth-fill-holes size; do
            mv "$dir/$target/release/$p" "$work/out/$copy-$b-image-$p" || return 1
        done
    done
}

build() {
    case $1 in
        test) build_test "$2" ;;
        pictures) build_pictures "$2" ;;
        images) build_images "$2" ;;
    esac
}

# As many jobs at a time as there are processors.
slot() {
    while [ "$(jobs -rp | wc -l)" -ge "$(nproc)" ]; do wait -n || true; done
}
declare -A pids
export CARGO_BUILD_JOBS=2
for copy in "${copies[@]}"; do
    count_in "$copy"
    for kind in test pictures images; do
        slot
        { build "$kind" "$copy" || exit 1; } >"$work/out/$copy-$kind.log" 2>&1 &
        pids[$copy-$kind]=$!
    done
done
for name in "${!pids[@]}"; do
    if ! wait "${pids[$name]}"; then
        tail -n 40 "$work/out/$name.log" >&2
        echo "check.sh: build error ($name)" >&2
        exit 3
    fi
done

# start <name> <command>...: output to out/<name>, exit status to out/<name>.rc
start() {
    local name=$1
    shift
    slot
    {
        rc=0
        timeout -k 5 "$limit" "$@" >"$work/out/$name" 2>&1 </dev/null || rc=$?
        echo "$rc" >"$work/out/$name.rc"
    } &
}
machine=(-machine mps2-an385 -nographic -monitor none -serial none -semihosting-config "enable=on,target=native")
for copy in "${copies[@]}"; do
    for b in "${backends[@]}"; do
        start "$copy-$b.test" "$work/out/$copy-$b-test"
        start "$copy-$b.pictures" "$work/out/$copy-$b-host"
        start "$copy-$b.target" "$arm" "${machine[@]}" -kernel "$work/out/$copy-$b-image-smooth-fill-holes"
    done
done
wait

for copy in "${copies[@]}"; do
    for b in "${backends[@]}"; do
        for kind in test pictures target; do
            name=$copy-$b.$kind
            rc=$(<"$work/out/$name.rc")
            case $rc in
                0) ;;
                124 | 137)
                    echo "TIMEOUT $name after $limit s"
                    exit 4
                    ;;
                *)
                    # 101: the test program ran and a test failed
                    [ "$kind-$rc" != test-101 ] || continue
                    echo "ERROR $name: exit status $rc: $(tail -n 2 "$work/out/$name")"
                    exit 5
                    ;;
            esac
        done
    done
done

# verdict <copy> <backend>: "a_step_has_no_hole=ok ...", in the order of names
verdict() {
    sed -n 's/^test \([a-z_]*\) \.\.\. \(ok\|FAILED\)$/\1=\2/p' "$work/out/$1-$2.test" | sort | paste -sd ' '
}
step=a_step_has_no_hole
close=close_points_between_distant_ones_leave_no_hole
even=evenly_spaced_points_have_no_hole
faulty="$step=FAILED $close=FAILED $even=ok"
cured="$step=ok $close=ok $even=ok"

if [ "${#copies[@]}" = 1 ]; then
    for b in "${backends[@]}"; do
        if [ "$(verdict before "$b")" != "$cured" ]; then
            cat "$work/out/apply.log"
            bad "$(basename "$patch") does not apply to $tree, and the tree still has the fault ($b)"
            finish "the patch must not be used on this tree"
        fi
    done
    echo "The fix is already in $tree: the regression test passes there without the patch."
    echo "Only that tree is checked; there is nothing to apply."
    now=before
    declare -A label=([before]="the tree as it is")
else
    now=after
    declare -A label=([before]="without the patch" [after]="with it")
fi

provider() {
    case $1 in
        floating-point) echo FloatingPointBackend ;;
        libm-math) echo LibmBackend ;;
        fixed-point) echo FixedPointBackend ;;
        integer-math) echo IntegerBackend ;;
        cordic-math) echo CordicBackend ;;
    esac
}

for b in "${backends[@]}"; do
    if [ "$now" = after ]; then
        if [ "$(verdict before "$b")" = "$faulty" ]; then
            echo "ok    $b: without the patch 2 of 3 tests fail, the two with a turning curve"
        else
            bad "$b: without the patch: $(verdict before "$b")"
        fi
    fi
    if [ "$(verdict "$now" "$b")" = "$cured" ]; then
        echo "ok    $b: with the fix all 3 tests pass"
    else
        bad "$b: with the patch: $(verdict "$now" "$b")"
    fi

    for copy in "${copies[@]}"; do
        grep -v '^reads ' "$work/out/$copy-$b.pictures" >"$work/out/$copy-$b.expected"
        pictures=$(grep -c '^picture .* drawn=true ' "$work/out/$copy-$b.expected") || true
        if ! grep -q "^backend .*::$(provider "$b")\$" "$work/out/$copy-$b.expected" || [ "$pictures" != 24 ]; then
            echo "check.sh: $copy, $b: another maths backend, or $pictures of 24 pictures drawn" >&2
            exit 5
        fi
        if cmp -s "$work/out/$copy-$b.expected" "$work/out/$copy-$b.target"; then
            echo "ok    $b, ${label[$copy]}: $pictures frame checksums are the same on the host and on mps2-an385"
        else
            bad "$b, ${label[$copy]}: host and mps2-an385 differ: $(diff "$work/out/$copy-$b.expected" "$work/out/$copy-$b.target" | sed -n '2p;/^>/{p;q}' | paste -sd ' ')"
        fi
    done
    left=$(grep '^picture ' "$work/out/$now-$b.expected" | grep -cv ' holes=0$') || true
    if [ "$left" = 0 ]; then
        echo "ok    $b: no picture has a hole"
    else
        bad "$b: $left pictures have a hole: $(grep '^picture ' "$work/out/$now-$b.expected" | grep -v ' holes=0$' | head -n 1)"
    fi
    if [ "$now" = after ]; then
        # A picture without a hole must stay as it is.
        changed=$(paste -d ' ' "$work/out/before-$b.expected" "$work/out/after-$b.expected" |
            awk '$1 == "picture" && $6 == "holes=0" && $4 != $10 { printf " %s", $2 }')
        if [ -z "$changed" ]; then
            echo "ok    $b: pictures without a hole are unchanged"
        else
            bad "$b: the patch changes pictures that had no hole:$changed"
        fi
    fi
done

bytes() { size "$work/out/$1-$2-image-size" | awk 'NR == 2 { print $1 + $2 }'; }
if [ "$now" = after ]; then
    echo
    echo "Before -> after: hole pixels, and how often the fill reads the line (runs of its"
    echo "point iterator; points in all of them)"
    for b in "${backends[@]}"; do
        paste -d ' ' <(grep '^picture ' "$work/out/before-$b.pictures") <(grep '^picture ' "$work/out/after-$b.pictures") \
            <(grep '^reads ' "$work/out/before-$b.pictures") <(grep '^reads ' "$work/out/after-$b.pictures") |
            awk '{ gsub(/[a-z]+=/, ""); printf "%-24s %3d -> %d holes, %2d -> %2d runs, %4d -> %4d points\n", $2, $6, $12, $15, $19, $16, $20 }' \
                >"$work/out/$b.table"
        if [ "$b" = "${backends[0]}" ]; then
            echo "  $b"
            sed 's/^/    /' "$work/out/$b.table"
        elif cmp -s "$work/out/$b.table" "$work/out/${backends[0]}.table"; then
            echo "  $b: the same"
        else
            echo "  $b: the same but for"
            diff "$work/out/${backends[0]}.table" "$work/out/$b.table" | sed -n 's/^> /    /p' || true
        fi
    done
    echo
    echo "Flash of a $target image with one smoothed, filled line (text + data, bytes)"
    for b in "${backends[@]}"; do
        old=$(bytes before "$b")
        new=$(bytes after "$b")
        printf '  %-15s %d -> %d (%+d)\n' "$b" "$old" "$new" $((new - old))
    done
fi

if [ "$failed" != 0 ]; then
    finish "the patch must not be used"
elif [ "$now" = after ]; then
    finish "the fault is in this tree, and the patch cures it"
else
    finish "the fix is already in this tree"
fi
