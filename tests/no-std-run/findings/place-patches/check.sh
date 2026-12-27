#!/usr/bin/env bash
# Applies the two patches of this directory to a scratch copy of the library and
# runs their regression tests without and with them: the markers with each of the
# five maths backends, the anti-aliased line with floating-point. Also runs
# tests/aa_clipped_targets.rs, whose hashes the line patch changes.
#
#   check.sh [<library tree>]      (default: the tree that holds this directory)
#
# The tree is only read. The scratch directory is made under $TMPDIR, which must
# be set, and removed at the end. The copies have no dev-dependencies: that
# avoids SDL and keeps `std` out of the library's dependencies.
#
# Exit status: 0 both patches apply, each test fails without its patch and
# passes with it; 1 a check failed; 2 wrong usage, a tool is missing or the
# script itself failed.
set -Eeuo pipefail
export LC_ALL=C
trap 'echo "check.sh: line $LINENO failed" >&2; exit 2' ERR

here=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
patches=(aa-line-far-from-origin marker-edges)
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
[ $# -le 1 ] || die "only one library tree"
tree=${1:-$here/../../../..}
grep -qx 'name = "embedded-charts"' "$tree/Cargo.toml" 2>/dev/null ||
    die "$tree is not a checkout of embedded-charts"
tree=$(cd "$tree" && pwd)
[ -n "${TMPDIR:-}" ] || die "TMPDIR is not set"
for tool in cargo git tar; do
    command -v "$tool" >/dev/null || die "$tool not found"
done

scratch=$(mktemp -d "$TMPDIR/place-patches.XXXXXX")
scratch=$(cd "$scratch" && pwd)
trap 'rm -rf "${scratch:?}"' EXIT

# Settings from outside that would change what is built or where.
unset CARGO_BUILD_TARGET CARGO_TARGET_DIR CARGO_BUILD_TARGET_DIR CARGO_BUILD_BUILD_DIR \
    RUSTFLAGS CARGO_ENCODED_RUSTFLAGS CARGO_BUILD_RUSTFLAGS
export CARGO_PROFILE_DEV_DEBUG=0 CARGO_INCREMENTAL=0 CARGO_BUILD_JOBS=2 CARGO_TERM_COLOR=never

failed=0
fail() {
    echo "FAIL  $*"
    failed=1
}

# apply <copy> <patch> [<option>...]. The ceiling keeps git from taking the copy
# for a part of a repository above it, where it would silently skip the patch.
apply() {
    local copy=$1 patch=$2
    shift 2
    (cd "$scratch/$copy" && GIT_CEILING_DIRECTORIES=$scratch git apply "$@" "$here/$patch.patch")
}

mkdir "$scratch/without"
tar -C "$tree" --exclude=stack-usage\* --exclude=no-std-run --exclude=no-alloc-link \
    -cf - Cargo.toml Cargo.lock README.md src tests benches examples | tar -C "$scratch/without" -xf -
awk '/^\[/ { skip = ($0 == "[dev-dependencies]") } !skip; END { print "\n[workspace]" }' \
    "$tree/Cargo.toml" >"$scratch/without/Cargo.toml"
cp "$here"/*.rs "$scratch/without/tests/"
# Settles Cargo.lock once: the parallel runs must not rewrite it.
(cd "$scratch/without" && cargo metadata --format-version 1 >/dev/null 2>"$scratch/metadata.log") || {
    cat "$scratch/metadata.log" >&2
    die "cargo metadata failed"
}
cp -r "$scratch/without" "$scratch/with"

rustc -V
for patch in "${patches[@]}"; do
    # Each patch alone, then both.
    if apply without "$patch" --check && apply with "$patch"; then
        echo "ok    $patch.patch applies"
    else
        fail "$patch.patch does not apply (landed, or the source changed)"
    fi
done
[ "$failed" -eq 0 ] || exit 1

# run <copy> <backend>: the output goes to <copy>-<backend>.log
run() {
    local copy=$1 backend=$2 features=$2,scatter tests=(--test marker_edges)
    if [ "$backend" = floating-point ]; then
        features+=,line,pie,anti-aliasing
        tests+=(--test aa_line_far_from_origin --test aa_clipped_targets)
    fi
    cd "$scratch/$copy"
    cargo test --locked --no-fail-fast --no-default-features --features "$features" \
        --target-dir "$scratch/target-$copy-$backend" "${tests[@]}" \
        >"$scratch/$copy-$backend.log" 2>&1 || true
}

jobs=$((($(nproc) + 1) / 2))
[ "$jobs" -le 5 ] || jobs=5
for backend in "${backends[@]}"; do
    for copy in without with; do
        while [ "$(jobs -rp | wc -l)" -ge "$jobs" ]; do wait -n; done
        run "$copy" "$backend" &
    done
done
wait

# expect <backend> <test> <result without> <result with>
expect() {
    local backend=$1 name=$2 copy got line="$1: $2:" bad=0
    shift 2
    for copy in without with; do
        got=$(sed -n "s/^test $name \.\.\. //p" "$scratch/$copy-$backend.log")
        line+=" $copy: ${got:-did not run};"
        [ "$got" = "$1" ] || bad=1
        shift
    done
    if [ "$bad" -eq 0 ]; then echo "ok    $line"; else fail "$line"; fi
}

for backend in "${backends[@]}"; do
    expect "$backend" strokes_are_not_cut_off FAILED ok
    expect "$backend" borders_are_not_cut_off FAILED ok
done
b=floating-point
expect $b anti_aliased_markers_are_not_cut_off FAILED ok
expect $b moved_viewport_gives_the_same_picture FAILED ok
expect $b baseline_chart_is_the_unmoved_picture FAILED ok
expect $b target_at_the_ends_of_i32_does_not_panic ok ok
# With the old hashes in one copy and the new ones in the other.
expect $b aa::aa_line_rgb565 ok ok
for copy in without with; do
    if ! grep -q '^test result: ok. 10 passed' "$scratch/$copy-$b.log"; then
        fail "tests/aa_clipped_targets.rs $copy the patches"
    fi
done
echo "The pixels that differ in the chart of the changed hashes, without the patch:"
grep -E '^(Point .*unmoved|not the exact)' "$scratch/without-$b.log" | sed 's/^/      /' || true

if [ "$failed" -ne 0 ]; then
    for log in "$scratch"/*.log; do
        grep -E '^error|panicked' -A 6 "$log" | head -n 20 | sed "s|^|$(basename "$log" .log): |" || true
    done
    echo "FAIL ($SECONDS s)"
    exit 1
fi
echo "PASS ($SECONDS s)"
