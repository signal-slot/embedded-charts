#!/usr/bin/env bash
# Put every proposed library patch into one tree, in the order of README.md, and
# run the root tests there.
#
#   check.sh [--keep] [--apply-only] [commit] [name=ref]...
#
# `commit` (default: HEAD) is the tree to start from. `name=ref` replaces the
# branch of that name in `branches` below, for example when it was made again:
#
#   check.sh axes=origin/connected/<new branch>
#
# A fix that is already in `commit` is left out, and its branch is not needed.
# The working tree is only read. The scratch clone goes to $TMPDIR, else to
# target/, and is removed at the end; --keep leaves it. --apply-only runs no
# test: it answers in seconds whether the order still applies.
#
# Exit status: 0 if everything is in the tree and the tests pass, 1 if a merge, a
# patch or a test failed, 2 if a branch or a file is missing or the script could
# not run.
set -euo pipefail
export LC_ALL=C

here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
root="$(git -C "$here" rev-parse --show-toplevel)"
findings=tests/no-std-run/findings

# name | branch | commit that this order was tested with
branches=(
    "axes|connected/01a2afd1-562d-746c-8990-806e5741f1bd|d9eb3d1"
    "render|connected/01a2b113-d455-75c0-b87c-6b761e5b5f3a|ec3fc7c"
    "nice-range|connected/01a2b17d-0ba2-72ed-8e4a-ab17eff7cd1e|66995a1"
    "label-colour|connected/01a2b17d-1419-7535-bb2b-ad697619df59|4b51d66"
    "maths-accuracy|connected/01a2b11d-8a53-73e6-9d58-5f53e8f5a7e9|8e6cd84"
    "tick-steps|connected/01a2b17d-0377-7192-ac42-238b6473772e|949b807"
    "frame-timer|connected/01a2b0e4-74e3-7752-969b-ba47ef882cf4|0eca9c1"
)

# step | how | where it is stored | file | sign that it is in the start commit
#
# how:   merge  the whole branch
#        patch  a patch file
#        diff   the only ```diff block of a Markdown file
#        tests  only the changes of a patch file under tests/
#        copy   a test file, copied to tests/
# where: "main" is the start commit, "here" is this directory, anything else is
#        a branch of the list above, used if the start commit lacks the file
# sign:  files that all exist, separated by spaces, or `file:text`. A second
#        sign after ";" stands for another fix of the same fault.
lib="$findings/library-patches"
steps=(
    "axes|merge|axes|-|tests/robustness_axes.rs"
    "render|merge|render|-|tests/render_shape_fills.rs tests/render_primitives.rs tests/render_line_patterns.rs tests/render_frame_pacing.rs tests/render_frame_clock_wrap.rs tests/render_extreme_sizes.rs tests/render_gaps.rs"
    "01-ring-buffer-bounds-zero|patch|main|$lib/01-ring-buffer-bounds-zero.patch|src/math/mod.rs:fn min_f32"
    "02-nice-bounds-zero|patch|main|$lib/02-nice-bounds-zero.patch|src/data/bounds.rs:min_f32("
    "03-median-nan|patch|main|$lib/03-median-nan.patch|tests/aggregation_median_nan.rs"
    "04-nice-range-cuts-data|patch|main|$lib/04-nice-range-cuts-data.patch|tests/axes_nice_range.rs"
    "nice-range-f32-ends|patch|nice-range|$findings/nice-range-float/nice-range-f32-ends.patch|tests/axes_nice_range_f32_ends.rs"
    "05-linear-scale-span|patch|main|$lib/05-linear-scale-span.patch|tests/axis_scales_span.rs"
    "06-log-scale-same-logarithm|patch|main|$lib/06-log-scale-same-logarithm.patch|tests/axis_scales_log_range.rs"
    "07-gauge-comments|patch|main|$lib/07-gauge-comments.patch|src/chart/gauge.rs:the arcs are exact rings"
    "08-clip-line-test-only|patch|main|$lib/08-clip-line-test-only.patch|tests/render_clip_line_extremes.rs"
    "09-frame-clock-test-only|patch|main|$lib/09-frame-clock-test-only.patch|tests/render_frame_clock_overflow.rs"
    "legend-text-colour|patch|label-colour|$findings/label-colour/legend-text-colour.patch|tests/legend_text_colour.rs;tests/legend_text_border.rs"
    "m0-line-drawing|diff|main|tests/no-std-run/platform/README.md|src/platform/arm.rs:CortexM4Platform::draw_line_optimized(start, end, plot)"
    "maths-accuracy|diff|maths-accuracy|$findings/maths-accuracy/README.md|src/math/backends.rs:fn within_a_turn"
    "tick-steps|patch|here|tick-steps.on-axes-branch.patch|src/axes/traits.rs:fn nice_fraction_step"
    "tick-steps-test|copy|tick-steps|$findings/tick-steps/tick_steps.rs|tests/tick_steps.rs"
    "axis-label-colour|patch|here|axis-label-colour.on-axes-branch.patch|tests/axis_label_colour.rs"
    "frame-timer-test|tests|frame-timer|$findings/frame-timer/frame-timer.patch|tests/animation_frame_overflow.rs"
    "draw-grid-test|copy|main|$findings/library-faults/draw_grid_zero_spacing.rs|tests/draw_grid_zero_spacing.rs"
)

stop() {
    echo "error: $*" >&2
    exit 2
}

keep=no
tested=yes
start=HEAD
declare -A given commit_of
for arg in "$@"; do
    case "$arg" in
    --keep) keep=yes ;;
    --apply-only) tested=no ;;
    -*) stop "unknown option '$arg'" ;;
    *=*) given[${arg%%=*}]="${arg#*=}" ;;
    *) start="$arg" ;;
    esac
done
resolve() { git -C "$root" rev-parse --verify --quiet "$1^{commit}"; }
base="$(resolve "$start")" || stop "no commit '$start'"

# landed <signs>: whether one of the signs is in the start commit
landed() {
    local sign file all signs
    IFS=';' read -ra signs <<<"$1"
    for sign in "${signs[@]}"; do
        if [[ "$sign" == *:* ]]; then
            ! git -C "$root" grep -qF -e "${sign#*:}" "$base" -- "${sign%%:*}" || return 0
            continue
        fi
        all=yes
        for file in $sign; do
            git -C "$root" cat-file -e "$base:$file" 2>/dev/null || all=no
        done
        [ "$all" = no ] || return 0
    done
    return 1
}

# Find the branches. A name that is given must exist even if it is not needed.
declare -A known described
for entry in "${branches[@]}"; do
    IFS='|' read -r name branch pinned <<<"$entry"
    known[$name]=yes
    described[$name]="$branch (tested with $pinned), needed for '$name'"
    if [ -n "${given[$name]:-}" ]; then
        commit_of[$name]="$(resolve "${given[$name]}")" || stop "no commit '${given[$name]}', given for '$name'"
        continue
    fi
    found="$(git -C "$root" for-each-ref --sort=-committerdate --count=1 --format='%(objectname)' \
        "refs/heads/$branch" "refs/remotes/origin/$branch" \
        "refs/connected/origin/heads/$branch" "refs/connected/origin/remotes/origin/$branch")"
    [ -z "$found" ] || commit_of[$name]="$found"
    if [ -n "$found" ] && [[ "$found" != "$pinned"* ]]; then
        echo "note: $branch is at ${found:0:7}, the order was tested with $pinned"
    fi
done
for name in "${!given[@]}"; do
    [ -n "${known[$name]:-}" ] || stop "unknown name '$name'; known: ${!known[*]}"
done

# Say what is missing before anything is built
missing=0
declare -A skip source_of
for entry in "${steps[@]}"; do
    IFS='|' read -r step how where file sign <<<"$entry"
    if landed "$sign"; then
        skip[$step]=yes
    elif [ "$where" = here ]; then
        [ -f "$here/$file" ] || stop "$here/$file is missing"
        source_of[$step]="this directory"
    elif [ "$how" != merge ] && git -C "$root" cat-file -e "$base:$file" 2>/dev/null; then
        source_of[$step]="$base"
    elif [ "$where" = main ]; then
        echo "error: $step: ${base:0:7} has neither the fix nor $file" >&2
        missing=1
    elif [ -z "${commit_of[$where]:-}" ]; then
        echo "error: $step: missing ref ${described[$where]}; if it was made again, give $where=<ref>" >&2
        missing=1
    elif [ "$how" != merge ] && ! git -C "$root" cat-file -e "${commit_of[$where]}:$file" 2>/dev/null; then
        echo "error: $step: ${commit_of[$where]:0:7}, used for '$where', does not have $file" >&2
        missing=1
    else
        source_of[$step]="${commit_of[$where]}"
    fi
done
[ "$missing" = 0 ] || exit 2

parent="${TMPDIR:-$root/target}"
mkdir -p "$parent"
work="$(mktemp -d "$parent/patch-order.XXXXXX")"
tree="$work/tree"
if [ "$keep" = yes ]; then
    trap 'echo "kept: $tree"' EXIT
else
    trap 'rm -rf "$work"' EXIT
fi

git clone --quiet --shared --no-checkout "$root" "$tree"
in_tree() {
    git -C "$tree" -c user.name=patch-order -c user.email=patch-order@localhost \
        -c commit.gpgSign=false -c core.hooksPath=/dev/null "$@"
}
in_tree checkout --quiet --detach "$base"
# Both branches and later work add changelog entries at the same place; keep all
echo 'docs/CHANGELOG.md merge=union' >>"$tree/.git/info/attributes"

fail() {
    echo "FAIL  $*"
    exit 1
}

echo "Patch order on ${base:0:7}, $(rustc --version)"
regression=()
for entry in "${steps[@]}"; do
    IFS='|' read -r step how where file sign <<<"$entry"
    if [ "${skip[$step]:-}" = yes ]; then
        echo "note  $step: already in ${base:0:7}"
        continue
    fi
    from="${source_of[$step]}"
    [ "$where" = here ] || from="${from:0:7}"
    input="$work/$step"
    log="$work/$step.log"
    if [ "$how" = merge ]; then
        in_tree merge --quiet --no-ff --no-edit "${source_of[$step]}" >"$log" 2>&1 || {
            cat "$log"
            fail "$step: $from does not merge"
        }
        echo "ok    $step: merged $from"
        continue
    fi

    if [ "$where" = here ]; then
        cp "$here/$file" "$input"
    else
        git -C "$root" show "${source_of[$step]}:$file" >"$input"
    fi
    options=()
    case "$how" in
    diff)
        [ "$(grep -c '^```diff$' "$input")" = 1 ] || fail "$step: $file in $from does not have exactly one diff"
        awk -v fence='```' '$0 == fence { on = 0 } on; $0 == fence "diff" { on = 1 }' "$input" >"$input.patch"
        input="$input.patch"
        ;;
    tests) options=(--include='tests/*') ;;
    esac
    note=
    if [ "$how" = copy ]; then
        cp "$input" "$tree/tests/${file##*/}"
        in_tree add "tests/${file##*/}"
        regression+=("${file##*/}")
    else
        if ! in_tree apply --index "${options[@]}" "$input" 2>"$log"; then
            # The aggregation rewrite needs another version of patch 3
            port="$lib/03-median-nan.port-for-aggregation-rewrite.patch"
            if [ "$step" = 03-median-nan ] && git -C "$root" show "$base:$port" >"$work/port" 2>/dev/null &&
                in_tree apply --index "$work/port" 2>>"$log" &&
                in_tree apply --index --include='tests/*' "$input" 2>>"$log"; then
                note=" (the port for the aggregation rewrite)"
            else
                cat "$log"
                fail "$step: does not apply, and the fix is not in ${base:0:7}"
            fi
        fi
        while read -r file; do
            regression+=("${file##*/}")
        done < <(sed -n 's|^+++ b/\(tests/[^/]*\.rs\)$|\1|p' "$input")
    fi
    in_tree commit --quiet -m "$step"
    echo "ok    $step: $how from $from$note"
done

if [ "$tested" = no ]; then
    echo "applied, NOT TESTED (--apply-only)"
    exit 0
fi

# No debug information: it makes the builds slow and 16 GB large. The build
# directory is shared, so cargo builds for the second run while the first tests.
export CARGO_PROFILE_DEV_DEBUG=0 CARGO_INCREMENTAL=0 CARGO_TERM_COLOR=never
export CARGO_TARGET_DIR="$work/target"
default_run=("cargo test" "$work/default.log")
all_run=("cargo test --all-features" "$work/all-features.log")
(cd "$tree" && exec cargo test --no-fail-fast) >"${default_run[1]}" 2>&1 &
default_pid=$!
(cd "$tree" && exec cargo test --no-fail-fast --all-features) >"${all_run[1]}" 2>&1 &
all_pid=$!

# report <command> <log> <exit status>: the result, and whether the added tests ran
report() {
    local name="$1" log="$2" status="$3" test
    echo
    echo "$name"
    awk '/^test result:/ { p += $4; f += $6; i += $8 }
        END { printf "      %d passed, %d failed, %d ignored\n", p, f, i }' "$log"
    if [ "$status" != 0 ]; then
        grep -E '^(error|test .* FAILED$)' "$log" || tail -n 40 "$log"
        echo "FAIL  $name"
        return 1
    fi
    for test in "${regression[@]}"; do
        awk -v name="tests/$test" '
            /^ +(Running|Doc-tests) / { here = ($2 == name) }
            here && /^test result: ok\. [1-9]/ { ran = 1 }
            END { exit !ran }' "$log" || {
            echo "FAIL  $name: tests/$test ran no test"
            return 1
        }
    done
    echo "ok    $name: ${#regression[@]} added test files ran"
}
bad=0
status=0
wait "$default_pid" || status=$?
report "${default_run[@]}" "$status" || bad=1
status=0
wait "$all_pid" || status=$?
report "${all_run[@]}" "$status" || bad=1

echo
if [ "$bad" = 0 ]; then echo "PASS ($SECONDS s)"; else echo "FAIL ($SECONDS s)"; fi
exit "$bad"
