#!/usr/bin/env bash
# Checks stacked-fill-runs.patch: applies it to a scratch copy of the library,
# runs the stacked tests there, and compares what AnimatedStackedLineChart
# draws for random charts (stacked_fill_frames.rs) without and with the patch.
# Every chart must write the same pixels, equally often, and leave the same
# picture, with no more fill_solid calls than before and fewer over all charts.
#
#   check.sh [--tree <checkout>] [configuration...]
#   check.sh --self-test
#
#   configuration  all-features or a maths backend (default: all six)
#   --tree         check the library of another checkout (default: this one)
#   --self-test    damage the patch in five ways; each must be refused
#
# The library is only read. Everything is built in a new directory under $TMPDIR,
# which must be set, and removed at the end. No frame hash is stored here.
#
# Exit status:
#   0  all of this is so, or the library contains the change already
#   1  a test fails, a drawing differs, or the patch saves no calls
#   2  wrong usage, or a tool is missing
#   3  the patch does not apply, or a build failed
set -Eeuo pipefail
export LC_ALL=C CARGO_TERM_COLOR=never
trap 'echo "check.sh: line $LINENO failed" >&2; exit 3' ERR

here=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
tree=$(cd "$here/../../../.." && pwd)
all=(all-features floating-point libm-math fixed-point integer-math cordic-math)

stop() {
    echo "check.sh: ${*:2}" >&2
    exit "$1"
}

configs=()
self_test=
patch=${STACKED_FILL_PATCH:-$here/stacked-fill-runs.patch} # set by --self-test
while [ $# -gt 0 ]; do
    case $1 in
        --self-test) self_test=1 ;;
        --tree)
            if [ $# -lt 2 ] || [ ! -d "$2/src" ]; then stop 2 "--tree needs a checkout of the library"; fi
            tree=$(cd "$2" && pwd)
            shift
            ;;
        *)
            [[ " ${all[*]} " == *" $1 "* ]] || stop 2 "unknown argument '$1' (${all[*]})"
            configs+=("$1")
            ;;
    esac
    shift
done
[ "${#configs[@]}" -gt 0 ] || configs=("${all[@]}")
[ -d "${TMPDIR:-}" ] || stop 2 "TMPDIR must name a directory; the builds go there"
for tool in cargo git tar; do
    command -v "$tool" >/dev/null || stop 2 "$tool not found"
done
[ -f "$patch" ] || stop 2 "$patch not found"
# Settings from outside that would change what is built, or where.
unset CARGO_BUILD_TARGET CARGO_TARGET_DIR CARGO_BUILD_TARGET_DIR CARGO_BUILD_BUILD_DIR \
    RUSTFLAGS CARGO_ENCODED_RUSTFLAGS CARGO_BUILD_RUSTFLAGS
export CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0 CARGO_INCREMENTAL=0

work=$(mktemp -d "$TMPDIR/stacked-fill-runs.XXXXXX")
work=$(cd "$work" && pwd)
trap 'rm -rf "${work:?}"' EXIT

if [ -n "$self_test" ]; then
    # damage <name> <expected status> <expected text> <sed command>
    damage() {
        local got=0 dir=$work/$1
        mkdir "$dir"
        sed "$4" "$here/stacked-fill-runs.patch" >"$dir/patch"
        if cmp -s "$dir/patch" "$here/stacked-fill-runs.patch"; then
            echo "FAIL $1: the patch was not changed"
            return 1
        fi
        TMPDIR=$dir STACKED_FILL_PATCH=$dir/patch "$here/check.sh" --tree "$tree" all-features \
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
    # A half rounds the other way on an edge that goes left.
    damage left-rounding 1 '^DIFF .*charts are drawn differently' \
        's|^\(+ *rem: if sign < 0 { \)(rows - 1) / 2|\1rows / 2|' || failed=1
    damage crossing-ignored 1 '^DIFF .*charts are drawn differently' \
        's/^\(+ *let crossed = \).*;$/\1false;/' || failed=1
    damage run-too-long 1 '^DIFF .*charts are drawn differently' \
        's/y\.abs_diff(held_top)),$/y.abs_diff(held_top) + 1),/' || failed=1
    damage old-count 1 '^DIFF .*tests fail' \
        's/^\(+const LINES: .*\) 620,/\1 621,/' || failed=1
    damage other-context 3 'does not apply' \
        's/^     \/\/\/ First and last column/     \/\/\/ First or last column/;s/^ \(.*\)fn row_span(/ \1fn row_spam(/' ||
        failed=1
    [ "$failed" -eq 0 ] || exit 1
    echo "== self-test passed"
    exit 0
fi

# The files of the checkout as they are now, without ignored build trees.
copy=$work/tree
mkdir "$copy"
(cd "$tree" && git ls-files -z --cached --others --exclude-standard |
    while IFS= read -r -d '' f; do [ ! -e "$f" ] || printf '%s\0' "$f"; done |
    tar --null -T - -cf -) | tar -x -C "$copy"
[ ! -f "$tree/Cargo.lock" ] || cp "$tree/Cargo.lock" "$copy"

# git must not take the copy for a part of a repository around it, or it would
# skip a patch silently.
in_copy() { (cd "$copy" && GIT_CEILING_DIRECTORIES=$work git apply "$@"); }

# Without its part for src/ the patch would count as landed.
grep -q '^+++ b/src/chart/stacked\.rs' "$patch" || stop 3 "the patch has no change of src/chart/stacked.rs"
if in_copy --reverse --check --include='src/*' "$patch" 2>/dev/null; then
    echo "LANDED the library contains the change of stacked-fill-runs.patch"
    echo "== nothing to check; this directory can be deleted"
    exit 0
fi
in_copy --check "$patch" || stop 3 "stacked-fill-runs.patch does not apply"

# Every test file that draws or holds stacked line data, before this finding's
# own file joins them.
tests=(--lib)
while read -r f; do
    f=${f##*/}
    tests+=(--test "${f%.rs}")
done < <(cd "$copy" && grep -lE 'StackedLine|StackedData|stacked_line' tests/*.rs)
cp "$here/stacked_fill_frames.rs" "$copy/tests"

features() {
    if [ "$1" = all-features ]; then
        echo --all-features
    else
        echo "--no-default-features --features $1,basic-charts,advanced-charts,heatmap,box-plot,error-bars"
    fi
}
# frames <side> <configuration>
frames() {
    # shellcheck disable=SC2046 # the words of features are separate arguments
    (cd "$copy" && cargo test $(features "$2") --target-dir "$work/target" \
        --test stacked_fill_frames -- --nocapture) >"$work/$1.$2.log" 2>&1 || {
        cat "$work/$1.$2.log" >&2
        stop 3 "stacked_fill_frames does not build or run ($1, $2)"
    }
    grep '^FRAME ' "$work/$1.$2.log" >"$work/$1.$2.frames"
    grep '^CALLS ' "$work/$1.$2.log" >"$work/$1.$2.calls"
}

for c in "${configs[@]}"; do frames without "$c"; done
in_copy "$patch"
echo "PATCH stacked-fill-runs.patch applied"

status=0
bad() {
    echo "DIFF $*"
    status=1
}
for c in "${configs[@]}"; do
    failed=0
    # shellcheck disable=SC2046
    (cd "$copy" && cargo test --no-fail-fast $(features "$c") --target-dir "$work/target" "${tests[@]}") \
        >"$work/tests.$c" 2>&1 || failed=1
    if ! grep -q '^test result' "$work/tests.$c"; then
        cat "$work/tests.$c" >&2
        stop 3 "the tests do not build ($c)"
    fi
    passed=$(awk '/^test result:/ { n += $4 } END { print n + 0 }' "$work/tests.$c")
    if [ "$failed" -ne 0 ]; then
        bad "$c: tests fail"
        grep -E -A 4 'panicked|^error' "$work/tests.$c" | head -n 30 || true
    else
        echo "TESTS $c: $passed passed"
    fi
    # The three changed test files must have run tests, not been compiled out.
    for t in stacked_line_backends_draw_calls stacked_backends_draw_calls stacked_line_spans; do
        awk -v t="tests/$t.rs" '$1 == "Running" { here = $2 == t }
            here && /^running [1-9]/ { found = 1 } END { exit !found }' "$work/tests.$c" ||
            bad "$c: tests/$t.rs ran no test"
    done

    frames with "$c"
    count=$(wc -l <"$work/without.$c.frames")
    drawn=$(grep -c ' Ok(())$' "$work/without.$c.frames" || true)
    [ "$count" -gt 0 ] || bad "$c: no chart was drawn"
    if cmp -s "$work/without.$c.frames" "$work/with.$c.frames"; then
        echo "SAME $c: $count charts ($drawn drawn, the rest refused alike)"
    else
        differ=$(diff "$work/without.$c.frames" "$work/with.$c.frames" | grep -c '^>' || true)
        bad "$c: $differ of $count charts are drawn differently, the first:"
        diff "$work/without.$c.frames" "$work/with.$c.frames" | head -n 6 || true
    fi
    read -r before after more < <(paste -d ' ' "$work/without.$c.calls" "$work/with.$c.calls" |
        awk '{ a += $3; b += $6; if ($6 > $3) m++ } END { print a + 0, b + 0, m + 0 }')
    echo "CALLS $c: fill_solid calls $before -> $after"
    [ "$more" -eq 0 ] || bad "$c: $more charts need more fill calls"
    [ "$after" -lt "$before" ] || bad "$c: fill calls do not fall"
done

if [ "$status" -eq 0 ]; then echo "== passed"; else echo "== failed" >&2; fi
exit "$status"
