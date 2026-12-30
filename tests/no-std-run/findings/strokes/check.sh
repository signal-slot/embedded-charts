#!/usr/bin/env bash
# Shows, for each patch of this directory, that its regression test fails
# without the patch and passes with that patch alone, on every maths backend
# that has the fault. Then applies all patches together and runs all regression
# tests, the existing test files whose values patches 2, 4 and 5 change, and
# robustness_stacked.rs, which pins the outline that patch 5 must leave alone.
# The library with all patches is also built without the line and scatter
# charts, where no warning may show: code that only they call must not be left
# unused.
#
# clipped_pixel.rs, next to this script, must pass without the patches, with
# patch 1 or 5 alone and with all: a line one pixel wide that is clipped to a
# single pixel has no length either, but must keep that pixel.
#
# Patch 5 has a version for a tree with the finding line-joints. If that finding
# is next to this directory, line-joints.patch and scatter-joints.patch are
# applied to a copy, and there the test must fail without that version and pass
# with it, on every maths backend, as must the tests of the finding. Without the
# finding, or with its first text, this part prints SKIPPED and fails nothing.
#
#   check.sh [<commit>]
#
# <commit> is the library to check (default: HEAD). The working tree is only
# read. Scratch files go to a new directory under $TMPDIR, which must be set
# and not be /tmp or /var/tmp; it is removed at the end. Everything runs on the
# host. The copies have no dev-dependencies, so no SDL is needed; only those
# that run robustness_stacked.rs get proptest.
#
# Exit status:
#   0  every patch cures its fault (or the fault is already fixed in src/), and
#      all patches work together
#   1  a check failed: a patch is damaged, does not apply, does not build or
#      does not cure its fault, leaves code unused, or a test gives no result
#   2  wrong usage, a tool is missing, or a step of this script failed
set -Eeuo pipefail
export LC_ALL=C
trap 'echo "check.sh: line $LINENO failed" >&2; exit 2' ERR

here=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
backends=(floating-point libm-math fixed-point integer-math cordic-math)
# patch | regression test | backends that have the fault
faults=(
    "1-scatter-repeated-point|scatter_repeated_point|${backends[*]}"
    "2-aa-marker-border|aa_marker_border|floating-point"
    "3-top-right-ticks|axis_ticks_outside|${backends[*]}"
    "4-axis-corner|axis_corner|${backends[*]}"
    "5-line-repeated-point|line_repeated_point|${backends[*]}"
)
# Existing tests that the patches together must pass; the first three need
# anti-aliasing. scatter_mutants is added below if the library has it.
baselines=(aa_clipped_targets aa_pie_scatter_variants_baseline aa_scatter_border
    chart_draw_call_counts robustness_stacked smoothed_line_draw_calls)
# The test for the lost pixel, and the patches that skip segments without length
pixel=clipped_pixel
pixel_patches=(1-scatter-repeated-point 5-line-repeated-point)

# Versions for trees that have another change. One that <commit> does not need
# is not tested, so its sum shows that the file is the one that was tested
# elsewhere. The one on line-joints is tested as well if that finding is there.
sums='3847cd2636d3d95acbdc521ef7c23c3b5220e92136911f070841aba939cc2976  1-scatter-repeated-point.on-d0fdfd8.patch
b2a7eac8ff440e6ff569f6994a63610d61ad363d4b0a5854c106803398b4a5ee  3-top-right-ticks.on-bc87fa6.patch
3e8fd5867a72b8e5f973be95288f23981a5cd0d915b5c44912b7e88f8903f5a3  5-line-repeated-point.on-line-joints.patch'

# The finding that the version of patch 5 is for
joints=$here/../line-joints
on_joints=5-line-repeated-point.on-line-joints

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
for tool in cargo git sha256sum tar timeout; do
    command -v "$tool" >/dev/null || die "$tool not found"
done
root=$(git -C "$here" rev-parse --show-toplevel) || die "not in a git repository"
rev=$(git -C "$root" rev-parse --verify --quiet "${1:-HEAD}^{commit}") ||
    die "no commit '${1:-HEAD}'"
[ -d "${TMPDIR:-}" ] || die "TMPDIR is not set to a directory"
# Resolved, so that no link or relative path leads to /tmp
base=$(cd "$TMPDIR" && pwd -P)
case $base/ in
    /tmp/* | /var/tmp/*) die "TMPDIR is $base; use a directory outside /tmp" ;;
esac
work=$(mktemp -d "$base/strokes.XXXXXX")
trap 'rm -rf "${work:?}"' EXIT
cd "$work"

# Settings from outside that would change what is built or where
unset CARGO_BUILD_TARGET CARGO_TARGET_DIR CARGO_BUILD_TARGET_DIR RUSTFLAGS \
    CARGO_ENCODED_RUSTFLAGS CARGO_BUILD_RUSTFLAGS "${!CARGO_PROFILE_@}"
export CARGO_PROFILE_DEV_DEBUG=0 CARGO_INCREMENTAL=0 CARGO_BUILD_JOBS=2 CARGO_TERM_COLOR=never

bad=0
fail() {
    echo "FAIL  $*"
    bad=1
}

# apply <tree> <patch> [git apply options]. The ceiling keeps git from taking a
# repository above the copy for its own, where it would skip every file.
# Patch 2 also changes scatter_mutants.rs, which commits before e885a55 lack.
apply() {
    local tree=$1 patch=$here/$2.patch
    shift 2
    [ -e "$tree/tests/scatter_mutants.rs" ] || set -- "$@" --exclude=tests/scatter_mutants.rs
    (cd "$tree" && GIT_CEILING_DIRECTORIES=$work git apply "$@" "$patch") 2>>apply.log
}

# The patch, or its version for a tree that has another change
# variant <tree> <patch>: prints the name of the one that applies
variant() {
    local file name
    for file in "$here/$2.patch" "$here/$2".on-*.patch; do
        [ -e "$file" ] || continue
        name=$(basename "$file" .patch)
        if apply "$1" "$name" --check; then
            echo "$name"
            return
        fi
    done
}

# run <tree> <lane> <test>...: one result per test in <tree>.<lane>.<test>
# shellcheck disable=SC2317  # called through `start`
run() {
    local tree=$1 lane=$2 features tag=$1.$2 t rc counts
    shift 2
    # floating-point brings anti-aliasing, whose option only some tests use
    case $lane in
        floating-point) features=basic-charts,scatter,stacked-charts,anti-aliasing ;;
        every-feature) features=$(IFS=,; echo "${backends[*]}"),basic-charts,advanced-charts,anti-aliasing,animations ;;
        *) features=basic-charts,scatter,stacked-charts,$lane ;;
    esac
    # Each lane has one target directory, so the dependencies are built once.
    # To cargo all copies are the same package there, and it looks only at the
    # time stamps: a fresh copy makes it build the library of this tree.
    cp -r "$tree" "$tag"
    if [[ " $* " == *" robustness_stacked "* ]]; then cp proptest/Cargo.* "$tag/"; fi
    local options=(--manifest-path "$tag/Cargo.toml" --target-dir "target.$lane" --locked
        --no-default-features --features "$features") names=()
    for t in "$@"; do names+=(--test "$t"); done
    if ! cargo test --no-run "${options[@]}" "${names[@]}" >"$tag.log" 2>&1; then
        for t in "$@"; do echo "does not build" >"$tag.$t"; done
        { echo "--- $tag" && grep -A8 '^error' "$tag.log" | head -40; } >&2 || true
        return 0
    fi
    for t in "$@"; do
        rc=0
        timeout -k 5 60 cargo test "${options[@]}" --test "$t" >"$tag.$t.log" 2>&1 || rc=$?
        counts=$(sed -n 's/^test result: .*\. \([0-9]*\) passed; \([0-9]*\) failed.*/\1 \2/p' "$tag.$t.log")
        case "$rc ${counts:-none}" in
            "0 "[1-9]*" 0") echo "passes (${counts% *})" ;;
            "101 "*" "[1-9]*) echo "fails (${counts#* } of $((${counts% *} + ${counts#* })))" ;;
            *) echo "gives no result (exit status $rc)" ;;
        esac >"$tag.$t"
    done
}

echo "Library ${rev:0:12}, $(rustc --version)"
mkdir without
git -C "$root" archive "$rev" Cargo.toml Cargo.lock README.md src tests/*.rs tests/robustness_support benches examples |
    tar -x -C without
# The same library with proptest, for its manifest and lock file only
cp -r without proptest
for tree in without proptest; do
    awk -v keep="$tree" '/^\[/ { dev = ($0 == "[dev-dependencies]") }
        !dev || /^\[/ || $1 == keep' "$tree/Cargo.toml" >Cargo.toml.new
    printf '\n[workspace]\n' >>Cargo.toml.new
    mv Cargo.toml.new "$tree/Cargo.toml"
done
[ ! -e without/tests/scatter_mutants.rs ] || baselines+=(scatter_mutants)
# Settle each Cargo.lock once: the parallel runs must not rewrite it
for tree in without proptest; do
    cargo metadata --format-version 1 --manifest-path "$tree/Cargo.toml" >/dev/null 2>metadata.log || {
        cat metadata.log >&2
        die "cargo cannot read the library"
    }
done
cp -r without all

(cd "$here" && sha256sum --check --quiet - <<<"$sums") ||
    fail "a stored version for another tree is damaged"

declare -A state
for entry in "${faults[@]}"; do
    IFS='|' read -r patch test _ <<<"$entry"
    name=$(variant without "$patch")
    if [ -n "$name" ]; then
        state[$patch]=$name
        cp -r without "only.$patch"
        apply "only.$patch" "$name"
        # Alone, a patch may fit in one version and after the others in another
        name=$(variant all "$patch")
        if [ -n "$name" ]; then
            apply all "$name"
        else
            fail "$patch does not apply after the patches before it"
        fi
    elif apply without "$patch" --reverse --check; then
        state[$patch]=landed
    else
        state[$patch]=none
        sed 's/^/      /' apply.log | tail -3
    fi
done
# The tests alone, only now: they must not stand in the way of the patches
for entry in "${faults[@]}"; do
    IFS='|' read -r patch test _ <<<"$entry"
    [ ! -e "without/tests/$test.rs" ] || continue
    if ! apply without "${state[$patch]/#none/$patch}" --include="tests/$test.rs" ||
        [ ! -e "without/tests/$test.rs" ]; then
        fail "$patch.patch is damaged: its test $test cannot be read"
        # A stand-in that cannot be taken for a result
        : >"without/tests/$test.rs"
    fi
done

# The version of patch 5 on line-joints: the tree `joints` has the two patches of
# that finding, and `joints5` has the version on top.
# Only a missing finding and its first text are a reason to skip: any other text
# must work with the version here. The first text is told by what it remembers
# in draw_polyline; it needs too much stack and must not land.
joints_state=
if [ ! -f "$joints/line-joints.patch" ] || [ ! -f "$joints/scatter-joints.patch" ]; then
    joints_state="SKIPPED  the finding line-joints is not in this tree"
elif grep -qF '+        let mut last: Option<(Point, u32)> = None;' "$joints/line-joints.patch"; then
    joints_state="SKIPPED  line-joints.patch is the first text, which breaks the stack limit; the version here is for the corrected one"
elif [ -e without/src/chart/joint.rs ]; then
    joints_state="SKIPPED  line-joints is in src/ already: see patch 5 above"
elif [ "${state[5-line-repeated-point]}" = landed ]; then
    joints_state="SKIPPED  patch 5 is in src/ already"
else
    cp -r without joints
    if ! apply joints "../line-joints/line-joints" || ! apply joints "../line-joints/scatter-joints"; then
        joints_state="the patches of line-joints do not apply, so the version for them cannot be tested"
        rm -r joints
    else
        cp -r joints joints5
        # The test is the one that must fail in `joints`, whatever the patch has
        rm joints5/tests/line_repeated_point.rs
        if apply joints5 "$on_joints"; then
            cp joints/tests/line_repeated_point.rs joints5/tests/
        else
            joints_state="$on_joints.patch does not apply"
            rm -r joints5
        fi
    fi
fi

for tree in without all joints5 "${pixel_patches[@]/#/only.}"; do
    [ ! -d "$tree" ] || cp "$here/$pixel.rs" "$tree/tests/"
done

# lane <backend>: every tree of one backend, one after the other
# shellcheck disable=SC2317  # called through `start`
lane() {
    local backend=$1 entry patch test expect tests=()
    for entry in "${faults[@]}"; do
        IFS='|' read -r patch test expect <<<"$entry"
        [[ " $expect " == *" $backend "* ]] || continue
        tests+=("$test")
        [ -d "only.$patch" ] || continue
        if [ -e "only.$patch/tests/$pixel.rs" ]; then
            run "only.$patch" "$backend" "$test" "$pixel"
        else
            run "only.$patch" "$backend" "$test"
        fi
    done
    run without "$backend" "${tests[@]}" "$pixel"
    run all "$backend" "${tests[@]}" "$pixel"
    [ ! -d joints ] || run joints "$backend" line_repeated_point
    [ -d joints5 ] || return 0
    tests=(line_repeated_point line_joints scatter_joints "$pixel")
    # Its stored values are for this backend only
    [ "$backend" != floating-point ] || tests+=(smoothed_line_draw_calls)
    run joints5 "$backend" "${tests[@]}"
}
regression=()
for entry in "${faults[@]}"; do
    IFS='|' read -r _ test _ <<<"$entry"
    regression+=("$test")
    # Left out above if its patch does not apply
    [ -e "all/tests/$test.rs" ] || cp "without/tests/$test.rs" all/tests/
done

jobs=$((($(nproc) + 1) / 2 + 1))
start() {
    while [ "$(jobs -rp | wc -l)" -ge "$jobs" ]; do wait -n || true; done
    "$@" &
}
# Without line and scatter charts, the only callers of some code in the patches
# shellcheck disable=SC2317  # called through `start`
unused() {
    if RUSTFLAGS="-D warnings" cargo check --lib --manifest-path all/Cargo.toml \
        --target-dir target.unused --locked --no-default-features \
        --features integer-math >unused.log 2>&1; then
        echo passes
    else
        echo fails
    fi >unused.result
}
# One after the other: they share a target directory
# shellcheck disable=SC2317  # called through `start`
every_feature() {
    run all every-feature "${regression[@]}" "${baselines[@]}" "$pixel"
    [ ! -d joints5 ] || run joints5 every-feature robustness_stacked
}
start unused
start every_feature
for backend in "${backends[@]}"; do start lane "$backend"; done
wait

for entry in "${faults[@]}"; do
    IFS='|' read -r patch test expect <<<"$entry"
    echo
    case ${state[$patch]} in
        landed | none) echo "$patch: ${state[$patch]/none/does not apply}" ;;
        *) echo "$patch: ${state[$patch]}.patch applies" ;;
    esac
    open=0
    for backend in $expect; do
        before=$(cat "without.$backend.$test")
        if [ -d "only.$patch" ]; then
            after=$(cat "only.$patch.$backend.$test")
            text="$backend: $test $before without the patch, $after with it"
            if [ "${before%% *} ${after%% *}" = "fails passes" ]; then
                echo "ok    $text"
            else
                fail "$text"
            fi
        else
            echo "      $backend: $test $before"
            [ "${before%% *}" = passes ] || open=1
        fi
    done
    if [ ! -d "only.$patch" ]; then
        if [ "$open" = 0 ]; then
            echo "note  the fault is fixed in src/"
        else
            fail "the fault is in src/, and no version of $patch applies"
        fi
    fi
done

echo
echo "A line one pixel wide, clipped to a single pixel"
for tree in without "${pixel_patches[@]/#/only.}"; do
    [ -d "$tree" ] || continue
    for backend in "${backends[@]}"; do
        result=$(cat "$tree.$backend.$pixel")
        text="$backend: $pixel $result"
        case $tree in
            without) text+=" without a patch" ;;
            *) text+=" with ${tree#only.}" ;;
        esac
        if [ "${result%% *}" = passes ]; then
            echo "ok    $text"
        else
            fail "$text"
            sed -n 's/^test \(.*\) \.\.\. FAILED$/      lost: \1/p' "$tree.$backend.$pixel.log" 2>/dev/null || true
        fi
    done
done

echo
echo "$on_joints, on line-joints.patch and scatter-joints.patch"
case $joints_state in
    "") ;;
    SKIPPED*) echo "$joints_state" ;;
    *) fail "$joints_state" ;;
esac
if [ -d joints5 ]; then
    for backend in "${backends[@]}"; do
        before=$(cat "joints.$backend.line_repeated_point")
        after=$(cat "joints5.$backend.line_repeated_point")
        text="$backend: line_repeated_point $before without the patch, $after with it"
        if [ "${before%% *} ${after%% *}" = "fails passes" ]; then echo "ok    $text"; else fail "$text"; fi
        for test in line_joints scatter_joints "$pixel" smoothed_line_draw_calls; do
            [ -e "joints5.$backend.$test" ] || continue
            after=$(cat "joints5.$backend.$test")
            if [ "${after%% *}" = passes ]; then
                echo "ok    $backend: $test $after with it"
            else
                fail "$backend: $test $after with it"
            fi
        done
    done
    after=$(cat joints5.every-feature.robustness_stacked)
    if [ "${after%% *}" = passes ]; then
        echo "ok    every-feature: robustness_stacked $after with it"
    else
        fail "every-feature: robustness_stacked $after with it"
    fi
fi

echo
echo "All patches together"
for file in all.*; do
    [[ $file == all.*.* && $file != *.log ]] || continue
    IFS=. read -r _ lane test <<<"$file"
    result=$(cat "$file")
    if [ "${result%% *}" = passes ]; then
        echo "ok    $lane: $test $result"
    else
        fail "$lane: $test $result"
        grep -h 'panicked' -A4 "$file.log" 2>/dev/null | head -10 | cut -c1-160 || true
    fi
done
text="integer-math without line and scatter charts, warnings denied"
if [ "$(cat unused.result)" = passes ]; then
    echo "ok    $text: builds"
else
    fail "$text: does not build"
    grep -A8 -E '^(error|warning)' unused.log | head -20 | cut -c1-160 || true
fi

echo
if [ "$bad" = 0 ]; then echo "PASS ($SECONDS s)"; else echo "FAIL ($SECONDS s)"; fi
exit "$bad"
