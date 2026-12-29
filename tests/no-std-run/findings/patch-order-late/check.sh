#!/usr/bin/env bash
# Put the later library patches, and the 48 steps they need, into one tree in the
# order of README.md, and run the root tests there.
#
#   check.sh [--keep] [--apply-only] [--line-stack-after-55] [commit] [name=ref]...
#
# `commit` (default: HEAD) is the tree to start from. `name=ref` replaces the
# branch of that name in `branches` below, for example when it was made again:
#
#   check.sh grid-overflow=origin/connected/<new branch>
#
# A fix that is already in `commit` is left out, and its branch is not needed.
# The working tree is only read. The scratch clone goes to $TMPDIR, else to
# target/, and is removed at the end; --keep leaves it. --apply-only runs no
# test: it answers in seconds whether the order still applies.
# --line-stack-after-55 moves step 74 to the other place that README.md describes.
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
    "render|connected/01a2b3e0-9bf9-77ff-beef-7968982bdf5c|496dfe1"
    "maths-split|connected/01a2b54c-8f46-7741-b1d5-a449f38711ad|8ab6890"
    "axis-large|connected/01a2b533-b7be-73ec-9dc2-7da18b282239|7d34ee1"
    "gauge|connected/01a2b749-be70-7050-9ac4-6a2f5a2bbb52|3d5f1d4"
    "size-and-dash|connected/01a2b568-5b33-739a-85a3-37fab9d8f7f4|880fc60"
    "fill-cost|connected/01a2b5ab-60b9-74a6-ab5e-d83a04a8a734|84662aa"
    "smooth-fill|connected/01a2b680-0b78-7115-af08-78bba21107dc|dfd8781"
    "distance-colours|connected/01a2b59d-08a6-749c-a4fc-955989262ca8|9b9e206"
    "ring-push|connected/01a2b5d1-6224-75b7-972c-2931d5fb0a03|67818e1"
    "data-cost|connected/01a2b74d-1469-7592-bc44-9678e5d3d47d|a69b6fc"
    "log-ticks|connected/01a2b74d-1cf6-75b2-b597-4e952c2d670f|d55b89f"
    "grid-cost|connected/01a2b762-1d2a-729e-a93f-f2fc4da6c8ed|0b6eff1"
    "f64-straight|connected/01a2b785-6ff0-7312-97c9-5bb4772e83cd|284fd6a"
    "stack-frames|connected/01a2b850-d63e-757f-9629-224a548314f4|38d738a"
    "grid-overflow|connected/01a2b8d7-a959-745b-a306-21cb7de3be21|b968053"
    "line-joints|connected/01a2b7f7-07c5-75f3-89ca-f440e954086c|624e6a3"
    "strokes|connected/01a2b8d7-9c8a-774c-a0ce-6b6e287d7d15|624e12a"
    "fill-edge|connected/01a2b8d7-a5ed-76f2-8daf-ada2953e1b75|84e5a54"
    "wide-labels|connected/01a2b8d5-6051-77eb-8eb7-00856c62b92f|31fc3cc"
    "aa-short|connected/01a2b6f9-fb1e-75cf-9d4c-5cb65a7687cf|c5a8cf2"
    "line-stack|connected/01a2b84f-43c5-7700-af64-98fafcc19f54|6e27ca0"
    "package-deps|connected/01a2b5f9-efb7-7134-94cd-3f0cecebd44c|aacf354"
    "aa-sqrt|connected/01a2b8fc-ca79-7073-9489-4a76aee919c0|5e29aeb"
    "line-runs|connected/01a2b963-7081-777a-b33e-274a896a618d|0389f4f"
)

# step | how | where it is stored | file | texts | sign that it is in the start commit | texts after line-stack
#
# how:   merge        the whole branch
#        patch        a patch file; `patch -FILE...` leaves these files out of it
#        only PATH    only the changes of a patch file under PATH
#        diff         the only ```diff block of a Markdown file
#        copy DIR     a file, copied to DIR
# where: "main" is the start commit, "here" is this directory, anything else is
#        a branch of the list above, used if the start commit lacks the file
# texts: files of this directory, applied in the same step
# sign:  files that all exist, separated by spaces, or `file:text`, or
#        `file!text` for a line that is gone. A second sign after ";" stands for
#        another fix of the same fault. The text cannot contain ";" or "|".
# texts after line-stack: where step 74 is already in the tree, these replace
#        the src/chart/line.rs part of the patch
lib="$findings/library-patches"
guide=tests/no-std-run/guide-blocks/patches
steps=(
    "1 render|merge|render|-|-|tests/render_shape_fills.rs tests/render_primitives.rs tests/render_line_patterns.rs tests/render_frame_pacing.rs tests/render_frame_clock_wrap.rs tests/render_extreme_sizes.rs tests/render_gaps.rs"
    "2 01-ring-buffer-bounds-zero|patch|main|$lib/01-ring-buffer-bounds-zero.patch|-|src/math/mod.rs:fn min_f32"
    "3 02-nice-bounds-zero|patch|main|$lib/02-nice-bounds-zero.patch|-|src/data/bounds.rs:min_f32("
    "4 03-median-nan.port|patch|main|$lib/03-median-nan.port-for-aggregation-rewrite.patch|-|src/data/aggregation.rs:let value = if value.is_nan() { f32::NAN } else { value }"
    "4 03-median-nan test|only tests|main|$lib/03-median-nan.patch|-|tests/aggregation_median_nan.rs"
    "5 04-nice-range-cuts-data|patch|main|$lib/04-nice-range-cuts-data.patch|-|tests/axes_nice_range.rs"
    "6 nice-range-f32-ends|patch|main|$findings/nice-range-float/nice-range-f32-ends.patch|-|tests/axes_nice_range_f32_ends.rs"
    "7 05-linear-scale-span|patch|main|$lib/05-linear-scale-span.patch|-|tests/axis_scales_span.rs"
    "8 06-log-scale-same-logarithm|patch|main|$lib/06-log-scale-same-logarithm.patch|-|tests/axis_scales_log_range.rs"
    "9 08-clip-line-test-only|patch|main|$lib/08-clip-line-test-only.patch|-|tests/render_clip_line_extremes.rs"
    "10 09-frame-clock-test-only|patch|main|$lib/09-frame-clock-test-only.patch|-|tests/render_frame_clock_overflow.rs"
    "11 m0-line-drawing|diff|main|tests/no-std-run/platform/README.md|-|src/platform/arm.rs:CortexM4Platform::draw_line_optimized(start, end, plot)"
    "12 atan2-pow-ceil|patch|maths-split|$findings/maths-accuracy/atan2-pow-ceil.patch|-|src/math/backends.rs:let largest = x.abs().max(y.abs());"
    "13 sqrt-zero|patch|maths-split|$findings/maths-accuracy/sqrt-zero.patch|-|src/math/f32ops.rs:micromath gives 2.8e19 for -0.0"
    "14 tick-steps-rebased|patch|main|$findings/tick-labels/tick-steps-rebased.patch|-|src/axes/ticks.rs:fn steps_per_unit;src/axes/traits.rs:fn steps_per_unit"
    "15 tick_steps.rs|copy tests|main|$findings/tick-steps/tick_steps.rs|-|tests/tick_steps.rs"
    "16 axis-label-colour.on-axes-branch|patch|main|$findings/patch-order/axis-label-colour.on-axes-branch.patch|-|tests/axis_label_colour.rs"
    "17 frame-timer test|only tests|main|$findings/frame-timer/frame-timer.patch|-|tests/animation_frame_overflow.rs"
    "18 draw_grid test|copy tests|main|$findings/library-faults/draw_grid_zero_spacing.rs|-|tests/draw_grid_zero_spacing.rs"
    "19 tick-labels|patch|main|$findings/tick-labels/tick-labels.patch|-|tests/axis_tick_labels.rs"
    "20 scale-labels|patch|main|$findings/tick-labels/scale-labels.patch|-|tests/axis_scale_labels.rs"
    "21 grid-ticks|patch|main|$findings/grid-ticks/grid-ticks.patch|-|tests/grid_tick_limits.rs"
    "22 axis-large 1-common|patch|axis-large|$findings/axis-large/1-common.patch|-|tests/axis_large_ranges.rs"
    "23 axis-large 2-after-tick-labels|patch|axis-large|$findings/axis-large/2-after-tick-labels.patch|-|src/axes/traits.rs:return large_label(*self);"
    "24 single-tick 1-two-ticks|patch|main|$findings/single-tick/1-two-ticks.patch|-|tests/axis_two_ticks.rs"
    "25 single-tick 2-exact-ticks|patch|main|$findings/single-tick/2-exact-ticks.patch|-|tests/axis_exact_ticks.rs"
    "26 gauge-edges 01-round-ends|patch|gauge|$findings/gauge-edges/01-round-ends.patch|-|tests/gauge_edges.rs"
    "27 gauge-edges 02-cached-ring|patch|gauge|$findings/gauge-edges/02-cached-ring.patch|-|src/chart/gauge.rs:fn add_arc_bands"
    "28 thin-slices gauge|patch|main|$findings/thin-slices/gauge.patch|-|tests/gauge_thin_zones.rs"
    "29 thin-slices pie|patch|main|$findings/thin-slices/pie.patch|-|tests/pie_thin_slices.rs"
    "30 scatter-square-root|patch|size-and-dash|$findings/size-and-dash/scatter-square-root.patch|-|src/chart/scatter.rs:const ROOT_OF_ONE: f32;tests/scatter_square_root_size.rs"
    "31 error-bar-ends|patch|size-and-dash|$findings/size-and-dash/error-bar-ends.patch|-|src/chart/error_bar.rs:fn exact_bounds(;tests/error_bar_exact_ends.rs"
    "32 grid-pattern-period|patch|size-and-dash|$findings/size-and-dash/grid-pattern-period.patch|-|src/grid/traits.rs:let square = dx_num * dx_num + dy_num * dy_num;tests/grid_pattern_period.rs"
    "33 scatter_square_root_size.rs|copy tests|size-and-dash|$findings/size-and-dash/scatter_square_root_size.rs|-|tests/scatter_square_root_size.rs"
    "34 error_bar_exact_ends.rs|copy tests|size-and-dash|$findings/size-and-dash/error_bar_exact_ends.rs|-|tests/error_bar_exact_ends.rs"
    "35 grid_pattern_period.rs|copy tests|size-and-dash|$findings/size-and-dash/grid_pattern_period.rs|-|tests/grid_pattern_period.rs"
    "36 aa-line-far-from-origin|patch|main|$findings/place-patches/aa-line-far-from-origin.patch|-|src/chart/line.rs:let local = Rectangle::new(viewport.top_left - origin, viewport.size);tests/aa_line_far_from_origin.rs"
    "37 marker-edges|patch|main|$findings/place-patches/marker-edges.patch|-|src/chart/scatter.rs:let r = radius as i64 + (border_width / 2).max(1);tests/marker_edges.rs"
    "38 aa_line_far_from_origin.rs|copy tests|main|$findings/place-patches/aa_line_far_from_origin.rs|-|tests/aa_line_far_from_origin.rs"
    "39 marker_edges.rs|copy tests|main|$findings/place-patches/marker_edges.rs|-|tests/marker_edges.rs"
    "40 legend-stack.port-for-legend-fixes|patch|main|$findings/legend-stack/legend-stack.port-for-legend-fixes.patch|-|src/legend/builder.rs:StandardLegend::from_parts("
    "41 pie-title-size|patch|main|$findings/pie-title-size/pie-title-size.patch|-|src/chart/pie.rs:if style.colors.push(color).is_err()"
    "42 fill-cost|patch|fill-cost|$findings/fill-cost/line-area-fill-one-pass.patch|-|tests/line_area_fill_order.rs"
    "43 smooth-fill-holes on-fill-cost|patch|smooth-fill|$findings/smooth-fill-holes/on-fill-cost.patch|-|src/chart/line.rs:if joint != Some(x);tests/smoothed_fill_turning_back.rs"
    "44 fill-from-the-top test|only tests|smooth-fill|$findings/smooth-fill-holes/fill-from-the-top.patch|-|tests/smoothed_fill_turning_back.rs"
    "45 distance-colours|patch|distance-colours|$findings/distance-colours/distance-colours.patch|-|tests/scatter_value_mapping.rs:fn distance_colors_of_negative_data"
    "46 ring-push|patch|ring-push|$findings/ring-push/ring-push.patch|-|tests/ring_buffer_bounds_incremental.rs"
    "47 scatter-collision|patch|main|$findings/scatter-collision/scatter-collision.patch|-|tests/scatter_collision_distance.rs"
    "48 radial-halfway|patch|main|$findings/radial-halfway/radial-halfway.patch|-|tests/gradient_values.rs:gradient.color_at_distance(0.25), Some(G)"
    "48+1 tick_steps.on-tick-labels|patch|here|tick_steps.on-tick-labels.patch|-|tests/tick_steps.rs:also reaches the sampled column"
    "48+2 line-area-fill-one-pass.on-smooth-fill-holes|patch|here|line-area-fill-one-pass.on-smooth-fill-holes.patch|-|tests/line_area_fill_order.rs:from_its_highest_segment"

    "49 data-cost 01-aggregation test|only tests|data-cost|$findings/data-cost/01-aggregation.patch|01-aggregation.on-aggregation-rewrite.patch|tests/data_path_linear.rs"
    "50 data-cost 02-streaming|patch|data-cost|$findings/data-cost/02-streaming.patch|-|tests/streaming_bounds_rising_x.rs"
    "51 log-ticks|patch|log-ticks|$findings/log-ticks/log-ticks.patch|-|tests/axis_log_ticks.rs"
    "52 grid-cost|patch|grid-cost|$findings/grid-cost/grid-cost.patch|-|src/grid/traits.rs:steps: Option<AxisSteps>;src/grid/traits/pattern_tests.rs"
    "52 pattern_tests.rs|copy src/grid/traits|grid-cost|$findings/grid-cost/pattern_tests.rs|-|src/grid/traits/pattern_tests.rs"
    "53 f64-straight.on-grid-cost|patch|f64-straight|$findings/f64-straight/f64-straight.on-grid-cost.patch|-|src/axes/linear.rs:fn clip_straight("
    "55 stack-frames 02-sort-rotation|patch|stack-frames|$findings/stack-frames/02-sort-rotation.patch|-|src/data/series.rs:fn rotate_left<T>"
    "56 grid-inside-area|patch|grid-overflow|$findings/small-display/grid-inside-area.patch|grid-inside-area.on-grid-cost.patch|tests/grid_inside_area.rs"
    "57 smoothed-line-inside|patch|grid-overflow|$findings/small-display/smoothed-line-inside.patch|-|tests/smoothed_line_inside_viewport.rs"
    "58 small-display docs|patch|grid-overflow|$findings/small-display/docs.patch|-|src/chart/bar.rs:2-pixel spacing between bars"
    "59 line-joints|patch|line-joints|$findings/line-joints/line-joints.patch|-|tests/line_joints.rs|line-joints.on-line-stack.patch"
    "60 scatter-joints|patch|line-joints|$findings/line-joints/scatter-joints.patch|-|tests/scatter_joints.rs"
    "61 strokes 1-scatter-repeated-point|patch|strokes|$findings/strokes/1-scatter-repeated-point.patch|-|tests/scatter_repeated_point.rs"
    "62 strokes 2-aa-marker-border|patch|strokes|$findings/strokes/2-aa-marker-border.patch|-|tests/aa_marker_border.rs"
    "63 strokes 3-top-right-ticks|patch|strokes|$findings/strokes/3-top-right-ticks.patch|-|tests/axis_ticks_outside.rs"
    "64 strokes 4-axis-corner|patch|strokes|$findings/strokes/4-axis-corner.patch|-|tests/axis_corner.rs"
    "65 strokes 5-line-repeated-point.on-line-joints|patch|strokes|$findings/strokes/5-line-repeated-point.on-line-joints.patch|-|tests/line_repeated_point.rs|5-line-repeated-point.on-line-stack.patch line-stack.on-repeated-point.patch"
    "66 fill-edge|patch|fill-edge|$findings/fill-edge/fill-edge.patch|-|tests/area_fill_place.rs"
    "67 wide-labels.on-label-colour|patch|wide-labels|$findings/wide-labels/wide-labels.on-label-colour.patch|-|tests/axis_label_axis_line.rs"
    "68 pie-cost|patch|here|pie-cost.on-thin-slices.patch|-|src/chart/pie.rs:fn contains_run("
    "69 aa-short-segments|patch -src/chart/line.rs|aa-short|$findings/aa-short-segments/aa-short-segments.patch|aa-short-segments.on-place-patches.patch|tests/aa_short_segments.rs"
    "70 chart-size 01-line-point-map|patch|here|01-line-point-map.on-late-order.patch|-|src/chart/line.rs:struct PointMap"
    "71 chart-size 02-scatter-unused-code|patch|main|$findings/chart-size/02-scatter-unused-code.patch|02-scatter-unused-code.on-axis-corner.patch|src/chart/scatter.rs:fn draw_all_connections"
    "72 stacked-stack 01-series-clone-in-place|patch|main|$findings/stacked-stack/01-series-clone-in-place.patch|-|src/data/series.rs:out.data.extend_from_slice(&self.data);tests/series_clone.rs"
    "72 series_clone.rs|copy tests|main|$findings/stacked-stack/series_clone.rs|-|tests/series_clone.rs"
    "73 stacked-stack 02-cumulative-in-place|patch|main|$findings/stacked-stack/02-cumulative-in-place.patch|-|src/chart/stacked.rs:let cumulative_values: &mut heapless::Vec<T::Y, N> = &mut cumulative_layers[layer_idx];tests/stacked_cumulative.rs"
    "73 stacked_cumulative.rs|copy tests|main|$findings/stacked-stack/stacked_cumulative.rs|-|tests/stacked_cumulative.rs"
    "74 line-stack|patch|line-stack|$findings/line-stack/line-stack.patch|line-stack.on-repeated-point.patch|tests/line_thin_segments.rs"
    "75 package-deps 01-fixed-minimum|patch|package-deps|$findings/package-deps/01-fixed-minimum.patch|-|scripts/minimal_versions.sh:MINIMAL_VERSIONS_TOOLCHAIN"
    "76 package-deps 02-readme|patch|package-deps|$findings/package-deps/02-readme.patch|-|README.md:implement the \`Error\` trait only with"
    "77 aa-sqrt|patch -tests/aa_clipped_targets.rs -tests/aa_pie_scatter_variants_baseline.rs -tests/aa_scatter_border.rs|aa-sqrt|$findings/aa-sqrt/aa-sqrt.patch|aa-sqrt.on-late-order.patch|src/render/aa.rs:fn distance_sq_to_segment(;tests/aa_square_root.rs"
    "77 aa_square_root.rs|copy tests|aa-sqrt|$findings/aa-sqrt/aa_square_root.rs|-|tests/aa_square_root.rs"
    "78 guide README.md|patch|main|$guide/README.md.patch|-|README.md:fn report_event(_message: &str) {}"
    "79 guide docs/MIGRATION.md|patch|main|$guide/docs-MIGRATION.md.patch|-|docs/MIGRATION.md!# let _ = (style, line);"
    "80 guide src/lib.rs|patch|main|$guide/src-lib.rs.patch|-|src/lib.rs:value needle (feature \`gauge\`)"
    "81 guide examples/memory_report.rs|patch|main|$guide/examples-memory_report.rs.patch|-|examples/memory_report.rs:Minimal (2KB budget)"
    "82 guide examples/simple_bar_chart.rs|patch|main|$guide/examples-simple_bar_chart.rs.patch|-|examples/simple_bar_chart.rs:This is a host program"
    "83 guide examples/simple_line_chart.rs|patch|main|$guide/examples-simple_line_chart.rs.patch|-|examples/simple_line_chart.rs:This is a host program"
    "84 guide examples/simple_pie_chart.rs|patch|main|$guide/examples-simple_pie_chart.rs.patch|-|examples/simple_pie_chart.rs:This is a host program"
    "85 line-runs|patch -tests/chart_draw_call_counts.rs -tests/line_thin_segments.rs -tests/smoothed_line_draw_calls.rs|line-runs|$findings/line-runs/line-runs.patch|line-runs.on-late-order.patch|src/chart/line.rs:let (mut first, mut last) = (at, at);"
)

# SHA-256 of the texts here: damage in an added line would still apply. After an
# intended edit, put in the new sum.
declare -A sums=(
    [01-aggregation.on-aggregation-rewrite.patch]=1acea00fb8008f95aa5e854ebc83ae7d8c6ff154f022d45c26bde01082bc160d
    [01-line-point-map.on-late-order.patch]=a6c99edd807569780e4e6e73d43a33d481c660c511ea19adb1ac391ebc17fb91
    [02-scatter-unused-code.on-axis-corner.patch]=eded8610e12506e6dcd7c7321a902a0739ee77e0f21784f50267592303cc5d7c
    [5-line-repeated-point.on-line-stack.patch]=b50b4ba0d418993ffbc45b429f754b2aa120dacfac3e8ac5028bd6f9ab0b420b
    [aa-short-segments.on-place-patches.patch]=7361b53ea592cbf6e029bfd925e35ab90effc71dc9d0c2111a362cb11e353f21
    [aa-sqrt.on-late-order.patch]=df929dec4e18c528e81481a278bb40418fb36a5c3d57e4a34099d9d75aa0aeef
    [grid-inside-area.on-grid-cost.patch]=6b15287ffda0883e4d01abbe85d2e15fe7c45e60b25a6d15afc9278b9c2d1aff
    [line-area-fill-one-pass.on-smooth-fill-holes.patch]=bcf6ea7e19cb6231acf43bd0c920ff55c9aad4272a0cc709a304763f1396a363
    [line-runs.on-late-order.patch]=840a6f81746cb001c853a6d696602f4a3cbdd4b9294899bc9ce073338bd077e8
    [line-joints.on-line-stack.patch]=c43c2f64ccbd08f3fe5b3ecd7f6211d2cfda62a6ac7c3af43d87ac87627df0a1
    [line-stack.on-repeated-point.patch]=ea5f36c1336655b95299f759c4a3a30bba2dd28bc17c47cd017fabc76084ca78
    [pie-cost.on-thin-slices.patch]=8a9db35b5941257f087f94dafe45b9cec8c481ee48be05bf4cdbd9f4e74b1217
    [tick_steps.on-tick-labels.patch]=547d437930d49e277e6ddc74af73ef424ffa796c220e1c3b82e65d0061b594f8
)

stop() {
    echo "error: $*" >&2
    exit 2
}

keep=no
tested=yes
early=no
start=HEAD
declare -A given commit_of
for arg in "$@"; do
    case "$arg" in
    --keep) keep=yes ;;
    --apply-only) tested=no ;;
    --line-stack-after-55) early=yes ;;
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
        if [[ "${sign%%[: ]*}" == *!* ]]; then
            git -C "$root" grep -qF -e "${sign#*!}" "$base" -- "${sign%%!*}" || return 0
            continue
        elif [[ "$sign" == *:* ]]; then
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

# Put line-stack in its place
order=()
for entry in "${steps[@]}"; do
    [[ "$entry" != "74 "* ]] || line_stack="$entry"
done
IFS='|' read -r _ _ _ _ _ sign <<<"$line_stack"
# Already there: the steps after it need the texts for a tree that has it
if landed "$sign"; then early=yes; fi
for entry in "${steps[@]}"; do
    [ "$early" = no ] || [ "$entry" != "$line_stack" ] || continue
    order+=("$entry")
    [ "$early" = no ] || [[ "$entry" != "55 "* ]] || order+=("$line_stack")
done

# Say what is missing before anything is built
missing=0
damaged=0
declare -A skip source_of
# intact <step> <file here>: whether a stored text is there and undamaged
intact() {
    local sum
    [ -f "$here/$2" ] || stop "$1: $here/$2 is missing"
    sum="$(sha256sum <"$here/$2")"
    [ "${sum%% *}" = "${sums[$2]:-}" ] || {
        echo "FAIL  $1: $2 is not the text that was stored (SHA-256)"
        damaged=1
    }
}
for entry in "${order[@]}"; do
    IFS='|' read -r step how where file texts sign after <<<"$entry"
    if landed "$sign"; then
        skip[$step]=yes
        continue
    fi
    for text in $texts $after; do
        [ "$text" = - ] || intact "$step" "$text"
    done
    if [ "$where" = here ]; then
        intact "$step" "$file"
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
[ "$damaged" = 0 ] || exit 1

parent="${TMPDIR:-$root/target}"
mkdir -p "$parent"
work="$(mktemp -d "$parent/patch-order-late.XXXXXX")"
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
# The changelog is written at release time; keep what the render branch adds
echo 'docs/CHANGELOG.md merge=union' >>"$tree/.git/info/attributes"

fail() {
    echo "FAIL  $*"
    exit 1
}

echo "Late patch order on ${base:0:7}, $(rustc --version)"
regression=()
# added_tests <patch file>: remember the test files that it changes
added_tests() {
    local test
    while read -r test; do
        regression+=("$test")
    done < <(sed -n 's|^+++ b/tests/\([^/]*\.rs\)$|\1|p' "$1")
}
log="$work/step.log"
input="$work/input"
for entry in "${order[@]}"; do
    IFS='|' read -r step how where file texts sign after <<<"$entry"
    if [ "${skip[$step]:-}" = yes ]; then
        echo "note  $step: already in ${base:0:7}"
        continue
    fi
    from="${source_of[$step]}"
    [ "$where" = here ] || from="${from:0:7}"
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
    options=(--exclude=docs/CHANGELOG.md)
    if [ "$early" = yes ]; then
        if [ -n "$after" ]; then
            options+=(--exclude=src/chart/line.rs)
            texts="$after"
        elif [ "$entry" = "$line_stack" ]; then
            # Its correction belongs to step 65, which comes later here
            texts=-
        fi
    fi
    read -ra words <<<"$how"
    case "${words[0]}" in
    copy)
        mkdir -p "$tree/${words[1]}"
        cp "$input" "$tree/${words[1]}/${file##*/}"
        in_tree add "${words[1]}/${file##*/}"
        [ "${words[1]}" != tests ] || regression+=("${file##*/}")
        ;;
    diff)
        [ "$(grep -c '^```diff$' "$input")" = 1 ] || fail "$step: $file in $from does not have exactly one diff"
        awk -v fence='```' '$0 == fence { on = 0 } on; $0 == fence "diff" { on = 1 }' "$input" >"$input.patch"
        mv "$input.patch" "$input"
        ;;
    only) options+=("--include=${words[1]}/*") ;;
    patch)
        for word in "${words[@]:1}"; do options+=("--exclude=${word#-}"); done
        ;;
    esac
    if [ "${words[0]}" != copy ]; then
        in_tree apply --index "${options[@]}" "$input" 2>"$log" || {
            cat "$log"
            fail "$step: ${file##*/} from $from does not apply, and the fix is not in ${base:0:7}"
        }
        added_tests "$input"
    fi
    note=
    for text in $texts; do
        [ "$text" != - ] || continue
        in_tree apply --index "$here/$text" 2>"$log" || {
            cat "$log"
            fail "$step: $text does not apply"
        }
        note+=" + $text"
    done
    in_tree commit --quiet -m "$step"
    echo "ok    $step: $how from $from$note"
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
    [ "$name" = "cargo test --all-features" ] || { echo "ok    $name"; return 0; }
    local ran=0
    for test in $(printf '%s\n' "${regression[@]}" | sort -u); do
        # A later step can remove a file again
        [ -f "$tree/tests/$test" ] || continue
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
