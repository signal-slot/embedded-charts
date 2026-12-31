#!/usr/bin/env bash
# Put the library patches of the findings into one tree, in the order of
# README.md, and run the root tests there.
#
#   check.sh [--keep] [--apply-only] [commit]
#
# `commit` (default: HEAD) is the tree to start from. The patches are read from
# this checkout. A step whose fix is already in `commit` is left out.
# The working tree is only read. The scratch clone goes to $TMPDIR, else to
# target/, and is removed at the end; --keep leaves it. --apply-only runs no
# test: it answers in seconds whether the order still applies.
#
# Exit status: 0 if everything is in the tree and the tests pass, 1 if a stored
# patch is damaged or does not apply, a landed fix is gone or a test failed, 2 if
# a file is missing or the script could not run.
set -euo pipefail
export LC_ALL=C

here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
root="$(git -C "$here" rev-parse --show-toplevel)"

# step | actions, separated by ";" | sign that the fix is in the start commit
#
# actions: patch FILE       a patch file
#          only PATH FILE   only the changes of a patch file under PATH
#          diff FILE        the only ```diff block of a Markdown file
#          copy FILE        a test file, copied to tests/
#          landed           nothing: the start commit must have the fix
#          Files are below ../, those of this directory start with "./".
# sign:    files that all exist, separated by spaces, or `file:text`
lib=library-patches
steps=(
    "1 render|landed|tests/render_shape_fills.rs tests/render_primitives.rs tests/render_line_patterns.rs tests/render_frame_pacing.rs tests/render_frame_clock_wrap.rs tests/render_extreme_sizes.rs tests/render_gaps.rs"
    "2 01-ring-buffer-bounds-zero|landed|src/data/ring_buffer.rs:fn positive_zero("
    "3 02-nice-bounds-zero|patch ./02-nice-bounds-zero.with-helpers.patch|src/data/bounds.rs:min_f32("
    "4 03-median-nan|patch $lib/03-median-nan.port-for-aggregation-rewrite.patch; only tests $lib/03-median-nan.patch|tests/aggregation_median_nan.rs"
    "5 04-nice-range-cuts-data|landed|tests/axes_nice_range.rs"
    "6 nice-range-f32-ends|landed|src/axes/range.rs:let nice_min = if nice_min > min { min } else { nice_min };"
    "7 05-linear-scale-span|landed|src/axes/scale.rs:min * (1.0 - t) + max * t"
    "8 06-log-scale-same-logarithm|landed|tests/axis_scale_limits.rs"
    "9 08-clip-line-test-only|patch $lib/08-clip-line-test-only.patch|tests/render_clip_line_extremes.rs"
    "10 09-frame-clock-test-only|patch $lib/09-frame-clock-test-only.patch|tests/render_frame_clock_overflow.rs"
    "11 m0-line-drawing|diff ../platform/README.md|src/platform/arm.rs:CortexM4Platform::draw_line_optimized(start, end, plot)"
    "12 atan2-pow-ceil|patch maths-accuracy/atan2-pow-ceil.patch; patch ./atan2-pow-ceil.on-atan2-docs.patch|src/math/backends.rs:let largest = x.abs().max(y.abs());"
    "13 sqrt-zero|patch maths-accuracy/sqrt-zero.patch|src/math/f32ops.rs:micromath gives 2.8e19 for -0.0"
    "14 tick-steps|landed|src/axes/traits.rs:fn nice_decade_step"
    "15 tick_steps.rs|copy tick-steps/tick_steps.rs; patch ./tick_steps.on-tick-labels.patch|tests/tick_steps.rs"
    "16 axis-label-colour|landed|tests/axis_label_color.rs"
    "17 frame-timer test|only tests frame-timer/frame-timer.patch|tests/animation_frame_overflow.rs"
    "18 draw_grid test|copy library-faults/draw_grid_zero_spacing.rs|tests/draw_grid_zero_spacing.rs"
    "19 tick-labels|landed|tests/axis_label_digits.rs"
    "20 scale-labels|landed|tests/axis_scale_labels.rs"
    "21 grid-ticks|landed|tests/grid_lines_at_every_tick.rs"
    "22 axis-large 1-common|landed|src/axes/ticks.rs:EXACT_NUMBERS"
    "23 axis-large 2-after-tick-labels|landed|src/axes/ticks.rs:EXACT_NUMBERS"
    "24 single-tick 1-two-ticks|landed|tests/axes_two_ticks.rs"
    "25 single-tick 2-exact-ticks|landed|tests/axis_exact_ticks.rs"
    "26 gauge-edges 01-round-ends|patch ./01-round-ends.on-segment-calls.patch|tests/gauge_edges.rs"
    # 27, gauge-edges/02-cached-ring.patch, is held: see README.md
    "28 thin-slices gauge|patch thin-slices/gauge.patch|tests/gauge_thin_zones.rs"
    "29 thin-slices pie test|only tests thin-slices/pie-after-close-wheel.patch|tests/pie_thin_slices.rs"
    "29 thin-slices pie|landed|src/chart/pie.rs:Edges rounded onto each other, or past each other"
    "30+33 scatter-square-root|patch size-and-dash/scatter-square-root.patch; copy size-and-dash/scatter_square_root_size.rs; patch ./scatter_square_root_size.on-clipped-markers.patch|tests/scatter_square_root_size.rs"
    "31+34 error-bar-ends|landed|tests/error_bar_exact_ends.rs"
    "32+35 grid-pattern-period|landed|tests/grid_pattern_period.rs"
    "36+38 aa-line-far-from-origin|patch ./aa-line-far-from-origin.on-smoothed-aa.patch; copy place-patches/aa_line_far_from_origin.rs|tests/aa_line_far_from_origin.rs"
    "37+39 marker-edges|patch ./marker-edges.on-border-reach.patch; copy place-patches/marker_edges.rs|tests/marker_edges.rs"
    "40 legend-stack|landed|src/legend/builder.rs:#[inline(always)]"
    "41 pie-title-size|landed|src/chart/pie.rs:let title = title.clone();"
    "42 fill-cost|patch ./line-area-fill-one-pass.on-column-top.patch; only tests fill-cost/line-area-fill-one-pass.patch|tests/line_area_fill_order.rs"
    "43+44 smooth-fill-holes|patch ./on-fill-cost.on-column-top.patch; patch ./line-area-fill-one-pass.on-smooth-fill-holes.patch; only tests smooth-fill-holes/fill-from-the-top.patch|tests/smoothed_fill_turning_back.rs"
    "44a fill-edge test|only tests/area_fill_place.rs fill-edge/fill-edge.patch|tests/area_fill_place.rs"
    "44a fill-edge|landed|src/chart/line.rs:(num * dx.signum()).div_euclid(dx.abs())"
    "45 distance-colours|landed|src/chart/scatter.rs:fn farthest_squared<P>("
    "46 ring-push|landed|src/data/ring_buffer.rs:struct BoundsCache"
    "47 scatter-collision|patch scatter-collision/scatter-collision.patch; patch ./scatter-collision.on-offset-inside.patch|tests/scatter_collision_distance.rs"
    "48 radial-halfway|patch radial-halfway/radial-halfway.patch|tests/gradient_values.rs:gradient.color_at_distance(0.25), Some(G)"
)

# SHA-256 of what the steps use: damage in an added line would still apply. For
# `diff` it is the sum of the block alone. After an intended edit, put in the
# new sum.
declare -A sums=(
    [../platform/README.md]=ce18ad8ac3a70e549d9a394017d333ca6518fa7341d44e285ff27cd3a5788e9e
    [./01-round-ends.on-segment-calls.patch]=da57d4ef5180a04de44ed5b59beca5be4294da5e078636caf7a7d36196525927
    [./02-nice-bounds-zero.with-helpers.patch]=fc94396bb01beb9c8dd130b581320af3f02dc982bec45fd32db9a8d891a81e16
    [./aa-line-far-from-origin.on-smoothed-aa.patch]=0e6b87d63aaece2e135308a2a59a84c43bcd74ebd1c02ed44b5edb9f59a99f84
    [./atan2-pow-ceil.on-atan2-docs.patch]=8e895f37ee2c80ff6d7e9ba45af167bdd48230279e57580c65a9eb1e56911b6c
    [./line-area-fill-one-pass.on-column-top.patch]=7a3680d998e0cf7233d1634830af3398944e748659b0fd247311c38ee95e3ed1
    [./line-area-fill-one-pass.on-smooth-fill-holes.patch]=bcf6ea7e19cb6231acf43bd0c920ff55c9aad4272a0cc709a304763f1396a363
    [./marker-edges.on-border-reach.patch]=8560ef02d13094df2449db1b9779c735b21d9fa879186dbb1a241e616b078b49
    [./on-fill-cost.on-column-top.patch]=505b803e60d8397f78ecb88abb7d1faf4181cf0f93eee2f59c17f349c813c337
    [./scatter-collision.on-offset-inside.patch]=84b093e9356d7c827050b82c38e5b422581984c060fcd5b8f9b206a2f9fa38de
    [./scatter_square_root_size.on-clipped-markers.patch]=7ee5b9c67785e5e3b2ede55bfa1314961043a60e6d6b0b53f43734b5d1c8c5f7
    [./tick_steps.on-tick-labels.patch]=547d437930d49e277e6ddc74af73ef424ffa796c220e1c3b82e65d0061b594f8
    [fill-cost/line-area-fill-one-pass.patch]=ecd0d6e162b58f65e34b685fdc374372474ad207db89ef2a9f15abf771b0b572
    [fill-edge/fill-edge.patch]=2bbdd9f2b665fe9cb3980ca57f134bb9eac7fcf5b7d83a0f6247d3f34c37f7d8
    [frame-timer/frame-timer.patch]=c0a1c2decc5c925a380cac8872698a477ff3dd7792a7784c9420be585b189516
    [library-faults/draw_grid_zero_spacing.rs]=70214386dba63a2cfcfccec59e90b5bdf73b056157843d936a91d19affaff256
    [library-patches/03-median-nan.patch]=653ad77eb9807a083c1bd77e99f51516ac1e5195758ce1e476df8f2db72d7550
    [library-patches/03-median-nan.port-for-aggregation-rewrite.patch]=1c04167511457f394d4873f9eab7c11e4440b49cfc5e73ce996ee8ad44916ca3
    [library-patches/08-clip-line-test-only.patch]=978583e8ad2506d3d70fc63f394d779bf54a125c11d0df44c826c74d93973165
    [library-patches/09-frame-clock-test-only.patch]=91bf31ee80b2e3c2396ecad37d8366276893b2f0d4ac815365985f07a6e1b6f1
    [maths-accuracy/atan2-pow-ceil.patch]=8088313319d0ba7997e93d4edd436e6cbc35f467ca2789cdb1966e040bbdc734
    [maths-accuracy/sqrt-zero.patch]=4927ff99fe14f5e85b31495df9da2c43499fcc95cb51521c817af2525143a1ae
    [place-patches/aa_line_far_from_origin.rs]=86bb37b69f4cd888cd15a303e455d08e5bdbc9f01fa036b5bfa3bf6714c0d88e
    [place-patches/marker_edges.rs]=eda832134971b7c39e86daa901b6c2bbc2b3e948c16b2c339c5457144e501623
    [radial-halfway/radial-halfway.patch]=6949fbf5bf7d458b3edc4ee2f2b5e1e6165991bc7059f6fb484f0a95f42c03b2
    [scatter-collision/scatter-collision.patch]=50b5625a5cb52181e42006a905b71d9f54a769bbb0b6f1f47db28d4f4abc5288
    [size-and-dash/scatter-square-root.patch]=01e15295fc14c6c6d1ef8936567d9fe722028b62fed2981be0aae01f7829ce95
    [size-and-dash/scatter_square_root_size.rs]=8434b3869ab09765d1ccdfe1d94f98ed151efff91486fa06d042ef290d3db521
    [smooth-fill-holes/fill-from-the-top.patch]=7084ea52342f5cb410f5e83b7bf20c1ffe3c7afd68f9250a601707cf2ce7cdaa
    [thin-slices/gauge.patch]=1539d77ec60a61c4a877636ecfb6ce01c8ec93f6c46cb0b33a0a0ef60d369a83
    [thin-slices/pie-after-close-wheel.patch]=82e3306eda10c3b9b96488c28d80741a2f573caeafc549af82221b90ce8deb1b
    [tick-steps/tick_steps.rs]=d383244dd5277d9f2a89439851250a9fcfd94e667de41b186e09079903cd51c3
)

stop() {
    echo "error: $*" >&2
    exit 2
}
fail() {
    echo "FAIL  $*"
    exit 1
}

keep=no
tested=yes
start=HEAD
for arg in "$@"; do
    case "$arg" in
    --keep) keep=yes ;;
    --apply-only) tested=no ;;
    -*) stop "unknown option '$arg'" ;;
    *) start="$arg" ;;
    esac
done
base="$(git -C "$root" rev-parse --verify --quiet "$start^{commit}")" || stop "no commit '$start'"

# landed <sign>: whether the sign is in the start commit
landed() {
    local file
    if [[ "$1" == *:* ]]; then
        git -C "$root" grep -qF -e "${1#*:}" "$base" -- "${1%%:*}"
    else
        for file in $1; do
            git -C "$root" cat-file -e "$base:$file" 2>/dev/null || return 1
        done
    fi
}

parent="${TMPDIR:-$root/target}"
mkdir -p "$parent"
work="$(mktemp -d "$parent/patch-order.XXXXXX")"
tree="$work/tree"
if [ "$keep" = yes ]; then
    trap 'echo "kept: $tree"' EXIT
else
    trap 'rm -rf "$work"' EXIT
fi
mkdir "$work/input"

# path_of <file>, input_of <file>: where a stored file is, and its checked copy
path_of() {
    case "$1" in
    ./*) echo "$here/${1#./}" ;;
    *) echo "$here/../$1" ;;
    esac
}
input_of() { echo "$work/input/${1//\//_}"; }

# Check every file before anything is applied
missing=0
damaged=0
declare -A skip
for entry in "${steps[@]}"; do
    IFS='|' read -r step actions sign <<<"$entry"
    if landed "$sign"; then
        skip[$step]=yes
        continue
    fi
    [ "$actions" != landed ] || fail "$step: ${base:0:7} should have this fix, but '$sign' is not there"
    IFS=';' read -ra list <<<"$actions"
    for action in "${list[@]}"; do
        read -ra words <<<"$action"
        file="${words[-1]}"
        path="$(path_of "$file")"
        input="$(input_of "$file")"
        if [ ! -f "$path" ]; then
            echo "error: $step: $file is missing" >&2
            missing=1
            continue
        fi
        if [ "${words[0]}" = diff ]; then
            awk -v fence='```' '$0 == fence { on = 0 } on; $0 == fence "diff" { on = 1; n++ }
                END { exit n != 1 }' "$path" >"$input" || fail "$step: $file does not have exactly one diff"
        else
            cp "$path" "$input"
        fi
        sum="$(sha256sum <"$input")"
        [ "${sum%% *}" = "${sums[$file]:-}" ] || {
            echo "FAIL  $step: $file is not what was stored (SHA-256 ${sum%% *})"
            damaged=1
        }
    done
done
[ "$missing" = 0 ] || exit 2
[ "$damaged" = 0 ] || exit 1

git clone --quiet --shared --no-checkout "$root" "$tree"
in_tree() {
    git -C "$tree" -c user.name=patch-order -c user.email=patch-order@localhost \
        -c commit.gpgSign=false -c core.hooksPath=/dev/null "$@"
}
in_tree checkout --quiet --detach "$base"

echo "Patch order on ${base:0:7}, $(rustc --version)"
regression=()
log="$work/step.log"
for entry in "${steps[@]}"; do
    IFS='|' read -r step actions sign <<<"$entry"
    if [ "${skip[$step]:-}" = yes ]; then
        echo "note  $step: already in ${base:0:7}"
        continue
    fi
    IFS=';' read -ra list <<<"$actions"
    for action in "${list[@]}"; do
        read -ra words <<<"$action"
        file="${words[-1]}"
        input="$(input_of "$file")"
        if [ "${words[0]}" = copy ]; then
            cp "$input" "$tree/tests/${file##*/}"
            in_tree add "tests/${file##*/}"
            regression+=("${file##*/}")
            continue
        fi
        # The changelog is written at release time
        options=(--exclude=docs/CHANGELOG.md)
        if [ "${words[0]}" = only ]; then
            case "${words[1]}" in
            *.rs) options+=("--include=${words[1]}") ;;
            *) options+=("--include=${words[1]}/*") ;;
            esac
        fi
        in_tree apply --index "${options[@]}" "$input" 2>"$log" || {
            cat "$log"
            fail "$step: $file does not apply, and the fix is not in ${base:0:7}"
        }
        while read -r test; do
            regression+=("$test")
        done < <(sed -n 's|^+++ b/tests/\([^/]*\.rs\)$|\1|p' "$input")
    done
    ! in_tree diff --cached --quiet || fail "$step: changes nothing"
    in_tree commit --quiet -m "$step"
    echo "ok    $step"
done
echo "tree  $(in_tree rev-parse 'HEAD^{tree}')"

if [ "$tested" = no ]; then
    echo "applied, NOT TESTED (--apply-only)"
    exit 0
fi

(cd "$tree" && cargo fmt --check) || fail "cargo fmt --check"
echo "ok    cargo fmt --check"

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

# report <command> <log> <exit status>: the result, and whether every test file
# of the steps ran in the run with all features
report() {
    local name="$1" log="$2" status="$3" test ran=0
    echo
    echo "$name"
    awk '/^test result:/ { p += $4; f += $6; i += $8 }
        END { printf "      %d passed, %d failed, %d ignored\n", p, f, i }' "$log"
    if [ "$status" != 0 ]; then
        grep -E '^(error|test .* FAILED$)' "$log" || tail -n 40 "$log"
        echo "FAIL  $name"
        return 1
    fi
    [ "$name" = "cargo test --all-features" ] || { echo "ok    $name"; return 0; }
    for test in $(printf '%s\n' "${regression[@]}" | sort -u); do
        awk -v name="tests/$test" '
            /^ +(Running|Doc-tests) / { here = ($2 == name) }
            here && /^test result: ok\. [1-9]/ { ran = 1 }
            END { exit !ran }' "$log" || {
            echo "FAIL  $name: tests/$test ran no test"
            return 1
        }
        ran=$((ran + 1))
    done
    echo "ok    $name: the $ran test files of the steps ran"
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
