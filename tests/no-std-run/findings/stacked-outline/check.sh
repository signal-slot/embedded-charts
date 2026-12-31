#!/usr/bin/env bash
# Checks stacked-outline.patch: copies the library twice, applies
# stacked-fill-runs.patch (unless it has landed) and then this patch to one
# copy, and runs the stacked tests there. If the random charts of the fill
# finding are still stored, both copies draw them, and every finished picture
# must be the same.
#
#   check.sh [--tree <checkout>] [configuration...]
#   check.sh --self-test
#
#   configuration  all-features (default), a maths backend, or all for the six
#   --tree         check the library of another checkout (default: this one)
#   --self-test    damage the patch in four ways; each must be refused
#
# The library is only read. Everything is built in a new directory under
# ${TMPDIR:-target} and removed at the end.
#
# Exit status:
#   0  the tests pass and no picture differs, or the patch has landed already
#   1  a test fails or a picture differs
#   2  wrong usage, or a tool is missing
#   3  a patch does not apply, or a build failed
set -Eeuo pipefail
export LC_ALL=C CARGO_TERM_COLOR=never
trap 'echo "check.sh: line $LINENO failed" >&2; exit 3' ERR

here=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
tree=$(cd "$here/../../../.." && pwd)
fill=$here/../stacked-fill-runs
patch=${STACKED_OUTLINE_PATCH:-$here/stacked-outline.patch} # set by --self-test
all=(all-features floating-point libm-math fixed-point integer-math cordic-math)

stop() {
    echo "check.sh: ${*:2}" >&2
    exit "$1"
}

configs=()
self_test=
while [ $# -gt 0 ]; do
    case $1 in
        --self-test) self_test=1 ;;
        --tree)
            if [ $# -lt 2 ] || [ ! -d "$2/src" ]; then stop 2 "--tree needs a checkout of the library"; fi
            tree=$(cd "$2" && pwd)
            shift
            ;;
        all) configs=("${all[@]}") ;;
        *)
            [[ " ${all[*]} " == *" $1 "* ]] || stop 2 "unknown argument '$1' (all ${all[*]})"
            configs+=("$1")
            ;;
    esac
    shift
done
[ "${#configs[@]}" -gt 0 ] || configs=(all-features)
for tool in cargo git tar; do
    command -v "$tool" >/dev/null || stop 2 "$tool not found"
done
[ -f "$patch" ] || stop 2 "$patch not found"
# Settings from outside that would change what is built, or where.
unset CARGO_BUILD_TARGET CARGO_TARGET_DIR CARGO_BUILD_TARGET_DIR CARGO_BUILD_BUILD_DIR \
    RUSTFLAGS CARGO_ENCODED_RUSTFLAGS CARGO_BUILD_RUSTFLAGS
export CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0 CARGO_INCREMENTAL=0

temporary=${TMPDIR:-$tree/target}
mkdir -p "$temporary"
work=$(mktemp -d "$temporary/stacked-outline.XXXXXX")
work=$(cd "$work" && pwd)
trap 'rm -rf "${work:?}"' EXIT

if [ -n "$self_test" ]; then
    # damage <name> <expected status> <expected text> <sed command>
    damage() {
        local got=0 dir=$work/$1
        mkdir "$dir"
        sed "$4" "$here/stacked-outline.patch" >"$dir/patch"
        if cmp -s "$dir/patch" "$here/stacked-outline.patch"; then
            echo "FAIL $1: the patch was not changed"
            return 1
        fi
        TMPDIR=$dir STACKED_OUTLINE_PATCH=$dir/patch "$here/check.sh" --tree "$tree" \
            >"$dir/log" 2>&1 || got=$?
        if [ "$got" -eq "$2" ] && grep -q "$3" "$dir/log"; then
            echo "REFUSED $1: status $got, $(grep -m 1 "$3" "$dir/log")"
        else
            cat "$dir/log"
            echo "FAIL $1: status $got instead of $2, or no '$3'"
            return 1
        fi
    }
    failed=0
    # One at a time: each builds the library and its tests.
    # The middle line is also left out where the area does not hold it.
    damage middle-shallow 1 '^DIFF .*charts look different' \
        's/^+    height > 0 && height >= width && /+    height > 0 \&\& /' || failed=1
    # The outline steps sideways one error too early.
    damage early-step 1 '^DIFF .*tests fail' \
        's/^+        if self.error > 0 {/+        if self.error >= 0 {/' || failed=1
    damage old-limit 1 '^DIFF .*tests fail' \
        's/^\(+.*(10, \)1_247,/\11_246,/' || failed=1
    damage other-context 3 'does not apply' \
        's/^-    fn cumulative_at(/-    fn cumulative_of(/' || failed=1
    [ "$failed" -eq 0 ] || exit 1
    echo "== self-test passed"
    exit 0
fi

# The files of the checkout as they are now, without ignored build trees.
for side in before after; do
    mkdir "$work/$side"
    (cd "$tree" && git ls-files -z --cached --others --exclude-standard |
        while IFS= read -r -d '' f; do [ ! -e "$f" ] || printf '%s\0' "$f"; done |
        tar --null -T - -cf -) | tar -x -C "$work/$side"
    [ ! -f "$tree/Cargo.lock" ] || cp "$tree/Cargo.lock" "$work/$side"
done

# git must not take the copy for a part of a repository around it, or it would
# skip a patch silently.
in_copy() { (cd "$work/after" && GIT_CEILING_DIRECTORIES=$work git apply "$@"); }
landed() { in_copy --reverse --check --include='src/*' "$1" 2>/dev/null; }

# Without its part for src/ the patch would count as landed.
grep -q '^+++ b/src/chart/stacked\.rs' "$patch" || stop 3 "the patch has no change of src/chart/stacked.rs"
if landed "$patch"; then
    echo "LANDED the library contains the change of stacked-outline.patch"
    echo "== nothing to check; this directory can be deleted"
    exit 0
fi
if [ ! -f "$fill/stacked-fill-runs.patch" ] || landed "$fill/stacked-fill-runs.patch"; then
    echo "PATCH stacked-fill-runs.patch has landed or is no longer stored"
else
    in_copy "$fill/stacked-fill-runs.patch" || stop 3 "stacked-fill-runs.patch does not apply"
    echo "PATCH stacked-fill-runs.patch applied"
fi
in_copy "$patch" || stop 3 "stacked-outline.patch does not apply"
echo "PATCH stacked-outline.patch applied"

# Every test file that draws or holds stacked line data.
tests=(--lib)
while read -r f; do
    f=${f##*/}
    tests+=(--test "${f%.rs}")
done < <(cd "$work/after" && grep -lE 'StackedLine|StackedData|stacked_line' tests/*.rs)
changed=(everyday_data robustness_stacked dashboard_panel_target_charts stacked_line_spans)

pictures=
if [ -f "$fill/stacked_fill_frames.rs" ]; then
    pictures=1
    for side in before after; do cp "$fill/stacked_fill_frames.rs" "$work/$side/tests"; done
else
    echo "NOTE no stacked_fill_frames.rs: the random charts are not compared"
fi

# run <side> <configuration> <cargo test arguments...>
run() {
    local features=(--all-features)
    [ "$2" = all-features ] ||
        features=(--no-default-features --features "$2,basic-charts,advanced-charts,heatmap,box-plot,error-bars")
    (cd "$work/$1" && cargo test --no-fail-fast "${features[@]}" --target-dir "$work/target-$1" "${@:3}")
}
# frames <side> <configuration>: chart, hash of its picture, result.
frames() {
    run "$1" "$2" --test stacked_fill_frames -- --nocapture >"$work/$1.$2.log" 2>&1 || return 1
    awk '$1 == "FRAME" { $3 = $5 = ""; print }' "$work/$1.$2.log" >"$work/$1.$2.frames"
}

status=0
bad() {
    echo "DIFF $*"
    status=1
}
for c in "${configs[@]}"; do
    # Both copies are built at the same time, each in its own directory.
    before=
    if [ -n "$pictures" ]; then
        frames before "$c" &
        before=$!
    fi
    failed=0
    run after "$c" "${tests[@]}" >"$work/tests.$c" 2>&1 || failed=1
    if ! grep -q '^test result' "$work/tests.$c"; then
        cat "$work/tests.$c" >&2
        [ -z "$before" ] || wait "$before" || true
        stop 3 "the tests do not build ($c)"
    fi
    passed=$(awk '/^test result:/ { n += $4 } END { print n + 0 }' "$work/tests.$c")
    if [ "$failed" -ne 0 ]; then
        bad "$c: tests fail"
        grep -E '^test .* FAILED|^error' "$work/tests.$c" | head -n 30 || true
    else
        echo "TESTS $c: $passed passed"
    fi
    # The changed test files must have run tests, not been compiled out.
    for t in "${changed[@]}"; do
        awk -v t="tests/$t.rs" '$1 == "Running" { here = $2 == t }
            here && /^running [1-9]/ { found = 1 } END { exit !found }' "$work/tests.$c" ||
            bad "$c: tests/$t.rs ran no test"
    done

    [ -n "$pictures" ] || continue
    if ! wait "$before"; then
        cat "$work/before.$c.log" >&2
        stop 3 "stacked_fill_frames does not build or run (before, $c)"
    fi
    frames after "$c" || {
        cat "$work/after.$c.log" >&2
        stop 3 "stacked_fill_frames does not build or run (after, $c)"
    }
    count=$(wc -l <"$work/before.$c.frames")
    [ "$count" -gt 0 ] || bad "$c: no chart was drawn"
    if cmp -s "$work/before.$c.frames" "$work/after.$c.frames"; then
        echo "SAME $c: the pictures of $count charts"
    else
        differ=$(diff "$work/before.$c.frames" "$work/after.$c.frames" | grep -c '^>' || true)
        bad "$c: $differ of $count charts look different"
    fi
done

if [ "$status" -eq 0 ]; then echo "== passed"; else echo "== failed" >&2; fi
exit "$status"
