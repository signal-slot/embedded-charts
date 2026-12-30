#!/usr/bin/env bash
# Checks line-direct-fill.patch: applies it to a scratch copy of the library,
# runs the tests that the patch changes, and compares the frames of LineChart
# and CurveChart (line_fill_frames.rs) without and with the patch. No picture
# may change, fewer pixels must go through draw_iter, and a line or curve chart
# with flat data in a dashboard panel must send none that way (without
# anti-aliasing).
#
#   check.sh [--tree <checkout>] [configuration...]
#   check.sh --self-test
#
#   configuration  all-features or a maths backend (default: all six)
#   --tree         check the library of another checkout (default: this one)
#   --self-test    damage the patch in three ways; each must be refused
#
# The library is only read. Everything is built in a new directory under $TMPDIR,
# which must be set, and removed at the end. No frame hash is stored here.
#
# Exit status:
#   0  all of this is so, or the library contains the change already
#   1  a test fails, a picture changes, or the patch saves too little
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
patch=${LINE_FILL_PATCH:-$here/line-direct-fill.patch} # set by --self-test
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

work=$(mktemp -d "$TMPDIR/line-direct-fill.XXXXXX")
work=$(cd "$work" && pwd)
trap 'rm -rf "${work:?}"' EXIT

if [ -n "$self_test" ]; then
    # damage <name> <expected status> <expected text> <sed command>
    damage() {
        local got=0 dir=$work/$1
        mkdir "$dir"
        sed "$4" "$here/line-direct-fill.patch" >"$dir/patch"
        if cmp -s "$dir/patch" "$here/line-direct-fill.patch"; then
            echo "FAIL $1: the patch was not changed"
            return 1
        fi
        TMPDIR=$dir LINE_FILL_PATCH=$dir/patch "$here/check.sh" --tree "$tree" all-features \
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
    damage wider-fill 1 '^DIFF .*frames differ' \
        's/^+\( *axis_line_rect(a, b, width)\)\.map/+\1.map(|r| Rectangle::new(r.top_left, r.size + Size::new(1, 0))).map/' ||
        failed=1
    damage old-limit 1 '^DIFF .*curve_backends' 's/(49, 151, 0, 0, 7, 21)/(49, 151, 0, 0, 7, 20)/' || failed=1
    damage other-context 3 'does not apply' 's/^                     if let Some(w)/                     if let Some(width)/' ||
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
cp "$here/line_fill_frames.rs" "$copy/tests"

# git must not take the copy for a part of a repository around it, or it would
# skip a patch silently.
in_copy() { (cd "$copy" && GIT_CEILING_DIRECTORIES=$work git apply "$@"); }

# Without its part for src/ the patch would count as landed.
grep -q '^+++ b/src/chart/line\.rs' "$patch" || stop 3 "the patch has no change of src/chart/line.rs"
if in_copy --reverse --check --include='src/*' "$patch" 2>/dev/null; then
    echo "LANDED the library contains the change of line-direct-fill.patch"
    echo "== nothing to check; this directory can be deleted"
    exit 0
fi
in_copy --check "$patch" || stop 3 "line-direct-fill.patch does not apply"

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
        --test line_fill_frames -- --nocapture) >"$work/$1.$2.log" 2>&1 || {
        cat "$work/$1.$2.log" >&2
        stop 3 "line_fill_frames does not build or run ($1, $2)"
    }
    grep -E '^(FRAME|CALLS|PANEL) ' "$work/$1.$2.log" >"$work/$1.$2"
}

for c in "${configs[@]}"; do frames without "$c"; done
in_copy "$patch"
echo "PATCH line-direct-fill.patch applied"

status=0
bad() {
    echo "DIFF $*"
    status=1
}
changed=(curve_backends_draw_calls dashboard_backends_draw_calls dashboard_panel_target_charts
    line_gaps smoothed_fill_draw_calls smoothed_line_draw_calls)
for c in "${configs[@]}"; do
    names=()
    for t in "${changed[@]}"; do names+=(--test "$t"); done
    # shellcheck disable=SC2046
    (cd "$copy" && cargo test --no-fail-fast $(features "$c") --target-dir "$work/target" "${names[@]}") \
        >"$work/tests.$c" 2>&1 || true
    if ! grep -q '^test result' "$work/tests.$c"; then
        cat "$work/tests.$c" >&2
        stop 3 "the tests do not build ($c)"
    fi
    ok=1
    # shellcheck disable=SC2016 # the backquotes are in the output of cargo
    while read -r t; do
        bad "$c: $t fails"
        ok=0
    done < <(sed -n 's/^error: test failed, to rerun pass `--test \(.*\)`$/\1/p' "$work/tests.$c")
    # The smoothed_* files hold tests with floating-point only.
    files=$(grep -c '^test result: ok\. [1-9]' "$work/tests.$c" || true)
    want=4
    case $c in all-features | floating-point) want=6 ;; esac
    passed=$(awk '/^test result: ok/ { n += $4 } END { print n + 0 }' "$work/tests.$c")
    if [ "$ok" -eq 1 ] && [ "$files" -ne "$want" ]; then
        bad "$c: $files test files ran tests instead of $want"
        ok=0
    fi
    if [ "$ok" -eq 1 ]; then
        echo "TESTS $c: $passed passed in $files files"
    else
        grep -A 4 panicked "$work/tests.$c" | head -n 20 || true
    fi

    frames with "$c"
    count=$(grep -c '^FRAME ' "$work/without.$c")
    drawn=$(grep -c '^FRAME .* Ok(())$' "$work/without.$c" || true)
    differ=$(diff <(grep '^FRAME ' "$work/without.$c") <(grep '^FRAME ' "$work/with.$c") |
        grep -c '^>' || true)
    read -r _ iter0 fill0 < <(grep '^CALLS ' "$work/without.$c")
    read -r _ iter1 fill1 < <(grep '^CALLS ' "$work/with.$c")
    if ! cmp -s <(grep '^FRAME ' "$work/without.$c") <(grep '^FRAME ' "$work/with.$c"); then
        bad "$c: $differ of $count frames differ, the first:"
        diff <(grep '^FRAME ' "$work/without.$c") <(grep '^FRAME ' "$work/with.$c") | head -n 6 || true
    else
        echo "SAME $c: $count frames ($drawn drawn, the rest refused alike), draw_iter pixels" \
            "$iter0 -> $iter1, fill_solid calls $fill0 -> $fill1"
    fi
    [ "$iter1" -lt "$iter0" ] || bad "$c: draw_iter pixels do not fall ($iter0 -> $iter1)"

    # Flat data has nothing sloped: all of the line and its fill is rectangles.
    # panel <side>: the number of such cases and their draw_iter pixels
    panel() {
        awk '$1 == "PANEL" && $2 ~ /^(line|linear|spline|catmull-rom),flat,/ &&
            $2 !~ /aa=true/ { n++; p += $3 } END { print n + 0, p + 0 }' "$work/$1.$c"
    }
    read -r cases0 flat0 < <(panel without)
    read -r cases1 flat1 < <(panel with)
    if [ "$cases1" -gt 0 ] && [ "$cases0" -eq "$cases1" ] && [ "$flat0" -gt 0 ] && [ "$flat1" -eq 0 ]; then
        echo "PANEL $c: $cases1 flat charts in a dashboard panel, draw_iter pixels $flat0 -> $flat1"
    else
        bad "$c: flat charts in a dashboard panel: $cases0 -> $cases1 cases," \
            "draw_iter pixels $flat0 -> $flat1, want 0"
    fi
done

if [ "$status" -eq 0 ]; then echo "== passed"; else echo "== failed" >&2; fi
exit "$status"
