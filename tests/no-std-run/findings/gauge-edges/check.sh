#!/usr/bin/env bash
# Shows that gauge arcs and needles miss their place, and that the two patches
# of this directory put them there.
#
#   check.sh [--backend <name>]... [--cost] [--stack] [<commit>]
#
# <commit> is the library to check (default: HEAD). Its committed tree is copied
# three times: as it is, with patch 1, and with patches 1 and 2. In each copy
# and with each maths backend (default: all five) it runs the patches'
# regression test, once with the test of the patch but without its source
# change, the library's test of long sweeps and NaN, which patch 2 changes, and
# the gauge part of ../display-size, which judges the picture.
#
#   --cost   also print window set-ups, flash size (thumbv6m-none-eabi) and
#            instructions (QEMU mps2-an385, a Cortex-M3 running Cortex-M0 code)
#   --stack  also run scripts/stack_usage_charts.sh in the three copies (QEMU
#            mps2-an505)
#
# If the tree has ../thin-slices/gauge.patch, that patch is applied on top of
# both and its test is run too.
#
# Scratch files go to a new directory under $TMPDIR, else under target/ here,
# which is removed at the end.
#
# Exit status:
#   0  the library is right without the patches
#   1  the faults are there and the patches remove them
#   2  wrong usage, or a tool is missing
#   3  build error
#   5  unexpected result: a patch does not apply to a tree that has the fault,
#      a test passes without its patch or fails with it, a gauge is wrong with
#      the patches, or a step of this script failed
set -Eeuo pipefail
export LC_ALL=C
trap 'echo "check.sh: line $LINENO failed" >&2; exit 5' ERR

here=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
findings=tests/no-std-run/findings
all=(floating-point libm-math fixed-point integer-math cordic-math)
target=thumbv6m-none-eabi
# Patch 2 has to be right at each of these sizes, patch 1 at 320x240.
sizes=(128x64 320x240 480x320 800x480 1024x1024)
trees=(none round ring)

die() {
    echo "check.sh: $*" >&2
    exit 2
}

backends=()
commit=
cost=false
stack=false
while [ $# -gt 0 ]; do
    case $1 in
        --backend)
            if [ $# -lt 2 ] || [[ " ${all[*]} " != *" $2 "* ]]; then
                die "--backend needs one of: ${all[*]}"
            fi
            backends+=("$2")
            shift
            ;;
        --cost) cost=true ;;
        --stack) stack=true ;;
        -h | --help)
            sed -n '2,/^set /{/^set /d;s/^# \{0,1\}//;p}' "${BASH_SOURCE[0]}"
            exit 0
            ;;
        -*) die "unknown option '$1'" ;;
        *)
            [ -z "$commit" ] || die "only one commit"
            commit=$1
            ;;
    esac
    shift
done
[ "${#backends[@]}" -gt 0 ] || backends=("${all[@]}")

command -v cargo >/dev/null || die "cargo not found"
size=
qemu=${QEMU_SYSTEM_ARM:-qemu-system-arm}
if $cost; then
    for name in size llvm-size rust-size; do
        if command -v "$name" >/dev/null; then size=$name; fi
    done
    [ -n "$size" ] || size=$(find "$(rustc --print sysroot)" -name llvm-size -type f | sed -n 1p)
    [ -n "$size" ] || die "no size (binutils, or rustup component add llvm-tools)"
    "$qemu" -machine help 2>/dev/null | grep '^mps2-an385 ' >/dev/null ||
        die "$qemu does not run or has no mps2-an385 machine (Debian/Ubuntu: qemu-system-arm)"
fi
root=$(git -C "$here" rev-parse --show-toplevel) || die "not in a git repository"
rev=$(git -C "$root" rev-parse --verify --quiet "${commit:-HEAD}^{commit}") ||
    die "no commit '${commit:-HEAD}'"
git -C "$root" cat-file -e "$rev:$findings/display-size/Cargo.toml" 2>/dev/null ||
    die "$findings/display-size is not in ${rev:0:12}"

base=${TMPDIR:-$here/target}
mkdir -p "$base"
work=$(mktemp -d "$base/gauge-edges.XXXXXX")
trap 'rm -rf "${work:?}"' EXIT

# Settings from outside that would change what is built or where
unset CARGO_BUILD_TARGET CARGO_TARGET_DIR RUSTFLAGS CARGO_ENCODED_RUSTFLAGS \
    CARGO_BUILD_RUSTFLAGS "${!CARGO_PROFILE_RELEASE_@}"
export CARGO_TERM_COLOR=never CARGO_INCREMENTAL=0 CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0

# apply <tree> <patch> [git apply options]; the ceiling keeps git from taking
# the copy for a part of the repository around it
apply() {
    local tree=$1 patch=$2
    shift 2
    (cd "$work/$tree" && GIT_CEILING_DIRECTORIES=$work git apply "$@" "$patch") 2>>"$work/apply.log"
}

copy() {
    mkdir "$work/$1"
    git -C "$root" archive "$rev" | tar -x -C "$work/$1"
    # The cost program always comes from the files next to this script.
    rm -rf "${work:?}/$1/$findings/gauge-edges"
    mkdir -p "$work/$1/$findings/gauge-edges"
    cp -r "$here"/{Cargo.toml,Cargo.lock,build.rs,memory.x,src} "$work/$1/$findings/gauge-edges"
}

unexpected=0
fail() {
    echo "FAIL  $*"
    unexpected=1
}

echo "Library ${rev:0:12}, $(rustc --version)"
one=$here/01-round-ends.patch
two=$here/02-cached-ring.patch
for tree in "${trees[@]}"; do copy "$tree"; done
if ! apply round "$one" || ! apply ring "$one" || ! apply ring "$two"; then
    cat "$work/apply.log" >&2
    if (cd "$work/none" && GIT_CEILING_DIRECTORIES=$work \
        git apply --reverse --check --include='src/*' "$one") 2>/dev/null; then
        echo "Patch 1 is already in the library; patch 2 does not apply" >&2
    fi
    echo "check.sh: the patches do not apply; README.md names the commit they are made for" >&2
    exit 5
fi

# The regression tests need none of the dev-dependencies (one needs SDL).
strip_manifest() {
    awk '/^\[/ { skip = ($0 == "[dev-dependencies]" || $0 == "[[bench]]") } !skip' \
        "$1/Cargo.toml" >"$1/Cargo.new"
    # A workspace of its own, also when this is below another Cargo.toml
    grep -q '^\[workspace\]' "$1/Cargo.new" || printf '\n[workspace]\n' >>"$1/Cargo.new"
    mv "$1/Cargo.new" "$1/Cargo.toml"
}

# Copies for the regression tests. "test1" has the test of patch 1 without its
# source change, "test2" patch 1 and the test of patch 2.
copy test1
apply test1 "$one" --include=tests/gauge_edges.rs
copy test2
apply test2 "$one"
apply test2 "$two" --include=tests/gauge_edges.rs
testtrees=(test1 round test2 ring)
thin=$work/none/$findings/thin-slices/gauge.patch
if [ -f "$thin" ]; then
    copy thin
    if apply thin "$one" && apply thin "$two" && apply thin "$thin"; then
        testtrees+=(thin)
    else
        fail "the patch for thin zones does not apply on top"
    fi
else
    echo "NOT RUN: the patch for thin zones ($findings/thin-slices is not in this tree)"
fi

# build <log> <cargo arguments>
build() {
    local log=$1
    shift
    if ! CARGO_BUILD_JOBS=1 cargo "$@" >"$log" 2>&1; then
        touch "$work/build-error"
        cat "$log" >&2
        return 3
    fi
}

# One kind of work for one backend, in all its trees one after the other in one
# working copy, so that the dependencies are built once. Only the sources differ
# between the trees. They are copied in, which makes them newer than what was
# built from the last tree, and cargo builds the library again; the tests that
# must fail in one tree and pass in another would show it if it did not.
use_tree() {
    rm -rf "$2/src" "$2"/tests/*.rs
    cp -r "$work/$1/src" "$2/src"
    cp "$work/$1"/tests/*.rs "$2/tests"
}
job() {
    local kind=$1 backend=$2 copy=$work/$1-$2 tree list=("${trees[@]}")
    [ "$kind" != regression ] || list=("${testtrees[@]}")
    cp -r "$work/none" "$copy"
    [ "$kind" != regression ] || strip_manifest "$copy"
    for tree in "${list[@]}"; do
        use_tree "$tree" "$copy"
        "$kind" "$tree" "$backend" "$copy" || return
    done
}
regression() {
    local backend=$2 out=$work/$1.$2
    local tests=(--test gauge_edges --test gauge_odd_inputs)
    [ "$1" != thin ] || tests+=(--test gauge_thin_zones)
    cd "$3" || return
    build "$out.tests-build" test --no-run --target-dir "$3/t" --no-default-features \
        --features "$backend,gauge" "${tests[@]}" || return
    # Some of them must fail.
    cargo test --target-dir "$3/t" --no-default-features --features "$backend,gauge" \
        --no-fail-fast "${tests[@]}" >"$out.tests" 2>&1 || true
}
judge() {
    local backend=$2 out=$work/$1.$2 chart
    cd "$3/$findings/display-size" || return
    # Not optimised as in its own check: that takes longer to build and gives the
    # same pictures.
    CARGO_PROFILE_RELEASE_LTO=off CARGO_PROFILE_RELEASE_CODEGEN_UNITS=16 \
        CARGO_PROFILE_RELEASE_OPT_LEVEL=1 build "$out.judge-build" build --release \
        --target-dir "$3/j" --no-default-features --features "$backend" || return
    for chart in gauge gauge_needle; do
        "$3/j/release/display-size" --only "$chart" "${sizes[@]}" | grep '^RESULT '
    done >"$out.judge"
}
costs() {
    local backend=$2 out=$work/$1.$2
    cd "$3/$findings/gauge-edges" || return
    build "$out.costs-build" build --release --locked --target-dir "$3/c" --features "$backend" || return
    "$3/c/release/gauge-edges" >"$out.windows"
    build "$out.costs-build" build --release --locked --target-dir "$3/c" --features "$backend" \
        --target "$target" || return
    "$size" -A "$3/c/$target/release/gauge-edges" | awk '
        $1 ~ /^\.(vector_table|text|rodata|data)$/ { sum += $2; n++ }
        END { if (n != 4) exit 1; print sum }' >"$out.flash"
    # One instruction is one nanosecond, one tick of the 25 MHz clock 40.
    timeout -k 5 60 "$qemu" -machine mps2-an385 -icount shift=0 -nographic -monitor none \
        -serial none -semihosting-config enable=on,target=native \
        -kernel "$3/c/$target/release/gauge-edges" >"$out.image" 2>&1 </dev/null
}
stacks() {
    local out=$work/$1.$2
    if ! CARGO_BUILD_JOBS=1 bash "$3/scripts/stack_usage_charts.sh" --backend "$2" \
        >"$out.stack" 2>"$out.stack.log"; then
        cat "$out.stack.log" >&2
        return 1
    fi
}

# As many jobs at once as there are processors, the longest first
kinds=(judge regression)
if $cost; then kinds=(costs "${kinds[@]}"); fi
if $stack; then kinds=(stacks "${kinds[@]}"); fi
jobs_max=$(nproc)
for kind in "${kinds[@]}"; do
    for backend in "${backends[@]}"; do
        while [ "$(jobs -rp | wc -l)" -ge "$jobs_max" ]; do wait -n || true; done
        (
            trap - ERR EXIT
            set +e
            if ! job "$kind" "$backend"; then
                echo "check.sh: a step failed ($kind, $backend)" >&2
                touch "$work/job-error"
            fi
        ) &
    done
done
wait
[ ! -e "$work/build-error" ] || exit 3
[ ! -e "$work/job-error" ] || exit 5

# result <tree> <backend> <test>: ok, FAILED or missing
result() {
    local r
    r=$(sed -n "s/^test $3 \.\.\. .*\(ok\|FAILED\)\$/\1/p" "$work/$1.$2.tests")
    echo "${r:-missing}"
}
# expect <tree> <backend> <test> <result>
expect() {
    local r
    r=$(result "$1" "$2" "$3")
    [ "$r" = "$4" ] || fail "$2: $3 is '$r' in the copy '$1', not '$4'"
}

open=0
for backend in "${backends[@]}"; do
    if [ "$(result test1 "$backend" needle_tip_is_rounded)" = ok ] &&
        [ "$(result test1 "$backend" arcs_are_in_place_at_320x240)" = ok ]; then
        echo "$backend: the tests of patch 1 pass without it"
    else
        open=$((open + 1))
        expect test1 "$backend" needle_tip_is_rounded FAILED
        # With floating-point the cut arcs are within the limit at this size.
        if [ "$backend" != floating-point ]; then
            expect test1 "$backend" arcs_are_in_place_at_320x240 FAILED
        fi
        expect test2 "$backend" arcs_are_exact_at_every_size FAILED
        expect test2 "$backend" arcs_lie_on_their_radius FAILED
    fi
    for tree in round ring; do
        expect "$tree" "$backend" a_nan_value_draws_no_needle ok
        expect "$tree" "$backend" a_zone_with_a_nan_bound_is_not_drawn ok
        expect "$tree" "$backend" needle_tip_is_rounded ok
        expect "$tree" "$backend" arcs_are_in_place_at_320x240 ok
    done
    # Sweeps of up to 1800 degrees: chords with patch 1, the ring with both.
    # The library does not ask fixed-point and cordic-math for the chords.
    case $backend in
        fixed-point | cordic-math) ;;
        *) expect round "$backend" a_sweep_of_1800_degrees_is_still_drawn_as_chords ok ;;
    esac
    expect ring "$backend" a_sweep_of_many_turns_is_drawn_as_the_ring ok
    expect ring "$backend" arcs_are_exact_at_every_size ok
    expect ring "$backend" arcs_lie_on_their_radius ok
    if [[ " ${testtrees[*]} " == *" thin "* ]]; then
        expect thin "$backend" arcs_are_exact_at_every_size ok
        expect thin "$backend" thin_zone_stays_on_its_side_of_the_gauge ok
    fi
    for tree in "${trees[@]}"; do
        [ "$(wc -l <"$work/$tree.$backend.judge")" -eq $((2 * ${#sizes[@]})) ] ||
            fail "$backend: the output of display-size is incomplete ($tree)"
    done
    if grep ' size=320x240 ' "$work/round.$backend.judge" | grep -q 'verdict=WRONG'; then
        fail "$backend: wrong at 320x240 with patch 1"
    fi
    if grep -q 'verdict=WRONG' "$work/ring.$backend.judge"; then
        fail "$backend: wrong with both patches"
    fi
done

echo
echo "Error in pixels by ../display-size (* = wrong): without, with 1, with 1 and 2"
for backend in "${backends[@]}"; do
    paste -d' ' "$work"/{none,round,ring}."$backend.judge" | awk -v b="$backend" '
        function err(v, e) { sub(/.*=/, "", e); return e (v ~ /WRONG/ ? "*" : "") }
        { split($3, c, "="); split($4, s, "=")
          printf "%-15s %-13s %-10s %7s %7s %7s\n", b, c[2], s[2], err($5, $6), err($13, $14), err($21, $22) }'
done

if $cost; then
    echo
    echo "Flash bytes of the image and instructions for a semicircle: without, with 1, with 1 and 2"
    for backend in "${backends[@]}"; do
        for tree in "${trees[@]}"; do
            grep -qx END "$work/$tree.$backend.image" || fail "$backend: the image did not finish ($tree)"
        done
        paste -d' ' "$work"/{none,round,ring}."$backend.flash" |
            awk -v b="$backend" '{ printf "%-15s %-20s %9d %9d %9d\n", b, "flash", $1, $2, $3 }'
        paste -d' ' "$work"/{none,round,ring}."$backend.image" | tr '=' ' ' | awk -v b="$backend" '
            /^radius/ { printf "%-15s instructions r%-4d %9d %9d %9d\n", b, $2, 40 * $6, 40 * $12, 40 * $18 }'
    done
    echo
    echo "Window set-ups of a gauge: without, with 1, with 1 and 2"
    for backend in "${backends[@]}"; do
        paste -d' ' "$work"/{none,round,ring}."$backend.windows" | tr '=' ' ' |
            awk -v b="$backend" '{ printf "%-15s %-14s %-5s %5d %5d %5d\n", b, $1, $2, $4, $10, $16 }'
    done
fi
if $stack; then
    echo
    echo "Peak stack bytes (scripts/stack_usage_charts.sh): without, with 1, with 1 and 2"
    for backend in "${backends[@]}"; do
        for name in gauge dashboard2x2; do
            values=()
            for tree in "${trees[@]}"; do
                value=$(awk -F'|' -v n="$name:" 'index($2, " " n) == 1 { print $3 + 0 }' "$work/$tree.$backend.stack")
                [ -n "$value" ] || fail "$backend: no stack figure for $name ($tree)"
                values+=("${value:-0}")
            done
            printf '%-15s %-13s %6d %6d %6d\n' "$backend" "$name" "${values[@]}"
        done
    done
fi

echo
if [ "$unexpected" -ne 0 ]; then
    echo "UNEXPECTED ($SECONDS s)"
    exit 5
fi
if [ "$open" -ne 0 ]; then
    echo "OPEN: gauge edges and needles miss their place; the patches put them there ($SECONDS s)"
    exit 1
fi
echo "FIXED ($SECONDS s)"
