#!/usr/bin/env bash
# Checks area-fill-order.patch: applies it to a scratch copy of the library,
# runs the line and curve tests there, and compares random line and curve
# charts drawn by the library without and with the patch. No pixel may change,
# nor how often one is written.
#
#   check.sh [option...] [configuration...]
#   check.sh --self-test
#
#   configuration    all-features (default), a maths backend, or "every" for
#                    all six; the comparison and the tests run for each
#   --full           run the whole "cargo test --all-features" as well
#   --on <patch>     apply this patch to both sides first, for example
#                    ../line-direct-fill/line-direct-fill.patch
#   --tree <dir>     check the library of another checkout (default: this one)
#   --target-dir <dir>  keep the built dependencies there for the next run
#   --self-test      damage the patch in five ways; each must be refused
#
# The library is only read. Everything is built in a new directory under
# $TMPDIR, which must be set, and removed at the end (but for --target-dir). No
# frame is stored here.
#
# Exit status:
#   0  all of this is so, or the library contains the change already
#   1  a test fails, a chart differs, or the patch has no effect
#   2  wrong usage, or a tool is missing
#   3  a patch does not apply, or a build failed
set -Eeuo pipefail
export LC_ALL=C CARGO_TERM_COLOR=never
trap 'echo "check.sh: line $LINENO failed" >&2; exit 3' ERR

here=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
tree=$(cd "$here/../../../.." && pwd)
all=(all-features floating-point libm-math fixed-point integer-math cordic-math)
charts=20000 # random charts for each configuration

stop() {
    echo "check.sh: ${*:2}" >&2
    exit "$1"
}

configs=()
self_test='' full='' on='' target=''
patch=${AREA_FILL_PATCH:-$here/area-fill-order.patch} # set by --self-test
while [ $# -gt 0 ]; do
    case $1 in
        --self-test) self_test=1 ;;
        --full) full=1 ;;
        --on)
            if [ $# -lt 2 ] || [ ! -f "$2" ]; then stop 2 "--on needs a patch file"; fi
            on=$(cd "$(dirname "$2")" && pwd)/$(basename "$2")
            shift
            ;;
        --tree)
            if [ $# -lt 2 ] || [ ! -d "$2/src" ]; then stop 2 "--tree needs a checkout of the library"; fi
            tree=$(cd "$2" && pwd)
            shift
            ;;
        --target-dir)
            if [ $# -lt 2 ] || ! mkdir -p "$2"; then stop 2 "--target-dir needs a directory"; fi
            target=$(cd "$2" && pwd)
            shift
            ;;
        every) configs=("${all[@]}") ;;
        *)
            [[ " ${all[*]} " == *" $1 "* ]] || stop 2 "unknown argument '$1' (${all[*]} every)"
            configs+=("$1")
            ;;
    esac
    shift
done
[ "${#configs[@]}" -gt 0 ] || configs=(all-features)
if [ -n "$full" ] && [[ " ${configs[*]} " != *" all-features "* ]]; then
    stop 2 "--full needs the configuration all-features"
fi
[ -d "${TMPDIR:-}" ] || stop 2 "TMPDIR must name a directory; the builds go there"
for tool in cargo git tar; do
    command -v "$tool" >/dev/null || stop 2 "$tool not found"
done
[ -f "$patch" ] || stop 2 "$patch not found"
# Settings from outside that would change what is built, or where.
unset CARGO_BUILD_TARGET CARGO_TARGET_DIR CARGO_BUILD_TARGET_DIR CARGO_BUILD_BUILD_DIR \
    RUSTFLAGS CARGO_ENCODED_RUSTFLAGS CARGO_BUILD_RUSTFLAGS
export CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0 CARGO_INCREMENTAL=0

work=$(mktemp -d "$TMPDIR/area-fill-order.XXXXXX")
work=$(cd "$work" && pwd)
trap 'rm -rf "${work:?}"' EXIT
target=${target:-$work/target}

# git must not take a copy for a part of a repository around it, or it would
# skip a patch silently.
apply() { (cd "$1" && GIT_CEILING_DIRECTORIES=$work git apply "${@:2}"); }

features() {
    if [ "$1" = all-features ]; then
        echo --all-features
    else
        echo "--no-default-features --features $1,basic-charts,advanced-charts,heatmap,box-plot,error-bars"
    fi
}

# The files of the checkout as they are now, without ignored build trees, once
# without and once with the patch. New file times (-m): cargo must not take an
# older build in --target-dir for this one.
mkdir "$work/old"
(cd "$tree" && git ls-files -z --cached --others --exclude-standard |
    while IFS= read -r -d '' f; do [ ! -e "$f" ] || printf '%s\0' "$f"; done |
    tar --null -T - -cf -) | tar -x -m -C "$work/old"
[ ! -f "$tree/Cargo.lock" ] || cp "$tree/Cargo.lock" "$work/old"

# Without its part for src/ the patch would count as landed.
grep -q '^+++ b/src/chart/line\.rs' "$patch" || stop 3 "the patch has no change of src/chart/line.rs"
if [ -z "$self_test" ] && apply "$work/old" --reverse --check "$patch" 2>/dev/null; then
    echo "LANDED the library contains the change of area-fill-order.patch"
    echo "== nothing to check; this directory can be deleted"
    exit 0
fi
if [ -n "$on" ]; then
    apply "$work/old" "$on" || stop 3 "$on does not apply"
    echo "PATCH $(basename "$on") applied to both sides"
fi

# The comparison, which is not a test of the repository: draws random charts
# and writes a line for each to $AREA_FILL_OUT:
#   <number> <properties> <result> <hash> <pixels written> <hash of their order>
cat >"$work/old/tests/area_fill_order_cases.rs" <<'RUST'
use embedded_charts::{
    axes::{AxisOrientation, AxisPosition, LinearAxis},
    chart::{
        traits::{Chart, ChartBuilder, ChartConfig, Margins},
        CurveChart, LineChart,
    },
    data::{point::Point2D, series::StaticDataSeries},
    grid::{GridSpacing, GridSystem},
    math::interpolation::InterpolationType,
};
use embedded_graphics::{pixelcolor::Rgb565, prelude::*, primitives::Rectangle};
use std::{convert::Infallible, fmt::Write, thread};

const W: u32 = 80;
const H: u32 = 48;

/// A display that keeps the colour of each pixel and how often it was written.
/// The second field is a hash of the positions in the order of the writes.
struct Display(Vec<(u16, u16)>, u64);

impl OriginDimensions for Display {
    fn size(&self) -> Size {
        Size::new(W, H)
    }
}

impl DrawTarget for Display {
    type Color = Rgb565;
    type Error = Infallible;

    fn draw_iter<I: IntoIterator<Item = Pixel<Rgb565>>>(
        &mut self,
        pixels: I,
    ) -> Result<(), Infallible> {
        for Pixel(p, color) in pixels {
            if self.bounding_box().contains(p) {
                let pixel = &mut self.0[(p.y as u32 * W + p.x as u32) as usize];
                *pixel = (color.into_storage(), pixel.1 + 1);
                self.1 = (self.1 ^ (p.y as u64 * u64::from(W) + p.x as u64))
                    .wrapping_mul(0x0100_0000_01b3);
            }
        }
        Ok(())
    }
}

/// SplitMix64.
struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let z = (self.0 ^ (self.0 >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        let z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ (z >> 31)
    }
    /// `lo..=hi`
    fn int(&mut self, lo: i32, hi: i32) -> i32 {
        lo + (self.next() % (hi - lo + 1) as u64) as i32
    }
    fn one_in(&mut self, n: u64) -> bool {
        self.next() % n == 0
    }
    fn real(&mut self, lo: f32, hi: f32) -> f32 {
        lo + (hi - lo) * (self.next() >> 40) as f32 / (1u64 << 24) as f32
    }
}

fn points(r: &mut Rng) -> Vec<(f32, f32)> {
    let n = r.int(1, 14);
    let shape = r.int(0, 5);
    let scale = [1.0, 0.01, 1.0e6][(r.int(0, 9) - 7).max(0) as usize];
    let mut points: Vec<_> = (0..n)
        .map(|i| {
            let (x, y) = match shape {
                0 => (i as f32, r.real(-10.0, 10.0)),
                1 => (-i as f32, r.real(-10.0, 10.0)),
                // Few different values: vertical, flat and repeated points.
                2 => (r.int(0, 4) as f32, r.int(0, 4) as f32),
                // A ring.
                3 => {
                    let a = i as f32 * core::f32::consts::TAU / n as f32;
                    (a.cos() * 8.0 + r.real(0.0, 1.0), a.sin() * 5.0)
                }
                // Forwards, with steps back.
                4 => (i as f32 + r.real(-1.5, 1.5), r.real(0.0, 20.0)),
                _ => (r.real(-20.0, 20.0), r.real(-20.0, 20.0)),
            };
            (x * scale, y * scale)
        })
        .collect();
    if r.one_in(4) {
        for _ in 0..r.int(1, 3) {
            let at = r.int(0, n - 1) as usize;
            let gap = [f32::NAN, f32::INFINITY, f32::NEG_INFINITY][r.int(0, 2) as usize];
            if r.one_in(2) {
                points[at].0 = gap;
            } else {
                points[at].1 = gap;
            }
        }
    }
    points
}

/// Limits of an axis: around the data, or cutting some of it off.
fn axis(r: &mut Rng, values: impl Iterator<Item = f32>, o: AxisOrientation) -> LinearAxis<f32, Rgb565> {
    let (mut lo, mut hi) = values
        .filter(|v| v.is_finite())
        .fold((0.0f32, 1.0f32), |(lo, hi), v| (lo.min(v), hi.max(v)));
    if r.one_in(2) {
        let range = hi - lo;
        lo += range * r.real(0.0, 0.4);
        hi -= range * r.real(0.0, 0.4);
    }
    let position = match o {
        AxisOrientation::Horizontal => AxisPosition::Bottom,
        AxisOrientation::Vertical => AxisPosition::Left,
    };
    LinearAxis::new(lo, hi, o, position)
}

fn case(number: u64) -> String {
    let r = &mut Rng(number.wrapping_mul(0x1234_5678_9abc_def1));
    let points = points(r);
    let mut tags = String::new();
    let mut tag = |name: &str| write!(tags, "{name},").unwrap();

    let curve = r.one_in(2);
    let closed = curve && r.one_in(2);
    let filled = !r.one_in(10);
    let smooth = !curve && r.one_in(3);
    let anti_alias = cfg!(feature = "anti-aliasing") && r.one_in(5);
    let subdivisions = r.int(1, 12) as u32;
    let width = r.int(0, 4) as u32;
    let margins = Margins::new(
        r.int(0, 9) as u32,
        r.int(0, 9) as u32,
        r.int(0, 9) as u32,
        r.int(0, 9) as u32,
    );
    let x_axis = r
        .one_in(4)
        .then(|| axis(r, points.iter().map(|p| p.0), AxisOrientation::Horizontal));
    let y_axis = r
        .one_in(4)
        .then(|| axis(r, points.iter().map(|p| p.1), AxisOrientation::Vertical));
    let grid = r.one_in(4).then(|| {
        GridSystem::<Rgb565>::builder()
            .horizontal_linear(GridSpacing::Pixels(r.int(3, 20) as u32))
            .vertical_linear(GridSpacing::Pixels(r.int(3, 20) as u32))
            .build()
    });
    let viewport = if r.one_in(3) {
        Rectangle::new(
            Point::new(r.int(-60, 60), r.int(-40, 40)),
            Size::new(r.int(0, 120) as u32, r.int(0, 80) as u32),
        )
    } else {
        Rectangle::new(Point::zero(), Size::new(W, H))
    };

    tag(if curve { "curve" } else { "line" });
    for (is, name) in [
        (closed, "closed"),
        (filled, "filled"),
        (smooth, "smooth"),
        (anti_alias, "anti-aliased"),
        (x_axis.is_some() || y_axis.is_some(), "axes"),
        (grid.is_some(), "grid"),
        (points.windows(2).any(|w| w[1].0 < w[0].0), "unsorted"),
        (
            points.iter().any(|p| !(p.0.is_finite() && p.1.is_finite())),
            "gaps",
        ),
    ] {
        if is {
            tag(name);
        }
    }

    let mut data = StaticDataSeries::<Point2D, 256>::new();
    for (x, y) in points {
        data.push(Point2D::new(x, y)).unwrap();
    }
    let mut config = ChartConfig::<Rgb565>::default();
    config.margins = margins;
    config.background_color = r.one_in(3).then_some(Rgb565::CSS_DARK_GREEN);
    let mut display = Display(vec![(0, 0); (W * H) as usize], 0xcbf2_9ce4_8422_2325);

    // The two builders have these methods in common.
    macro_rules! common {
        ($builder:expr) => {{
            let mut b = $builder.line_color(Rgb565::YELLOW).line_width(width);
            if filled {
                b = b.fill_area(Rgb565::BLUE);
            }
            if let Some(axis) = x_axis {
                b = b.with_x_axis(axis);
            }
            if let Some(axis) = y_axis {
                b = b.with_y_axis(axis);
            }
            if let Some(grid) = grid {
                b = b.with_grid(grid);
            }
            b
        }};
    }
    let result = if curve {
        let kind = [
            InterpolationType::Linear,
            InterpolationType::CubicSpline,
            InterpolationType::CatmullRom,
            InterpolationType::Bezier,
        ][r.int(0, 3) as usize];
        let b = common!(CurveChart::<Rgb565>::builder())
            .interpolation_type(kind)
            .subdivisions(subdivisions)
            .closed(closed);
        b.build().and_then(|chart| {
            #[cfg(feature = "anti-aliasing")]
            let chart = {
                let mut chart = chart;
                let mut style = chart.style().clone();
                style.anti_alias =
                    anti_alias.then(|| embedded_charts::render::aa::AntiAlias::over(Rgb565::BLACK));
                chart.set_style(style);
                chart
            };
            chart.draw(&data, &config, viewport, &mut display)
        })
    } else {
        let b = common!(LineChart::<Rgb565>::builder())
            .smooth(smooth)
            .smooth_subdivisions(subdivisions);
        #[cfg(feature = "anti-aliasing")]
        let b = if anti_alias { b.anti_alias(Rgb565::BLACK) } else { b };
        b.build()
            .and_then(|chart| chart.draw(&data, &config, viewport, &mut display))
    };
    // FNV-1a over the colour of each pixel and how often it was written.
    let hash = display
        .0
        .iter()
        .flat_map(|&(color, writes)| [color, writes])
        .fold(0xcbf2_9ce4_8422_2325_u64, |h, v| {
            (h ^ u64::from(v)).wrapping_mul(0x0100_0000_01b3)
        });
    let written: u64 = display.0.iter().map(|&(_, writes)| u64::from(writes)).sum();
    let result = format!("{result:?}").replace(' ', "");
    let order = display.1;
    format!("{number} {tags} {result} {hash:016x} {written} {order:016x}\n")
}

#[test]
fn area_fill_order_cases() {
    let count: u64 = std::env::var("AREA_FILL_CHARTS").unwrap().parse().unwrap();
    let threads = thread::available_parallelism().map_or(2, |n| n.get() as u64);
    let out: String = thread::scope(|s| {
        let parts: Vec<_> = (0..threads)
            .map(|t| {
                let part = count * t / threads..count * (t + 1) / threads;
                s.spawn(move || part.map(case).collect::<String>())
            })
            .collect();
        parts.into_iter().map(|p| p.join().unwrap()).collect()
    });
    std::fs::write(std::env::var("AREA_FILL_OUT").unwrap(), out).unwrap();
}
RUST

# run <side> <configuration> <cargo test arguments...>
# Each side has its own target directory. In a common one cargo takes the library
# of one side for that of the other: it tells them apart by the path in the
# workspace, which is the same.
run() {
    # shellcheck disable=SC2046 # the words of features are separate arguments
    (cd "$work/$1" && AREA_FILL_CHARTS=$charts AREA_FILL_OUT=$work/$1.$2 \
        cargo test --no-fail-fast $(features "$2") --target-dir "$target/$1" "${@:3}") \
        >"$work/$1.$2.log" 2>&1
}

status=0
# compare <configuration> <file without> <file with>
compare() {
    local count differ few='' name n order
    # The order may change, but nothing else.
    cut -d ' ' -f 1-5 "$2" >"$2.drawn"
    cut -d ' ' -f 1-5 "$3" >"$3.drawn"
    # Lines that run backwards are drawn in another order by the patch. If none
    # is, the same library was compared with itself.
    order=$(paste -d ' ' "$2" "$3" | awk '$6 != $12 { n++ } END { print n + 0 }')
    if [ "$order" -lt 1000 ]; then
        echo "DIFF $1: the order of drawing changes in $order charts only: was the patch built?"
        status=1
    fi
    count=$(wc -l <"$2")
    # Counted among the filled charts that were drawn.
    awk '$2 ~ /,filled,/ && $3 == "Ok(())" && $5 > 0 {
             n++; k = split($2, tag, ","); for (i = 1; i < k; i++) c[tag[i]]++ }
         END { print "all", n + 0; for (t in c) print t, c[t] }' "$2" | sort >"$2.kinds"
    for name in all:10000 closed:1000 unsorted:1000 gaps:1000 axes:1000 grid:1000 smooth:1000; do
        n=$(awk -v t="${name%:*}" '$1 == t { print $2 }' "$2.kinds")
        [ "${n:-0}" -ge "${name#*:}" ] || few+=" ${name%:*}=${n:-0}"
    done
    if [ -n "$few" ]; then
        echo "DIFF $1: the comparison covers too few filled charts:$few"
        status=1
    fi
    if cmp -s "$2.drawn" "$3.drawn"; then
        echo "SAME $1: $count charts; filled and drawn: $(tr '\n' ' ' <"$2.kinds")"
        echo "ORDER $1: $order charts are drawn in another order, as expected"
    else
        differ=$(diff "$2.drawn" "$3.drawn" | grep -c '^>' || true)
        echo "DIFF $1: $differ of $count charts differ, the first:"
        diff "$2.drawn" "$3.drawn" | head -n 4 || true
        status=1
    fi
}

if [ -n "$self_test" ]; then
    run old all-features --test area_fill_order_cases || {
        cat "$work/old.all-features.log" >&2
        stop 3 "the comparison does not build or run"
    }
    failed=0
    # damage <name> <sed command>: the comparison must report the damage
    damage() {
        sed "$2" "$patch" >"$work/damaged"
        if cmp -s "$work/damaged" "$patch"; then
            echo "FAIL $1: the patch was not changed"
            failed=1
            return
        fi
        # One tree and target directory for all, so that only the library is
        # built again.
        [ -d "$work/new" ] || cp -r "$work/old" "$work/new"
        cp "$work/old/src/chart/line.rs" "$work/new/src/chart/line.rs"
        apply "$work/new" "$work/damaged" || stop 3 "$1: the damaged patch does not apply"
        touch "$work/new/src/chart/line.rs"
        rm -f "$work/new.all-features"
        run new all-features --test area_fill_order_cases || true
        status=0
        if [ -f "$work/new.all-features" ]; then
            compare all-features "$work/old.all-features" "$work/new.all-features" >"$work/result"
        elif grep -q '^test result: FAILED' "$work/new.all-features.log"; then
            echo "DIFF the comparison panics" >"$work/result"
            status=1
        else
            cat "$work/new.all-features.log" >&2
            stop 3 "$1: does not build"
        fi
        if grep -q -E 'charts differ|panics' "$work/result"; then
            echo "REFUSED $1: $(grep -m 1 -E 'charts differ|panics' "$work/result")"
        else
            echo "FAIL $1: not noticed"
            failed=1
        fi
    }
    damage no-columns-to-the-left 's/^+\( *for x in \)before\.chain(after)/+\1after/'
    damage every-column-again 's/^+\( *let after = \)end\.max(area\.left)/+\1left.max(area.left)/'
    damage range-one-short 's/^+\( *end = end\.max(right\) + 1)/+\1)/'
    damage left-end-forgotten 's/^+\( *start = \)start\.min(left)/+\1left/'
    damage last-column-lost 's/^+\( *let after = .*\) + 1;/+\1;/'
    [ "$failed" -eq 0 ] || exit 1
    echo "== self-test passed"
    exit 0
fi

apply "$work/old" --check "$patch" || stop 3 "area-fill-order.patch does not apply"
cp -r "$work/old" "$work/new"
apply "$work/new" "$patch"
echo "PATCH area-fill-order.patch applied"

# The tests of line and curve charts, and of what is drawn with them.
tests=(--lib --test area_fill_order_cases)
for f in "$work"/old/tests/*.rs; do
    name=$(basename "$f" .rs)
    case $name in
        area_fill_order_cases) ;;
        *line* | *curve* | *fill* | *catmull*) tests+=(--test "$name") ;;
    esac
done
[ "${#tests[@]}" -gt 20 ] || stop 3 "too few line and curve tests found"

for c in "${configs[@]}"; do
    these=("${tests[@]}")
    if [ -n "$full" ] && [ "$c" = all-features ]; then these=(); fi
    { run old "$c" --test area_fill_order_cases || exit 1; } &
    old=$!
    run new "$c" "${these[@]}" || true
    wait "$old" || {
        cat "$work/old.$c.log" >&2
        stop 3 "the comparison does not build or run without the patch ($c)"
    }
    log=$work/new.$c.log
    if ! grep -q '^test result' "$log"; then
        cat "$log" >&2
        stop 3 "the tests do not build ($c)"
    fi
    if grep -E '^(test result: FAILED|error)' "$log" >"$work/errors"; then
        echo "DIFF $c: tests fail with the patch:"
        cat "$work/errors"
        grep -A 4 panicked "$log" | head -n 20 || true
        status=1
    else
        # The comparison itself is one of the passed tests.
        what="line and curve tests"
        [ "${#these[@]}" -gt 0 ] || what="cargo test --all-features"
        awk -v c="$c" -v what="$what" '/^test result: ok/ { p += $4; i += $8 }
            END { print "TESTS " c ", " what ": " p - 1 " passed, 0 failed, " i " ignored" }' "$log"
    fi
    if [ -f "$work/new.$c" ]; then
        compare "$c" "$work/old.$c" "$work/new.$c"
    else
        echo "DIFF $c: the comparison panics with the patch"
        status=1
    fi
done

if [ "$status" -eq 0 ]; then echo "== passed"; else echo "== failed" >&2; fi
exit "$status"
