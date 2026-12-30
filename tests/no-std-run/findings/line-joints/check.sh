#!/usr/bin/env bash
# Shows the open corners of wide lines, and that line-joints.patch (line, curve
# and stacked line charts) and scatter-joints.patch (scatter connection lines,
# on top of it) close them.
#
#   check.sh [--patch <file>] [--scatter <file>] [--backend <name>]... [<library tree>]
#   check.sh --self-test
#
# <library tree> is a checkout of embedded-charts (default: the one that holds
# this directory). It is only read. Copies of it under $TMPDIR are built: as it
# is, with the patch, and with both patches. In each, the regression tests run
# on the host, and 280 pictures are drawn on the host and on QEMU mps2-an385: a
# Cortex-M3 running Cortex-M0 code (thumbv6m-none-eabi), not a board. The
# expected checksums come from the host build of the same copy; none is stored.
# scripts/stack_usage.sh of the library tree must pass with the patches: one line
# chart must stay within its stack limit on an emulated Cortex-M33. It measures
# the floating-point backend, so it does not run for another --backend.
#
#   --patch      another text of the fix, such as on-941920c.patch for a tree
#                with that commit; its test always comes from line-joints.patch
#   --scatter    another text of the extension; its test always comes from
#                scatter-joints.patch
#   --backend    only this maths backend (default: all five)
#   --self-test  check the patches as they are, which must give status 0, then
#                damage them in several ways and expect status 1 each time
#
# Environment: TMPDIR (required), RUN_TIMEOUT (seconds for one program, default
# 120), QEMU_SYSTEM_ARM.
#
# Exit status:
#   0  the tests fail without the patches and pass with them, host and target
#      draw the same, and the stack limit holds; or a fix is in the library tree
#      already, which is said, and the same checks pass on the tree as it is
#   1  a patch does not apply, build or help, or needs too much stack, or host
#      and target differ
#   2  wrong usage, or a tool is missing
#   3  build error
#   4  a program timed out
#   5  a program or a step of this script failed
set -Eeuo pipefail
export LC_ALL=C
trap 'echo "check.sh: line $LINENO failed" >&2; exit 5' ERR

here=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
line_patch=$here/line-joints.patch
scatter_patch=$here/scatter-joints.patch
patch=$line_patch
extension=$scatter_patch
all=(floating-point libm-math fixed-point integer-math cordic-math)
backends=()
target=thumbv6m-none-eabi
pictures=280

die() {
    echo "check.sh: $*" >&2
    exit 2
}

self_test=no
tree=
while [ $# -gt 0 ]; do
    case $1 in
        --self-test) self_test=yes ;;
        --patch | --scatter)
            [ -f "${2:-}" ] || die "$1 needs a file"
            if [ "$1" = --patch ]; then patch=$(realpath "$2"); else extension=$(realpath "$2"); fi
            shift
            ;;
        --backend)
            [[ -n "${2:-}" && " ${all[*]} " == *" $2 "* ]] || die "--backend needs one of: ${all[*]}"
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
for machine in mps2-an385 mps2-an505; do
    "$arm" -machine help 2>/dev/null | grep "^$machine " >/dev/null ||
        die "$arm does not run or has no $machine machine"
done

# Everything is built in here: a second run has a directory of its own.
work=$(mktemp -d "$TMPDIR/line-joints.XXXXXX")
trap 'rm -rf "$work"' EXIT
mkdir "$work/out"

if [ "$self_test" = yes ]; then
    # A patch that is refused as it is would make every damaged one look caught.
    if ! "${BASH_SOURCE[0]}" --patch "$patch" --scatter "$extension" \
        --backend floating-point "$tree" >"$work/out/undamaged" 2>&1; then
        echo "FAIL  the patches as they are do not pass, so damage cannot be told:"
        { grep '^FAIL' "$work/out/undamaged" || tail -n 5 "$work/out/undamaged"; } | sed 's/^/      /'
        exit 1
    fi
    echo "ok    undamaged: the patches as they are pass"
    # Two at a time: each of them builds with several processes.
    # refuses <name> <patch|scatter> <sed command> [<text>]: one thing changed in
    # a patch; a line that begins with FAIL must have the text
    refuses() {
        local from=$patch
        [ "$2" = patch ] || from=$extension
        while [ "$(jobs -rp | wc -l)" -ge 2 ]; do wait -n || true; done
        sed "$3" "$from" >"$work/$1.patch"
        ! cmp -s "$from" "$work/$1.patch" || die "self-test: '$1' changes nothing in the patch"
        judge_refusal "$@" &
    }
    judge_refusal() {
        local rc=0 reason
        "${BASH_SOURCE[0]}" --patch "$patch" --scatter "$extension" "--$2" "$work/$1.patch" \
            --backend floating-point "$tree" >"$work/out/$1" 2>&1 || rc=$?
        reason=$(grep '^FAIL' "$work/out/$1" | grep -m 1 -e "${4:-}") || true
        if [ "$rc" = 1 ] && [ -n "$reason" ]; then
            echo "ok    $1: refused: ${reason#FAIL  }"
        else
            echo "FAIL  $1: status $rc instead of 1, or for another reason"
            tail -n 5 "$work/out/$1"
            touch "$work/out/self-test-failed"
        fi
    }
    refuses cut-off patch "80,\$d"
    refuses other-context patch 's/^     \(.*\)A smoothed/     \1/; s/^         let Some(mut p1) = /         let Some(mut q1) = /'
    refuses inner-side patch 's/^+\(.*\)(d1\.0 \* d2\.1 - d1\.1 \* d2\.0)/+\1(d1.1 * d2.0 - d1.0 * d2.1)/'
    refuses half-width patch 's/^+\(.*\)i64::from(width\.min(255))/+\1i64::from(width \/ 2)/'
    refuses repeated-point patch 's/^+\( *\)if p1 != p2 {/+\1if true {/'
    # What the patch had at first: the same pictures, but too much stack.
    refuses triangle patch 's/^+    fill_triangle(\[at, c1, c2\], color, target)$/+    use embedded_graphics::primitives::{PrimitiveStyle, Triangle}; Triangle::new(at, c1, c2).into_styled(PrimitiveStyle::with_fill(color)).draw(target)/' \
        'stack_usage.sh ends with status 1: FAIL: line32 peak stack'
    refuses far-corner patch 's/^+\(.*FARTHEST: u32 = i32::MAX as u32\) - 256;/+\1;/'
    refuses edge-rounding patch 's/^+\(.*\)-length < twice/+\1-length <= twice/'
    refuses scatter-cut-off scatter "40,\$d"
    refuses scatter-dash-gap scatter 's/^+\(.*\)from_screen\.is_some() && on_dash;/+\1on_dash || from_screen.is_some();/'
    wait
    [ ! -e "$work/out/self-test-failed" ] || exit 1
    exit 0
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

# make_copy <name>: the library in <name>/lib and this program in <name>/program
make_copy() {
    local text
    mkdir -p "$work/$1/lib/tests" "$work/$1/program"
    (cd "$tree" && tar -c Cargo.toml Cargo.lock README.md src benches examples) | tar -x -C "$work/$1/lib"
    # Without dev-dependencies the tests need no SDL, and the library is built
    # without `std`, as on a small processor.
    awk '/^\[/ { skip = ($0 == "[dev-dependencies]") } !skip' "$tree/Cargo.toml" >"$work/$1/lib/Cargo.toml"
    grep -q '^\[workspace\]' "$work/$1/lib/Cargo.toml" || printf '\n[workspace]\n' >>"$work/$1/lib/Cargo.toml"
    cp -r "$here"/{Cargo.lock,build.rs,memory.x,src} "$work/$1/program"
    awk '{ sub(/path = "\.\.\/\.\.\/\.\.\/\.\."/, "path = \"../lib\"") } 1' \
        "$here/Cargo.toml" >"$work/$1/program/Cargo.toml"
    grep -q 'path = "../lib"' "$work/$1/program/Cargo.toml"
    for text in "$line_patch" "$scatter_patch"; do
        if ! apply "$1" "$text" '--include=tests/*' ||
            [ ! -f "$work/$1/lib/tests/$(basename "$text" -joints.patch)_joints.rs" ]; then
            cat "$work/out/apply.log"
            bad "$(basename "$text") is damaged: the regression test cannot be taken from it"
            finish "the patch must not be used"
        fi
    done
}
# changed <copy>: whether a patch changed the library there
changed() { ! diff -rq "$work/before/lib/src" "$work/$1/lib/src" >/dev/null; }

make_copy before
copies=(before)
if make_copy patched && apply patched "$patch" '--include=src/*' && changed patched; then
    copies+=(patched)
    echo "Patch: $(basename "$patch") applies to $tree"
fi
# The extension goes on top of the patch, or of a tree that has the fix.
base=${copies[-1]}
make_copy both
rm -r "$work/both/lib/src"
cp -r "$work/$base/lib/src" "$work/both/lib/src"
if apply both "$extension" '--include=src/*' && ! diff -rq "$work/$base/lib/src" "$work/both/lib/src" >/dev/null; then
    copies+=(both)
    echo "Extension: $(basename "$extension") applies on top"
fi
now=${copies[-1]}
joint=$work/$now/lib/src/chart/joint.rs
declare -A label=([before]="as it is" [patched]="with the patch" [both]="with the extension")

# As many programs at a time as there are processors.
slot() {
    while [ "$(jobs -rp | wc -l)" -ge "$(nproc)" ]; do wait -n || true; done
}
# cargo_in <target directory> <cargo arguments>: the second variable overrides
# a build directory that the caller's cargo settings share between builds
cargo_in() {
    CARGO_TARGET_DIR=$1 CARGO_BUILD_BUILD_DIR=$1 cargo "${@:2}"
}

# build_host <copy>: the regression tests and the pictures, with overflow checks
build_host() {
    local copy=$1 b t log program dir=$work/target-host-$1
    cargo_in "$dir" metadata --format-version 1 --manifest-path "$work/$copy/lib/Cargo.toml" >/dev/null || return 1
    for b in "${backends[@]}"; do
        log=$work/out/$copy-$b.tests-build
        cargo_in "$dir" test --no-run --target "$host" --manifest-path "$work/$copy/lib/Cargo.toml" \
            --no-default-features --features "line,scatter,stacked-lines,$b" \
            --test line_joints --test scatter_joints >"$log" 2>&1 || { cat "$log"; return 1; }
        for t in line scatter; do
            program=$(sed -n "s|^ *Executable tests/${t}_joints.rs (\(.*\))\$|\1|p" "$log")
            mv "$program" "$work/out/$copy-$b-test-$t" || return 1
        done
        cargo_in "$dir" build --locked --target "$host" --manifest-path "$work/$copy/program/Cargo.toml" \
            --no-default-features --features "$b" --bin line-joints --bin cost || return 1
        mv "$dir/$host/debug/line-joints" "$work/out/$copy-$b-host" || return 1
        mv "$dir/$host/debug/cost" "$work/out/$copy-$b-calls" || return 1
    done
    # The unit tests of the joint, which has no maths backend in it.
    [ "$copy" = "$now" ] || return 0
    log=$work/out/unit-build
    cargo_in "$dir" test --no-run --target "$host" --manifest-path "$work/$copy/lib/Cargo.toml" \
        --no-default-features --features "line,scatter,stacked-lines,${backends[0]}" \
        --lib >"$log" 2>&1 || { cat "$log"; return 1; }
    program=$(sed -n 's|^ *Executable unittests src/lib.rs (\(.*\))$|\1|p' "$log")
    mv "$program" "$work/out/unit-test" || return 1
}
# build_images <copy>: as in a firmware, optimised for size. The extension
# changes nothing that the image with one line chart contains.
build_images() {
    local copy=$1 b p dir=$work/target-images-$1
    local -a programs=(line-joints cost)
    [ "$copy" != both ] || programs=(line-joints)
    for b in "${backends[@]}"; do
        cargo_in "$dir" build --release --locked --target "$target" \
            --manifest-path "$work/$copy/program/Cargo.toml" --no-default-features --features "$b" \
            "${programs[@]/#/--bin=}" || return 1
        for p in "${programs[@]}"; do
            mv "$dir/$target/release/$p" "$work/out/$copy-$b-image-$p" || return 1
        done
    done
}
# build_copy <host|images> <copy>
build_copy() {
    case $1 in
        host) build_host "$2" ;;
        images) build_images "$2" ;;
    esac
}
# build <host|images>: every copy. The first one builds the dependencies, and
# the others start from its target directory, without what was made of the
# library and this program: cargo would take that for up to date.
build() {
    local kind=$1 copy pid
    local -a pids=()
    build_copy "$kind" before || return 1
    for copy in "${copies[@]:1}"; do
        cp -a "$work/target-$kind-before" "$work/target-$kind-$copy" || return 1
        find "$work/target-$kind-$copy" -depth \( -name '*embedded[-_]charts*' -o -name '*line[-_]joints*' \
            -o -name '*scatter_joints*' -o -name 'cost*' \) -exec rm -r {} + || return 1
        { build_copy "$kind" "$copy" || { echo "$copy" >"$work/out/broken-$kind"; exit 1; }; } \
            >"$work/out/build-$kind-$copy.log" 2>&1 &
        pids+=($!)
    done
    for pid in "${pids[@]}"; do
        wait "$pid" || { cat "$work/out/build-$kind-"*.log; return 1; }
    done
}
# start_build <kind>, wait_build <kind>: the first runs in the background
declare -A building=()
start_build() {
    { build "$1" || exit 1; } >"$work/out/build-$1.log" 2>&1 &
    building[$1]=$!
}
wait_build() {
    if ! wait "${building[$1]}"; then
        tail -n 40 "$work/out/build-$1.log" >&2
        wait
        # The tree as it is was built before: then it is the patch.
        if [ -f "$work/out/broken-$1" ]; then
            bad "the library does not build ${label[$(<"$work/out/broken-$1")]}"
            finish "the patches must not be used"
        fi
        echo "check.sh: build error ($1)" >&2
        exit 3
    fi
}

# The stack limit, with the script of the library tree, in a copy of its own.
stack_pid=
start_stack() {
    [[ " ${backends[*]} " = *" floating-point "* ]] || return 0
    local dir=$work/stack
    mkdir -p "$dir/scripts" "$dir/tests"
    cp -r "$work/$now/lib/"{Cargo.toml,Cargo.lock,README.md,src,benches,examples} "$dir"
    cp "$tree/scripts/stack_usage.sh" "$dir/scripts"
    (cd "$tree/tests/stack-usage" && tar -c --exclude=./target .) |
        (mkdir "$dir/tests/stack-usage" && tar -x -C "$dir/tests/stack-usage")
    {
        rc=0
        CARGO_TARGET_DIR=$dir/tests/stack-usage/target QEMU_SYSTEM_ARM=$arm \
            "$dir/scripts/stack_usage.sh" >"$work/out/stack" 2>&1 </dev/null || rc=$?
        echo "$rc" >"$work/out/stack.rc"
    } &
    stack_pid=$!
}
judge_stack() {
    if [ -z "$stack_pid" ]; then
        echo "note  scripts/stack_usage.sh did not run: it measures floating-point only"
        return
    fi
    wait "$stack_pid"
    local rc used over
    rc=$(<"$work/out/stack.rc")
    used=$(sed -n 's/^| line32: [^|]*| ok=true | \([0-9]*\) |.*| \([0-9]*\)\/[0-9a-f]* |$/\1 of \2 bytes/p' "$work/out/stack")
    over=$(grep '^FAIL: ' "$work/out/stack" | paste -sd ' ') || true
    if [ "$rc" = 0 ] && [ -n "$used" ]; then
        echo "ok    ${label[$now]}: scripts/stack_usage.sh passes: line32 needs $used of stack on mps2-an505"
    elif [ -n "$over" ]; then
        bad "${label[$now]}: scripts/stack_usage.sh ends with status $rc: $over"
    else
        tail -n 20 "$work/out/stack" >&2
        echo "check.sh: scripts/stack_usage.sh did not measure line32 (status $rc)" >&2
        exit 5
    fi
}

# start <name> <command>...: output to out/<name>, exit status to out/<name>.rc
declare -A started=()
start() {
    local name=$1
    shift
    slot
    {
        rc=0
        timeout -k 5 "$limit" "$@" >"$work/out/$name" 2>"$work/out/$name.err" </dev/null || rc=$?
        echo "$rc" >"$work/out/$name.rc"
    } &
    started[$name]=$!
}
# Waits for all of them and judges their exit status.
collect() {
    local name rc
    for name in "${!started[@]}"; do
        wait "${started[$name]}"
        rc=$(<"$work/out/$name.rc")
        case $rc in
            0) ;;
            124 | 137)
                echo "TIMEOUT $name after $limit s"
                exit 4
                ;;
            *)
                # 101: the test program ran and a test failed
                [[ $name-$rc != *.tests-*-101 ]] || continue
                echo "ERROR $name: exit status $rc: $(cat "$work/out/$name" "$work/out/$name.err" | tail -n 2)"
                exit 5
                ;;
        esac
    done
    started=()
}

# The host programs and the images at the same time, but for a single backend
# the images only if the tests give a reason to.
[ "${#backends[@]}" = 1 ] || { start_build images; start_stack; }
start_build host
wait_build host
for copy in "${copies[@]}"; do
    for b in "${backends[@]}"; do
        for t in line scatter; do
            start "$copy-$b.tests-$t" "$work/out/$copy-$b-test-$t"
        done
    done
done
start unit.tests-joint "$work/out/unit-test" chart::joint::
collect

# verdict <copy> <backend> <line|scatter>: "open", "closed", or what it is instead
verdict() {
    local got straight
    got=$(sed -n 's/^test \([a-z_]*\) \.\.\. \(ok\|FAILED\)$/\1=\2/p' "$work/out/$1-$2.tests-$3" | sort | paste -sd ' ')
    straight=a_straight_line_gets_no_joint
    [ "$3" = line ] || straight=a_straight_connection_gets_no_joint
    if [[ $got == *"$straight=ok"* && $(tr ' ' '\n' <<<"$got" | wc -l) = 4 ]]; then
        [[ $got == *FAILED* ]] || { echo closed; return; }
        [ "$(grep -o FAILED <<<"$got" | wc -l)" != 3 ] || { echo open; return; }
    fi
    echo "${got:-no test ran}"
}

# What the tree itself needs. A patch that is left out must not be needed.
for t in line scatter; do
    text=$patch copy=patched
    [ "$t" = line ] || { text=$extension copy=both; }
    [[ " ${copies[*]} " != *" $copy "* ]] || continue
    for b in "${backends[@]}"; do
        if [ "$(verdict "$now" "$b" "$t")" != closed ]; then
            cat "$work/out/apply.log"
            bad "$(basename "$text") does not apply to $tree, and the tree still has the fault ($b: $(verdict "$now" "$b" "$t"))"
            wait
            finish "the patch must not be used on this tree"
        fi
    done
    echo "The $t chart fix is already in $tree: its regression test passes there"
    echo "without $(basename "$text"). There is nothing to apply for it."
done

for b in "${backends[@]}"; do
    for copy in "${copies[@]}"; do
        for t in line scatter; do
            want=closed
            # Without its patch, a fault that the patch is for must show.
            if [ "$t" = line ]; then
                [[ $copy != before || " ${copies[*]} " != *" patched "* ]] || want=open
            else
                [[ $copy = both || " ${copies[*]} " != *" both "* ]] || want=open
            fi
            got=$(verdict "$copy" "$b" "$t")
            if [ "$got" != "$want" ]; then
                bad "$b, ${label[$copy]}: ${t}_joints should find corners $want: $got"
            elif [ "$want" = open ]; then
                echo "ok    $b, ${label[$copy]}: ${t}_joints fails, 3 of 4 tests"
            else
                echo "ok    $b, ${label[$copy]}: ${t}_joints passes, all 4 tests"
            fi
        done
    done
done
[ "$failed" = 0 ] || { wait; finish "the patches must not be used"; }
units=$(sed -n 's/^test result: ok\. \([1-9][0-9]*\) passed.*/\1/p' "$work/out/unit.tests-joint")
if [ -n "$units" ]; then
    echo "ok    ${label[$now]}: $units unit tests of joint.rs pass, with overflow checks"
elif [ -f "$joint" ]; then
    bad "${label[$now]}: the unit tests of joint.rs fail or are missing: $(grep -m 1 '^test .*FAILED' "$work/out/unit.tests-joint" || echo none ran)"
else
    echo "note  ${label[$now]}: there is no src/chart/joint.rs, so its unit tests did not run"
fi
if [ "$failed" != 0 ]; then
    [ -n "$stack_pid" ] || start_stack
    judge_stack
    wait
    finish "the patches must not be used"
fi

[ -n "${building[images]:-}" ] || { start_build images; start_stack; }
wait_build images
machine=(-machine mps2-an385 -nographic -monitor none -serial none -semihosting-config "enable=on,target=native")
for copy in "${copies[@]}"; do
    for b in "${backends[@]}"; do
        start "$copy-$b.pictures" "$work/out/$copy-$b-host"
        start "$copy-$b.target" "$arm" "${machine[@]}" -kernel "$work/out/$copy-$b-image-line-joints"
        [ "$copy" = both ] || start "$copy-$b.cost" "$arm" "${machine[@]}" -kernel "$work/out/$copy-$b-image-cost"
        [ "$copy" = both ] || start "$copy-$b.calls" "$work/out/$copy-$b-calls"
    done
done
collect

provider() {
    case $1 in
        floating-point) echo FloatingPointBackend ;;
        libm-math) echo LibmBackend ;;
        fixed-point) echo FixedPointBackend ;;
        integer-math) echo IntegerBackend ;;
        cordic-math) echo CordicBackend ;;
    esac
}

echo
for b in "${backends[@]}"; do
    for copy in "${copies[@]}"; do
        # The host line ends with the open pixels, which the image does not count.
        sed 's/ open=.*//' "$work/out/$copy-$b.pictures" >"$work/out/$copy-$b.expected"
        n=$(grep -c '^picture .* drawn=true ' "$work/out/$copy-$b.expected") || true
        if ! grep -q "^backend .*::$(provider "$b")\$" "$work/out/$copy-$b.expected" || [ "$n" != "$pictures" ]; then
            echo "check.sh: $copy, $b: another maths backend, or $n of $pictures pictures drawn" >&2
            exit 5
        fi
        if cmp -s "$work/out/$copy-$b.expected" "$work/out/$copy-$b.target"; then
            echo "ok    $b, ${label[$copy]}: $n frame checksums are the same on the host and on mps2-an385"
        else
            bad "$b, ${label[$copy]}: host and mps2-an385 differ: $(diff "$work/out/$copy-$b.expected" "$work/out/$copy-$b.target" | sed -n '2p;/^>/{p;q}' | paste -sd ' ')"
        fi
    done
    left=$(grep -c ' open=[1-9]' "$work/out/$now-$b.pictures") || true
    if [ "$left" = 0 ]; then
        echo "ok    $b, ${label[$now]}: no picture has an open corner"
    else
        bad "$b, ${label[$now]}: $left pictures have an open corner: $(grep -m 1 ' open=[1-9]' "$work/out/$now-$b.pictures")"
    fi
    # Strokes of one and two pixels get no joint.
    narrow=$(diff <(grep '/w[12] ' "$work/out/before-$b.expected") <(grep '/w[12] ' "$work/out/$now-$b.expected") | grep -c '^>') || true
    if [ "$narrow" = 0 ]; then
        echo "ok    $b, ${label[$now]}: widths 1 and 2 are unchanged"
    else
        bad "$b, ${label[$now]}: $narrow pictures of width 1 or 2 changed"
    fi
done
judge_stack

# table <backend>: pictures with an open corner and their most open pixels, for
# each kind and copy, then how many pictures the patches change
table() {
    local copy
    for copy in "${copies[@]}"; do
        sed 's/^/before /' "$work/out/before-$1.pictures"
        sed "s/^/$copy /" "$work/out/$copy-$1.pictures"
    done | awk -v copies="${copies[*]}" '
        $2 != "picture" { next }
        $1 == "before" { was[$3] = $5; }
        { sub(/open=/, "", $7); split($3, p, "/"); k = p[1]
          if (!((k, $1, $3) in done)) {
              done[k, $1, $3] = 1; if (!(k in seen)) { seen[k] = 1; name[++n] = k }
              total[k, $1]++
              if ($7 == "-") none[k] = 1
              if ($7 + 0 > 0) { open[k, $1]++; if ($7 + 0 > most[k, $1]) most[k, $1] = $7 + 0 }
              if ($5 != was[$3]) changed[k, $1]++
          } }
        END { c = split(copies, copy, " ")
            for (i = 1; i <= n; i++) {
                printf "%-16s", name[i]
                for (j = 1; j <= c; j++) {
                    if (none[name[i]]) s = "not judged"
                    else s = sprintf("%d of %d, up to %d px", open[name[i], copy[j]], total[name[i], copy[j]], most[name[i], copy[j]])
                    if (j > 1) s = s sprintf(" (%d changed)", changed[name[i], copy[j]])
                    printf " | %-34s", s
                }
                print ""
            } }'
}
echo
echo "Pictures with open corners (columns: ${copies[*]}; changed: other pixels than in the first column)"
for b in "${backends[@]}"; do
    table "$b" >"$work/out/$b.table"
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
echo "A $target image that draws one line chart: flash (text + data), and peak stack"
echo "of the draw call at line width 1 and 6, in bytes, on the emulated processor;"
echo "calls of the display and pixels in them, at width 1 and 6, counted on the host"
for b in "${backends[@]}"; do
    for copy in "${copies[@]}"; do
        [ "$copy" != both ] || continue
        printf '  %-15s %-19s flash %6d  stack %s  calls %s\n' "$b" "${label[$copy]}" \
            "$(size "$work/out/$copy-$b-image-cost" | awk 'NR == 2 { print $1 + $2 }')" \
            "$(awk '$1 == "stack" { printf "%s%d", s, $2; s = " / " }' "$work/out/$copy-$b.cost")" \
            "$(awk '{ printf "%s%d (%d px)", s, $2, $4; s = " / " }' "$work/out/$copy-$b.calls")"
    done
done

if [ "$failed" != 0 ]; then
    finish "the patches must not be used"
elif [ "$now" = before ]; then
    finish "both fixes are already in this tree"
else
    finish "the fault is in this tree, and the patches close the corners"
fi
