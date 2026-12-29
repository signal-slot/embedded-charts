#!/usr/bin/env bash
# Applies aa-sqrt.patch to a scratch copy of the library and runs
# aa_square_root.rs without and with it, and with it also the tests whose stored
# pictures the patch changes. Prints the wrong pixels of the line chart with
# their cause.
#
#   check.sh [<library tree>]      (default: the tree that holds this directory)
#
# The tree is only read. The scratch directory is made under $TMPDIR, which must
# be set, and removed at the end. The copies have no dev-dependencies: that
# avoids SDL and keeps `std` out of the library's dependencies.
#
# Only floating-point is run. `anti-aliasing` enables it, and it outranks the
# other maths backends; the script checks that naming another one changes nothing.
#
# Exit status: 0 the patch applies, each test fails without it and passes with
# it; 1 a check failed; 2 wrong usage, a tool is missing or the script itself
# failed.
set -Eeuo pipefail
export LC_ALL=C
trap 'echo "check.sh: line $LINENO failed" >&2; exit 2' ERR

here=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
patch=aa-sqrt
# The test files that the patch changes.
changed=(aa_chart_baseline aa_clipped_targets aa_draw_calls aa_line_draw_calls
    aa_pie_scatter_draw_calls aa_pie_scatter_variants_baseline aa_polyline_reference
    aa_scatter_border coverage_rest_draw_errors smoothed_fill_baseline
    smoothed_line_edge_cases)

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

scratch=$(mktemp -d "$TMPDIR/aa-sqrt.XXXXXX")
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
if apply without "$patch" --check && apply with "$patch"; then
    echo "ok    $patch.patch applies"
else
    fail "$patch.patch does not apply (landed, or the source changed)"
    exit 1
fi

# run <copy> <log> <features> <cargo test arguments>: output in <log>.log
run() {
    local copy=$1 log=$2 features=$3
    shift 3
    cd "$scratch/$copy"
    cargo test --locked --no-fail-fast --no-default-features --features "$features" \
        --target-dir "$scratch/target-$log" "$@" -- --nocapture --test-threads=1 \
        >"$scratch/$log.log" 2>&1 || true
}
all=floating-point,line,pie,scatter,gauge,anti-aliasing
tests=()
for name in "${changed[@]}"; do tests+=(--test "$name"); done
run without without "$all" --test aa_square_root &
run with with "$all" --test aa_square_root "${tests[@]}" &
wait
# The backend that ranks next, named alone beside anti-aliasing.
run without other libm-math,line,pie,anti-aliasing --test aa_square_root &
# Does the comment in src/ keep its word? This test is part of the patch.
run with unit "$all" --lib render::aa::tests::sqrt &
wait

# expect <test> <log> <ok|FAILED>
expect() {
    local got
    # With --nocapture the result can stand on a line of its own.
    got=$(awk -v name="$1" '
        $1 == "test" && $2 == name { on = 1 }
        on && $NF ~ /^(ok|FAILED)$/ { print $NF; exit }' "$scratch/$2.log")
    if [ "$got" = "$3" ]; then
        echo "ok    $1, $2: $got"
    else
        fail "$1, $2: ${got:-did not run} instead of $3"
    fi
}
for name in line_has_the_exact_colours discs_and_rings_have_the_exact_colours \
    pie_has_the_exact_colours; do
    expect "$name" without FAILED
    expect "$name" with ok
done
expect render::aa::tests::sqrt_keeps_its_promise unit ok

# results <log>: number of test programs that passed
results() {
    grep -c '^test result: ok\.' "$scratch/$1.log" || true
}
want=$((${#changed[@]} + 1))
if [ "$(results with)" -eq "$want" ]; then
    echo "ok    the ${#changed[@]} changed test files pass with the patch"
else
    fail "$(results with) of $want test files pass with the patch"
fi
grep -E '^(wrong|disc|pie)|line:|disc 3|pie 5' "$scratch/without.log" | sed 's/^test .* \.\.\. //' >"$scratch/lines"
grep -E '^(wrong|disc|pie)|line:|disc 3|pie 5' "$scratch/other.log" | sed 's/^test .* \.\.\. //' >"$scratch/lines-other"
if [ -s "$scratch/lines" ] && cmp -s "$scratch/lines" "$scratch/lines-other"; then
    echo "ok    the same pixels with libm-math and anti-aliasing"
else
    fail "other pixels with libm-math and anti-aliasing"
fi
echo "Without the patch:"
sed 's/^/      /' "$scratch/lines"

if [ "$failed" -ne 0 ]; then
    for log in "$scratch"/*.log; do
        grep -E '^error|panicked' -A 6 "$log" | head -n 20 | sed "s|^|$(basename "$log" .log): |" || true
    done
    echo "FAIL ($SECONDS s)"
    exit 1
fi
echo "PASS ($SECONDS s)"
