#!/usr/bin/env bash
# Shows that the area fill of a line chart depends on where the chart sits, and
# that fill-edge.patch cures it, with all five maths backends. Host only: no
# emulator, no device.
#
#   check.sh [--backend <name>]... [<library tree>]
#   check.sh --self-test
#
# <library tree> is a checkout of embedded-charts (default: the one that holds
# this directory). It is only read: two copies under $TMPDIR are built, one
# without and one with the patch, and tests/area_fill_place.rs of the patch runs
# in both.
#
#   --self-test  damage the patch in several ways and expect status 1 each time
#
# Environment: TMPDIR (required), RUN_TIMEOUT (seconds for one test program,
# default 120).
#
# Exit status:
#   0  the test fails without the patch and passes with it; or the fix is in the
#      library tree already, which is said, and the test passes there
#   1  the patch does not apply or does not help, or the test does not see the
#      fault
#   2  wrong usage, or a tool is missing
#   3  build error
#   4  a test program timed out
#   5  a step of this script failed
set -Eeuo pipefail
export LC_ALL=C
trap 'echo "check.sh: line $LINENO failed" >&2; exit 5' ERR

here=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
patch=${FILL_EDGE_PATCH:-$here/fill-edge.patch} # set by the self-test only
all=(floating-point libm-math fixed-point integer-math cordic-math)
test=area_fill_place

die() {
    echo "check.sh: $*" >&2
    exit 2
}

self_test=no
tree=
backends=()
while [ $# -gt 0 ]; do
    case $1 in
        --self-test) self_test=yes ;;
        --backend)
            [[ $# -ge 2 && " ${all[*]} " == *" $2 "* ]] || die "--backend needs one of: ${all[*]}"
            backends+=("$2")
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
[ -d "${TMPDIR:-}" ] || die "TMPDIR is not a directory; the copies and builds go there"
limit=${RUN_TIMEOUT:-120}
[[ $limit =~ ^[1-9][0-9]*$ ]] || die "RUN_TIMEOUT is not a positive number"
for tool in cargo git timeout; do
    command -v "$tool" >/dev/null || die "$tool not found"
done
tree=${tree:-$here/../../../..}
grep -qx 'name = "embedded-charts"' "$tree/Cargo.toml" 2>/dev/null ||
    die "$tree is not a checkout of embedded-charts"
tree=$(cd "$tree" && pwd)

# Everything is built in here: a second run has a directory of its own.
work=$(mktemp -d "$TMPDIR/fill-edge.XXXXXX")
trap 'rm -rf "$work"' EXIT

if [ "$self_test" = yes ]; then
    bad=0
    # refuses <name> <sed command>: a copy of the patch with one thing changed.
    # One backend is enough: the fill does not use the maths backend.
    refuses() {
        local rc=0
        sed "$2" "$patch" >"$work/$1.patch"
        ! cmp -s "$patch" "$work/$1.patch" || die "self-test: '$1' changes nothing in the patch"
        FILL_EDGE_PATCH=$work/$1.patch "${BASH_SOURCE[0]}" --backend "${backends[0]}" "$tree" \
            >"$work/$1.log" 2>&1 || rc=$?
        if [ "$rc" = 1 ]; then
            echo "ok    $1: refused: $(grep '^FAIL' "$work/$1.log" | head -n 1)"
        else
            echo "FAIL  $1: status $rc instead of 1"
            tail -n 5 "$work/$1.log"
            bad=1
        fi
    }
    refuses rounds-towards-zero \
        's/^+\( *\)curve_y = p1.y + (num.*/+\1curve_y = ((i64::from(p1.y) * dx + num) \/ dx) as i32;/'
    refuses product-in-i32 \
        's/^+\( *\)let num = .*/+\1let num = i64::from((x - p1.x) * (p2.y - p1.y));/'
    refuses other-context 's/^     \( *\)if p1.x == p2.x {/     \1if p1.x != p2.x {/'
    exit "$bad"
fi

# Settings from outside that would change what is built or where.
unset CARGO_BUILD_TARGET RUSTFLAGS CARGO_ENCODED_RUSTFLAGS CARGO_BUILD_RUSTFLAGS
export CARGO_TERM_COLOR=never CARGO_INCREMENTAL=0 CARGO_PROFILE_DEV_DEBUG=0

# apply <copy> [git apply options]. The ceiling keeps git from taking the copy
# for a part of a repository around it.
apply() {
    (cd "$work/$1" && GIT_CEILING_DIRECTORIES=$work git apply "${@:2}" "$patch") 2>>"$work/apply.log"
}

for copy in without with; do
    mkdir -p "$work/$copy/tests"
    (cd "$tree" && tar -c Cargo.toml Cargo.lock README.md src benches examples) | tar -x -C "$work/$copy"
    # Without dev-dependencies the test needs no SDL, and the library is built
    # without `std`, as on a small processor.
    awk '/^\[/ { skip = ($0 == "[dev-dependencies]") } !skip' "$tree/Cargo.toml" >"$work/$copy/Cargo.toml"
    grep -q '^\[workspace\]' "$work/$copy/Cargo.toml" || printf '\n[workspace]\n' >>"$work/$copy/Cargo.toml"
    if ! apply "$copy" "--include=tests/$test.rs" || [ ! -f "$work/$copy/tests/$test.rs" ]; then
        cat "$work/apply.log"
        echo "FAIL  $(basename "$patch") is damaged: the test cannot be taken from it"
        exit 1
    fi
done
copies=(without with)
if apply with '--include=src/*' && ! cmp -s "$work/without/src/chart/line.rs" "$work/with/src/chart/line.rs"; then
    echo "$(basename "$patch") applies to $tree"
else
    # Either the tree has the fix, or the patch is no good: the test tells.
    copies=(without)
fi

# build <copy>: the test programs of all backends, one after the other
build() {
    local copy=$1 b program dir=$work/target-$1 log
    for b in "${backends[@]}"; do
        log=$work/$copy-$b.build
        CARGO_TARGET_DIR=$dir CARGO_BUILD_BUILD_DIR=$dir cargo test --no-run \
            --manifest-path "$work/$copy/Cargo.toml" --no-default-features \
            --features "line,$b" --test "$test" >"$log" 2>&1 || { cat "$log"; return 1; }
        program=$(sed -n "s|^ *Executable tests/$test.rs (\(.*\))\$|\1|p" "$log")
        mv "$program" "$work/$copy-$b" || return 1
    done
}
declare -A pids
for copy in "${copies[@]}"; do
    build "$copy" >"$work/$copy.log" 2>&1 &
    pids[$copy]=$!
done
for copy in "${copies[@]}"; do
    wait "${pids[$copy]}" || {
        tail -n 40 "$work/$copy.log" >&2
        echo "check.sh: build error ($copy the patch)" >&2
        exit 3
    }
done

# run <copy> <backend>: prints "<failed tests>/<all tests>"
run() {
    local rc=0 out=$work/$1-$2.out
    timeout -k 5 "$limit" "$work/$1-$2" >"$out" 2>&1 </dev/null || rc=$?
    case $rc in
        0 | 101) ;; # 101: a test failed
        124 | 137) echo timeout && return ;;
        *) echo "status $rc" && return ;;
    esac
    echo "$(grep -c '^test .* \.\.\. FAILED$' "$out" || true)/$(grep -c '^test .* \.\.\. ' "$out" || true)"
}

failed=0
for b in "${backends[@]}"; do
    for copy in "${copies[@]}"; do
        result=$(run "$copy" "$b")
        case $result in
            timeout) echo "TIMEOUT $b, $copy the patch, after $limit s" && exit 4 ;;
            status*) echo "ERROR $b, $copy the patch: $result" && exit 5 ;;
        esac
        out=$work/$copy-$b.out
        broken=$(sed -n 's/^test \(.*\) \.\.\. FAILED$/\1/p' "$out" | sort | paste -sd ' ')
        if [ "$copy" = without ] && [ "${#copies[@]}" = 2 ]; then
            # Seen in any tree with the fault; the test of a line that turns
            # back fails too once smooth-fill-holes is in.
            if [[ " $broken " == *" a_rising_line_is_filled_alike_everywhere "* ]] &&
                [ "$(grep -c '^random_.*' <(tr ' ' '\n' <<<"$broken"))" = 3 ] &&
                [[ $broken != *overflow* ]]; then
                echo "ok    $b without the patch: $result tests fail: $broken"
            else
                echo "FAIL  $b without the patch: the test does not see the fault: ${broken:-nothing fails}"
                failed=1
            fi
        elif [ "$result" = 0/6 ]; then
            echo "ok    $b ${copy/without/as the tree is, without} the patch: all 6 tests pass"
        elif [ "${#copies[@]}" = 2 ]; then
            echo "FAIL  $b with the patch: $result tests fail: $broken"
            failed=1
        else
            cat "$work/apply.log"
            echo "FAIL  the patch does not apply to $tree, which still has the fault ($b)"
            exit 1
        fi
    done
done

if [ "$failed" != 0 ]; then
    echo "Result: the patch must not be used ($SECONDS s)"
elif [ "${#copies[@]}" = 2 ]; then
    echo "Result: the fault is in this tree, and the patch cures it ($SECONDS s)"
else
    echo "Result: the fix is already in this tree ($SECONDS s)"
fi
exit "$failed"
