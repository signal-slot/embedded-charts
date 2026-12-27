#!/usr/bin/env bash
# Apply the library patches of this directory to a copy of a committed tree and
# run their regression tests before and after, with each maths backend alone
# and without one.
#
#   check-patches.sh [commit]      (default: HEAD)
#
# The working tree is only read. Scratch files go to a new directory under
# $TMPDIR, else under target/, which is removed at the end.
#
# The copies have no dev-dependencies. That avoids SDL and most of the build
# time, and it keeps `std` out of the library's own dependencies, so that it
# uses the same `f32` functions as on a processor without `std`.
#
# Exit status: 0 if every fault is either fixed by its patch or already fixed in
# src/, 1 if a check failed, 2 if the script could not run or a build failed
# without an error in the code.
set -euo pipefail

here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
root="$(git -C "$here" rev-parse --show-toplevel)"
rev="$(git -C "$root" rev-parse --verify --quiet "${1:-HEAD}^{commit}")" || {
    echo "error: no commit '${1:-HEAD}'" >&2
    exit 2
}

# The fixes in review that settle patches 8 and 9, and the aggregation rewrite
# that needs the port of patch 3. The render branch is made again from time to
# time: its known tips, the newest first; the first one the clone has is tested.
render_fixes=(
    b50bb6e96f6e9d2e939c82c1ca531d478ea06b55
    496dfe1a8e89c3bd8abd02e69e9927790a591851
)
render_branch=connected/01a2b774-29b7-721b-97b8-38b65df25a2f
aggregation_rewrite=fcae2be6ff5424aef285616b964570db89ce0868

backends=(floating-point libm-math fixed-point integer-math cordic-math none)
# A run that takes longer than this many seconds counts as a hang.
limit=60

# number | patch file | regression test | backends on which it fails without the
# patch. "-": no test; patches 8 and 9 hold only a test.
patches=(
    "1|01-ring-buffer-bounds-zero|ring_buffer_bounds_zero|all"
    "2|02-nice-bounds-zero|nice_bounds_zero_probe|not-libm"
    "3|03-median-nan|aggregation_median_nan|all"
    "4|04-nice-range-cuts-data|axes_nice_range|no-float"
    "5|05-linear-scale-span|axis_scales_span|all"
    "6|06-log-scale-same-logarithm|axis_scales_log_range|all"
    "7|07-gauge-comments|-|-"
    "8|08-clip-line-test-only|render_clip_line_extremes|all"
    "9|09-frame-clock-test-only|render_frame_clock_overflow|all"
)
port=03-median-nan.port-for-aggregation-rewrite

base="${TMPDIR:-$root/target}"
mkdir -p "$base"
work="$(mktemp -d "$base/library-patches.XXXXXX")"
# Absolute, also for a relative TMPDIR: `git apply` below silently skips every
# patch if its ceiling is a relative path inside a repository
work="$(cd "$work" && pwd)"
trap 'rm -rf "$work"' EXIT
# Cargo and rustup take their configuration from the directories above the
# current one, not above the manifest: the caller's may set another target
cd "$work"
mkdir "$work/out" "$work/target"
# Smaller and faster builds; several of them run side by side
export CARGO_PROFILE_DEV_DEBUG=0 CARGO_INCREMENTAL=0 CARGO_BUILD_JOBS=2
# The output is parsed
export CARGO_TERM_COLOR=never

bad=0
fail() {
    echo "FAIL  $*"
    bad=1
}

# make_tree <name> <commit>: copy a committed tree, without dev-dependencies
make_tree() {
    mkdir "$work/$1"
    git -C "$root" archive "$2" Cargo.toml Cargo.lock README.md src tests benches examples |
        tar -x -C "$work/$1"
    awk '/^\[/ { skip = ($0 == "[dev-dependencies]") } !skip' \
        "$work/$1/Cargo.toml" >"$work/$1/Cargo.toml.new"
    # Written inside the tree: a cargo running in another tree would take a
    # Cargo.toml above the trees, even a short-lived one, for its workspace
    mv "$work/$1/Cargo.toml.new" "$work/$1/Cargo.toml"
    # A workspace of its own: cargo must not join one above the scratch directory,
    # such as the repository's when this is under target/
    grep -q '^\[workspace\]' "$work/$1/Cargo.toml" || printf '\n[workspace]\n' >>"$work/$1/Cargo.toml"
    # Settle Cargo.lock once: the parallel runs must not rewrite it
    cargo metadata --format-version 1 --manifest-path "$work/$1/Cargo.toml" >/dev/null 2>"$work/out/metadata.log" || {
        cat "$work/out/metadata.log" >&2
        exit 2
    }
}

# apply <tree> <patch> [git apply options]; the ceiling keeps git from taking
# the scratch tree for a part of the repository around it
apply() {
    local tree="$work/$1" patch="$here/$2.patch"
    shift 2
    (cd "$tree" && GIT_CEILING_DIRECTORIES="$work" git apply "$@" "$patch") 2>>"$work/out/apply.log"
}

# add_test <tree> <patch>: only the regression test, over a landed one
add_test() {
    rm -f "$work/$1/tests/$3.rs"
    apply "$1" "$2" --include='tests/*'
}

# Patch 2 has no test for the repository: there a dev-dependency brings `std`
# into the build of the library, and its `round` hides the fault.
probe() {
    cat >"$work/$1/tests/nice_bounds_zero_probe.rs" <<'EOF'
use core::hint::black_box;
use embedded_charts::data::DataBounds;

#[test]
fn the_upper_limit_has_the_sign_it_has_on_a_small_processor() {
    let max_y = black_box(-0.0f32);
    let bounds = DataBounds::new(-0.0, 10.0, black_box(-10.0), max_y).unwrap();
    let nice = bounds.nice_bounds();
    assert_eq!(nice.max_y, 0.0);
    // Only libm's `round` keeps the sign; it does so everywhere
    let negative = cfg!(all(feature = "libm-math", not(feature = "floating-point")));
    assert_eq!(nice.max_y.is_sign_negative(), negative, "{:?}", nice.max_y);
}
EOF
}

# run <tree> <backend> <cargo profile option or ""> <test>...: build once, then
# run each test alone and leave "<verdict> <detail>" in out/<tree>.<backend>.<test>
run() {
    local tree="$1" backend="$2" profile="$3" log out status t verdict detail source program filter
    shift 3
    local features="basic-charts,animations" tag="$tree.$backend$profile" targets=() options=()
    [ "$backend" = none ] || features="$backend,$features"
    [ -z "$profile" ] || options+=("$profile")
    for t in "$@"; do
        if [ "$t" = lib ]; then targets+=(--lib); else targets+=(--test "$t"); fi
    done
    log="$work/out/$tag.$1.build.log"
    # A build directory of its own: cargo gives the same names to the builds of
    # two trees, so one could take the other's. The second variable overrides a
    # build directory that the caller's cargo settings share between builds.
    export CARGO_TARGET_DIR="$work/target/$tag.$1"
    export CARGO_BUILD_BUILD_DIR="$CARGO_TARGET_DIR"
    cp -a "$work/target/dependencies" "$CARGO_TARGET_DIR"
    options+=(--manifest-path "$work/$tree/Cargo.toml" --no-default-features --features "$features")
    if ! cargo test --no-run "${options[@]}" "${targets[@]}" >"$log" 2>&1; then
        for t in "$@"; do echo "ERROR does not build" >"$work/out/$tag.$t"; done
        tail -n 30 "$log" >&2
        # Without an error in the code this says nothing about the library
        grep -Eq '^ *--> (src|tests)/' "$log" || echo "$tag" >>"$work/out/broken"
        return
    fi
    for t in "$@"; do
        out="$work/out/$tag.$t"
        # "  Executable tests/<name>.rs (<program>)", or "unittests src/lib.rs"
        source="tests/$t.rs" filter=()
        [ "$t" != lib ] || source="unittests src/lib.rs" filter=(min_and_max_order_the_zeros)
        program="$(sed -n "s|^ *Executable $source (\(.*\))\$|\1|p" "$log")"
        status=0
        timeout -k 5 "$limit" "$program" "${filter[@]}" >"$out.log" 2>&1 || status=$?
        # "test result: FAILED. 1 passed; 5 failed; ..."
        detail="$(sed -n 's/^test result: [A-Za-z]*\. \([0-9]*\) passed; \([0-9]*\) failed.*/\1 \2/p' "$out.log")"
        verdict=ERROR
        if [ "$status" = 124 ] || [ "$status" = 137 ]; then
            verdict=FAILS detail="(stopped after $limit s)"
        elif [[ "$detail" =~ ^([0-9]+)\ ([0-9]+)$ ]]; then
            local passed="${BASH_REMATCH[1]}" failed="${BASH_REMATCH[2]}"
            detail="($failed of $((passed + failed)) tests)"
            if [ "$status" != 0 ] && [ "$failed" != 0 ]; then
                verdict=FAILS
            elif [ "$status" = 0 ] && [ "$failed" = 0 ] && [ "$passed" != 0 ]; then
                verdict=PASSES detail="($passed tests)"
            fi
            ! grep -q 'did not return' "$out.log" || detail+=", with a hang"
        else
            detail="no test result"
        fi
        echo "$verdict $detail" >"$out"
    done
}

# result <tree> <backend> <test>: verdict and detail of a run
result() { cat "$work/out/$1.$2.$3" 2>/dev/null || echo "ERROR not run"; }

echo "Library patches on ${rev:0:12}, $(rustc --version)"
make_tree before "$rev"
make_tree after "$rev"

# How each patch meets the tree: applies, landed, or stale
declare -A state
port_used=no
tests=()
for entry in "${patches[@]}"; do
    IFS='|' read -r n file test _ <<<"$entry"
    if [ "$n" -ge 8 ]; then
        state[$n]="test-only"
    elif apply after "$file" --exclude='tests/*'; then
        state[$n]=applies
    elif apply before "$file" --exclude='tests/*' --reverse --check; then
        state[$n]=landed
    elif [ "$n" = 3 ] && apply after "$port"; then
        # The aggregation rewrite is in src/
        state[$n]=applies port_used=yes
    else
        state[$n]=stale
    fi
    [ "$test" != - ] || continue
    tests+=("$test")
    [ "$n" != 2 ] || continue
    for tree in before after; do
        add_test "$tree" "$file" "$test" || fail "patch $n $file: its test does not apply"
    done
done
probe before
probe after

# Build the dependencies once, for the runs to copy. No run enables all the
# backends, so none takes over this build of the library.
warm_up() {
    CARGO_TARGET_DIR="$work/target/dependencies" CARGO_BUILD_BUILD_DIR="$work/target/dependencies" \
        cargo build --quiet "$@" \
        --manifest-path "$work/before/Cargo.toml" --no-default-features \
        --features "basic-charts,animations,$(IFS=, && echo "${backends[*]:0:5}")"
}
warm_up || exit 2
warm_up --release || exit 2

have() { git -C "$root" cat-file -e "$1^{commit}" 2>/dev/null; }

# At most one job per processor, four at the most: each needs up to 1 GB
jobs="$(nproc)"
[ "$jobs" -le 4 ] || jobs=4
start() {
    while [ "$(jobs -rp | wc -l)" -ge "$jobs" ]; do wait -n || true; done
    run "$@" &
}

# The release run waits for the hang, so it starts first
start before floating-point --release render_clip_line_extremes
render_fix=
for commit in "${render_fixes[@]}"; do
    if have "$commit"; then
        render_fix=$commit
        break
    fi
done
if [ -n "$render_fix" ]; then
    make_tree render "$render_fix"
    for file in 08-clip-line-test-only 09-frame-clock-test-only; do
        apply render "$file" || fail "$file does not apply to the fix in review"
    done
    start render floating-point "" render_clip_line_extremes render_frame_clock_overflow
    start render floating-point --release render_clip_line_extremes
fi
if have "$aggregation_rewrite"; then
    for tree in rewrite ported; do
        make_tree "$tree" "$aggregation_rewrite"
        apply "$tree" 03-median-nan --include='tests/*' || fail "the test of patch 3 does not apply to the rewrite"
    done
    ported=yes
    apply ported "$port" || ported=no
    start rewrite floating-point "" aggregation_median_nan aggregation_median_order
    start ported floating-point "" aggregation_median_nan aggregation_median_order
fi
# The unit test of min_f32 and max_f32; they do not depend on the backend
start after none "" lib
for backend in "${backends[@]}"; do
    start before "$backend" "" "${tests[@]}"
    start after "$backend" "" "${tests[@]}"
done
wait

# fails_without <expectation> <backend>: whether the fault shows on the host
fails_without() {
    case "$1/$2" in
    all/* | no-float/fixed-point | no-float/integer-math | no-float/cordic-math | no-float/none) return 0 ;;
    not-libm/libm-math | no-float/*) return 1 ;;
    not-libm/*) return 0 ;;
    esac
}

for entry in "${patches[@]}"; do
    IFS='|' read -r n file test expect <<<"$entry"
    echo
    [ "$n" != 3 ] || [ "$port_used" = no ] || file="$port"
    echo "Patch $n $file: ${state[$n]}"
    fixed=0 open=0
    for backend in "${backends[@]}"; do
        label="$n $backend:"
        if [ "$test" = - ]; then
            # Every run of the patched tree builds the library with this patch
            after="$(result after "$backend" "${tests[0]}")"
            if [ "${after%% *}" = PASSES ]; then
                echo "ok    $label comments only, the library builds"
            else
                fail "$label ${after#* }"
            fi
            continue
        fi
        before="$(result before "$backend" "$test")"
        after="$(result after "$backend" "$test")"
        text="$label without: ${before,,}; with: ${after,,}"
        [ "${state[$n]}" != test-only ] || text="$label on this commit: ${before,,}"
        case "${before%% *}" in
        PASSES) fails_without "$expect" "$backend" && fixed=$((fixed + 1)) ;;
        FAILS) open=$((open + 1)) ;;
        *)
            fail "$text"
            continue
            ;;
        esac
        if [ "${state[$n]}" = test-only ]; then
            echo "ok    $text"
        elif [ "${after%% *}" != PASSES ]; then
            fail "$text"
        elif [ "${before%% *}" = FAILS ] && ! fails_without "$expect" "$backend"; then
            fail "$text (this backend should not show the fault)"
        elif [ "${before%% *}" = PASSES ] && [ "${state[$n]}" = applies ] && fails_without "$expect" "$backend"; then
            fail "$text (the test should fail without the patch)"
        else
            echo "ok    $text"
        fi
    done
    case "${state[$n]}" in
    landed) echo "note  patch $n: its change is already in src/" ;;
    stale)
        if [ "$test" != - ] && [ "$open" = 0 ] && [ "$fixed" != 0 ]; then
            echo "note  patch $n no longer applies: src/ already has another fix, its test passes"
        else
            fail "patch $n $file no longer applies and its change is not in src/"
        fi
        ;;
    test-only)
        if [ "$open" = 0 ]; then
            echo "note  patch $n: the fault is already fixed in src/"
        elif [ "$fixed" = 0 ]; then
            echo "note  patch $n: the fault is still in src/; its fix is in review"
        else
            fail "patch $n: fixed on some backends only"
        fi
        ;;
    esac
    if [ "$n" = 1 ]; then
        after="$(result after none lib)"
        text="1 none: unit test of min_f32 and max_f32: ${after,,}"
        if [ "${after%% *}" = PASSES ]; then
            echo "ok    $text"
        elif [ "${state[1]}" = stale ]; then
            echo "note  $text"
        else
            fail "$text"
        fi
    fi
    if [ "$n" = 8 ]; then
        before="$(result before floating-point--release "$test")"
        echo "ok    8 floating-point in release, on this commit: ${before,,}"
        [ "${before%% *}" != ERROR ] || fail "8 in release: ${before#* }"
        # The hang exists only without overflow checks
        [ "$open" = 0 ] || [[ "$before" == *hang* ]] || fail "8 in release: no hang seen"
        [ "$open" != 0 ] || [ "${before%% *}" = PASSES ] || fail "8 in release: fault still there"
    fi
done

echo
echo "Fix in review for patches 8 and 9${render_fix:+, ${render_fix:0:12}}"
if [ -n "$render_fix" ]; then
    for run in "floating-point|render_clip_line_extremes" "floating-point--release|render_clip_line_extremes" \
        "floating-point|render_frame_clock_overflow"; do
        got="$(result render "${run%|*}" "${run#*|}")"
        text="${run#*|} (${run%|*}): ${got,,}"
        if [ "${got%% *}" = PASSES ]; then echo "ok    $text"; else fail "$text"; fi
    done
else
    echo "SKIP  this clone has none of the known versions of the render fix:"
    printf '      %.12s\n' "${render_fixes[@]}"
    echo "      fetch $render_branch from the remote"
fi

echo
echo "Port of patch 3 on the aggregation rewrite, ${aggregation_rewrite:0:12}"
if have "$aggregation_rewrite"; then
    [ "$ported" = yes ] || fail "$port does not apply"
    before="$(result rewrite floating-point aggregation_median_nan)"
    after="$(result ported floating-point aggregation_median_nan)"
    order="$(result ported floating-point aggregation_median_order)"
    text="aggregation_median_nan without: ${before,,}; with: ${after,,}; aggregation_median_order with: ${order,,}"
    if [ "${before%% *}/${after%% *}/${order%% *}" = FAILS/PASSES/PASSES ]; then
        echo "ok    $text"
    else
        fail "$text"
    fi
else
    echo "SKIP  this clone does not have the commit"
fi

echo
if [ -e "$work/out/broken" ]; then
    echo "error: builds failed without an error in the code, see above; no verdict" >&2
    exit 2
fi
if [ "$bad" = 0 ]; then echo "PASS ($SECONDS s)"; else echo "FAIL ($SECONDS s)"; fi
exit "$bad"
