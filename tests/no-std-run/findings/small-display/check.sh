#!/usr/bin/env bash
# Applies the patches of this directory to copies of a committed tree and runs
# their regression tests without and with them, with each maths backend alone.
#
#   check.sh [<commit>]      (default: HEAD)
#
# The working tree is only read. Scratch files go to a new directory under
# $TMPDIR, else under target/ here, which is removed at the end. The copies have
# no dev-dependencies, so the check needs no SDL. RUN_TIMEOUT: seconds for one
# test program (default 60).
#
# Exit status:
#   0  every fault is there and its patch cures it, or its patch is already in
#      the library
#   1  a patch is damaged, does not apply or does not cure its fault, or its
#      test does not fail without it
#   2  wrong usage, a tool is missing, or a step of this script failed
set -Eeuo pipefail
export LC_ALL=C
trap 'echo "check.sh: line $LINENO failed" >&2; exit 2' ERR

here=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
backends=(floating-point libm-math fixed-point integer-math cordic-math)

die() {
    echo "check.sh: $*" >&2
    exit 2
}

case ${1:-} in
    -h | --help)
        sed -n '2,/^set /{/^set /d;s/^# \{0,1\}//;p}' "${BASH_SOURCE[0]}"
        exit 0
        ;;
    -*) die "unknown option '$1'" ;;
esac
[ $# -le 1 ] || die "only one commit"
limit=${RUN_TIMEOUT:-60}
[[ $limit =~ ^[1-9][0-9]*$ ]] || die "RUN_TIMEOUT is not a positive number"
for tool in cargo git sha256sum tar timeout; do
    command -v "$tool" >/dev/null || die "$tool not found"
done
root=$(git -C "$here" rev-parse --show-toplevel) || die "not in a git repository"
rev=$(git -C "$root" rev-parse --verify --quiet "${1:-HEAD}^{commit}") ||
    die "no commit '${1:-HEAD}'"

# Settings from outside that would change what is built or where
unset CARGO_BUILD_TARGET CARGO_TARGET_DIR CARGO_BUILD_TARGET_DIR RUSTFLAGS \
    CARGO_ENCODED_RUSTFLAGS CARGO_BUILD_RUSTFLAGS
export CARGO_PROFILE_DEV_DEBUG=0 CARGO_INCREMENTAL=0 CARGO_TERM_COLOR=never

base=${TMPDIR:-$here/target}
mkdir -p "$base"
work=$(mktemp -d "$base/small-display.XXXXXX")
trap 'rm -rf "${work:?}"' EXIT
# Absolute, also for a relative TMPDIR: it is git's ceiling below
work=$(cd "$work" && pwd)
# Not the caller's directory: its cargo settings may name another target
cd "$work"

bad=0
fail() {
    echo "FAIL  $*"
    bad=1
}

# Catches damage that neither git nor a test can see, such as in a comment.
# After an intended edit: sha256sum -- *.patch
if ! (cd "$here" && sha256sum --check --quiet --strict) <<'SUMS'
b690d3370a1ecf62cf5d74a1189aa8a258ea69ac0539fd639a657da4644b83e7  docs.patch
e39f249ceadc756afedba2a30063824c0f770fee1062efd9d617f4898ac1bed8  grid-inside-area.patch
4599af6929a3a2d5d19bc922501d4568b453ce1289065466a72247b4a4cb8c0d  smoothed-line-inside.after-93acec7.patch
0862fbfb6ae19fee524c6f0052b9dd1881513a27ff28844b71de1e2e289047a3  smoothed-line-inside.patch
SUMS
then
    fail "a stored patch is not the one that was tested"
fi

for tree in without with; do
    mkdir "$tree"
    git -C "$root" archive "$rev" Cargo.toml Cargo.lock README.md src tests benches examples |
        tar -x -C "$tree"
    awk '/^\[/ { skip = ($0 == "[dev-dependencies]") } !skip' \
        "$tree/Cargo.toml" >"$tree/Cargo.toml.new"
    mv "$tree/Cargo.toml.new" "$tree/Cargo.toml"
    # cargo must not join a workspace above the scratch directory
    printf '\n[workspace]\n' >>"$tree/Cargo.toml"
done

# apply <tree> <patch> [git apply options]; the ceiling keeps git from taking the
# copy for a part of the repository around it
apply() {
    local tree=$1 patch=$2
    shift 2
    (cd "$work/$tree" && GIT_CEILING_DIRECTORIES=$work \
        git apply "$@" "$here/$patch.patch") 2>>"$work/apply.log"
}

# meet <patch>...: applies the first variant that fits to the tree `with`, and
# only its new test to the tree `without`; sets `state`. Pins that the patch
# changes stay as they are in the tree `without`.
meet() {
    local patch
    for patch in "$@"; do
        if apply with "$patch"; then
            state=applies
        elif apply without "$patch" --reverse --check; then
            state=landed
        else
            continue
        fi
        echo "Patch $patch: $state"
        [ "$state" = landed ] || [ "$patch" = docs ] ||
            apply without "$patch" --include='tests/*_inside_*.rs' ||
            fail "$patch: its test does not apply alone"
        return
    done
    state=stale
    fail "$1 neither applies nor is in the library: $(tail -n 1 "$work/apply.log")"
}

echo "Small-display patches on ${rev:0:12}, $(rustc --version)"
declare -A states
meet grid-inside-area
states[grid_inside_area]=$state
meet smoothed-line-inside smoothed-line-inside.after-93acec7
states[smoothed_line_inside_viewport]=$state
meet docs

# The wrong sentences and what the patch puts in their place
if grep -qE 'Single blue bar color|5-pixel spacing between bars' with/src/chart/bar.rs ||
    ! grep -q '2-pixel spacing between bars' with/src/chart/bar.rs ||
    ! grep -q 'no renderer that draws a ..CompactLegend..' with/src/legend/builder.rs ||
    ! grep -q 'no renderer that draws it: see ..CompactLegendBuilder..' with/src/legend/builder.rs; then
    fail "docs: the comments are not corrected"
fi

# The new tests, and the pins that the grid patch changes. The tests of extreme
# viewports in robustness_axes need a dev-dependency: see the README.
new_tests=(grid_inside_area smoothed_line_inside_viewport)
old_tests=(axes_grid_render_baseline)
# Faults that a clipping patch can bring in itself: the library passes these
# without it, so they run with the patch only
limit_tests=(grid_clip_limits)
all_tests=("${new_tests[@]}" "${old_tests[@]}" "${limit_tests[@]}")

# run <tree> <backend>: builds the tests that the tree has, runs each and leaves
# "<passed> <failed>" in <tree>.<backend>.<test>
run() {
    local tree=$1 backend=$2 name program status targets=() dir=$work/target-$1-$2
    for name in "${all_tests[@]}"; do
        [ ! -e "$tree/tests/$name.rs" ] || targets+=(--test "$name")
    done
    if ! cargo test --no-run --manifest-path "$tree/Cargo.toml" --target-dir "$dir" \
        --no-default-features --features "$backend,basic-charts" "${targets[@]}" \
        >"$tree.$backend.build" 2>&1; then
        tail -n 30 "$tree.$backend.build" >&2
        return
    fi
    for name in "${all_tests[@]}"; do
        program=$(sed -n "s|^ *Executable tests/$name\.rs (\(.*\))\$|\1|p" "$tree.$backend.build")
        [ -n "$program" ] || continue
        # cargo prints a path below the current directory without that directory
        [[ $program == /* ]] || program=$work/$program
        status=0
        (cd "$tree" && timeout -k 5 "$limit" "$program") >"$tree.$backend.$name.log" 2>&1 || status=$?
        sed -n 's/^test result: [A-Za-z]*\. \([0-9]*\) passed; \([0-9]*\) failed.*/\1 \2/p' \
            "$tree.$backend.$name.log" >"$tree.$backend.$name"
        # A panic or a timeout after the last test is not a pass
        if [ "$status" -ne 0 ] && grep -q ' 0$' "$tree.$backend.$name"; then
            rm "$tree.$backend.$name"
        fi
    done
}

# One cargo per processor, four at the most
jobs=$(nproc)
[ "$jobs" -le 4 ] || jobs=4
export CARGO_BUILD_JOBS=1
for tree in without with; do
    # Settles Cargo.lock before the parallel builds read it
    cargo metadata --format-version 1 --manifest-path "$tree/Cargo.toml" >/dev/null 2>"$tree.metadata" || {
        cat "$tree.metadata" >&2
        exit 2
    }
done
for backend in "${backends[@]}"; do
    for tree in without with; do
        while [ "$(jobs -rp | wc -l)" -ge "$jobs" ]; do wait -n || true; done
        run "$tree" "$backend" &
    done
done
wait

# result <tree> <backend> <test>: sets passed and failed, "-" without a result
result() {
    passed=- failed=-
    [ ! -s "$1.$2.$3" ] || read -r passed failed <"$1.$2.$3"
}

for name in "${new_tests[@]}"; do
    for backend in "${backends[@]}"; do
        result without "$backend" "$name"
        before="$passed passed, $failed failed"
        # All tests of both files show the fault
        [ "$passed" = 0 ] && [ "$failed" != 0 ] && [ "$failed" != - ] && shown=1 || shown=0
        result with "$backend" "$name"
        text="$name $backend: without: $before; with: $passed passed, $failed failed"
        if [ "$failed" != 0 ] || [ "$passed" = 0 ]; then
            fail "$text"
        elif [ "${states[$name]}" = applies ] && [ "$shown" = 0 ]; then
            fail "$text (the test must fail without the patch)"
        else
            echo "ok    $text"
        fi
    done
done
for name in "${old_tests[@]}"; do
    for backend in "${backends[@]}"; do
        for tree in without with; do
            result "$tree" "$backend" "$name"
            if [ "$failed" = 0 ] && [ "$passed" != 0 ]; then
                echo "ok    $name $backend, $tree: $passed passed"
            else
                fail "$name $backend, $tree: $passed passed, $failed failed"
            fi
        done
    done
done

for name in "${limit_tests[@]}"; do
    for backend in "${backends[@]}"; do
        result with "$backend" "$name"
        if [ "$failed" = 0 ] && [ "$passed" != 0 ]; then
            echo "ok    $name $backend, with: $passed passed"
        else
            fail "$name $backend, with: $passed passed, $failed failed"
        fi
    done
done

echo
if [ "$bad" -ne 0 ]; then
    echo "FAIL ($SECONDS s)"
    exit 1
fi
echo "PASS ($SECONDS s)"
