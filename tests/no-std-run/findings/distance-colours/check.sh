#!/usr/bin/env bash
# Shows that ScatterChart draws wrong DistanceBased colours for negative data,
# and that distance-colours.patch repairs it without changing the colours of
# data with only positive values.
#
#   check.sh [<library tree>]
#
# <library tree> is a checkout of embedded-charts (default: the one that holds
# this directory). It is only read: two copies under $TMPDIR are built for the
# host, one of them patched, with each of the five maths backends alone. In each
# copy it runs tests/scatter_value_mapping.rs with the new test (the unpatched
# copy gets the test hunk of the patch only) and a program that records the
# colours of 2,000 seeded data sets.
#
# Environment: TMPDIR (required), RUN_TIMEOUT (seconds for one program, default
# 300).
#
# Exit status:
#   0  the library tree colours negative data correctly
#   1  the known fault is still in the library tree, and the patch repairs it
#   2  wrong usage, or a tool is missing
#   3  build error
#   4  a program timed out
#   5  unexpected result: the new test passes without the patch or fails with
#      it, another test fails, a colour of positive data changes, the patch
#      does not apply, or a step of this script failed
set -Eeuo pipefail
export LC_ALL=C
trap 'echo "check.sh: line $LINENO failed" >&2; exit 5' ERR

here=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
patch=$here/distance-colours.patch
backends=(floating-point libm-math fixed-point integer-math cordic-math)
new_test=distance_colors_of_negative_data
sets=2000

die() {
    echo "check.sh: $*" >&2
    exit 2
}

tree=
while [ $# -gt 0 ]; do
    case $1 in
        -h | --help)
            sed -n '2,/^set /{/^set /d;s/^# \{0,1\}//;p}' "${BASH_SOURCE[0]}"
            exit 0
            ;;
        -*) die "unknown option '$1'" ;;
        *)
            [ -z "$tree" ] || die "only one library tree"
            tree=$1
            ;;
    esac
    shift
done
[ -n "${TMPDIR:-}" ] || die "TMPDIR is not set; the copies and builds go there"
[ -d "$TMPDIR" ] || die "TMPDIR is not a directory"
limit=${RUN_TIMEOUT:-300}
[[ $limit =~ ^[1-9][0-9]*$ ]] || die "RUN_TIMEOUT is not a positive number"
tree=${tree:-$here/../../../..}
grep -qx 'name = "embedded-charts"' "$tree/Cargo.toml" 2>/dev/null ||
    die "$tree is not a checkout of embedded-charts"
tree=$(cd "$tree" && pwd)
for tool in cargo git timeout; do
    command -v "$tool" >/dev/null || die "$tool not found"
done

work=$(mktemp -d "$TMPDIR/distance-colours.XXXXXX")
trap 'rm -rf "$work"' EXIT
# Settings from outside that would change what is built.
unset CARGO_BUILD_TARGET RUSTFLAGS CARGO_ENCODED_RUSTFLAGS CARGO_BUILD_RUSTFLAGS CARGO_TARGET_DIR
export CARGO_TERM_COLOR=never

# make_copy <name>: the library without its dev-dependencies, which the two
# programs do not need (one of them needs SDL).
make_copy() {
    mkdir "$work/$1"
    (cd "$tree" && tar -c Cargo.toml Cargo.lock README.md src tests/*.rs benches examples) |
        tar -x -C "$work/$1"
    awk '/^\[/ { skip = ($0 == "[dev-dependencies]") } !skip' \
        "$tree/Cargo.toml" >"$work/$1/Cargo.toml"
    cat >"$work/$1/tests/positive_colours.rs" <<'EOF'
//! Writes the DistanceBased colours of seeded data sets to the file named by
//! COLOURS: first with only positive values, then the same sets negated.

use embedded_charts::{
    chart::{
        traits::{Chart, ChartConfig},
        ColorMapping, ColorMappingStrategy, PointShape, ScatterChart,
    },
    data::{point::Point2D, series::StaticDataSeries},
};
use embedded_graphics::{pixelcolor::Rgb565, prelude::*, primitives::Rectangle};

#[derive(Default)]
struct Colours(Vec<u8>);

impl OriginDimensions for Colours {
    fn size(&self) -> Size {
        Size::new(256, 256)
    }
}

impl DrawTarget for Colours {
    type Color = Rgb565;
    type Error = core::convert::Infallible;

    fn draw_iter<I>(&mut self, pixels: I) -> Result<(), Self::Error>
    where
        I: IntoIterator<Item = Pixel<Rgb565>>,
    {
        assert_eq!(pixels.into_iter().count(), 0, "only filled squares");
        Ok(())
    }

    fn fill_solid(&mut self, _: &Rectangle, colour: Rgb565) -> Result<(), Self::Error> {
        self.0.push(colour.r());
        Ok(())
    }
}

/// xorshift64*
struct Random(u64);

impl Random {
    fn below(&mut self, n: u64) -> u64 {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        (self.0.wrapping_mul(0x2545_f491_4f6c_dd1d) >> 32) % n
    }

    /// Values of one axis: an offset (often 0) and a span of their own decade,
    /// all above 0. Some spans are narrow against the offset.
    fn axis(&mut self, points: usize) -> Vec<f32> {
        let unit = 10f32.powi(self.below(37) as i32 - 6);
        let offset = [0.0, 0.0, 1.0, 1000.0][self.below(4) as usize];
        let steps = [4, 100, 1_000_000][self.below(3) as usize];
        (0..points)
            .map(|_| (offset + (1 + self.below(steps)) as f32 / steps as f32) * unit)
            .collect()
    }
}

fn colours(count: u8, points: &[(f32, f32)]) -> Vec<u8> {
    let mut palette = heapless::Vec::new();
    for i in 0..count {
        palette.push(Rgb565::new(i, 0, 0)).unwrap();
    }
    let chart = ScatterChart::builder()
        .point_shape(PointShape::Square)
        .with_color_mapping(ColorMapping {
            colors: palette,
            strategy: ColorMappingStrategy::DistanceBased,
        })
        .build()
        .unwrap();
    let mut data: StaticDataSeries<Point2D, 256> = StaticDataSeries::new();
    for &(x, y) in points {
        data.push(Point2D::new(x, y)).unwrap();
    }
    let mut target = Colours::default();
    let viewport = Rectangle::new(Point::zero(), Size::new(256, 256));
    chart
        .draw(&data, &ChartConfig::default(), viewport, &mut target)
        .unwrap();
    assert_eq!(target.0.len(), points.len());
    target.0
}

#[test]
fn record() {
    let sets: u64 = std::env::var("SETS").unwrap().parse().unwrap();
    let (mut positive, mut negated) = (String::new(), String::new());
    for seed in 1..=sets {
        let mut random = Random(seed.wrapping_mul(0x9e37_79b9_7f4a_7c15));
        // `Rgb565` has 32 levels of red, one per palette entry.
        let count = 2 + random.below(15) as u8;
        let points = 1 + random.below(32) as usize;
        let (x, y) = (random.axis(points), random.axis(points));
        assert!(x.iter().chain(&y).all(|&v| v > 0.0 && v.is_finite()));
        let set: Vec<_> = x.into_iter().zip(y).collect();
        positive += &format!("{seed} {:?}\n", colours(count, &set));
        let set: Vec<_> = set.iter().map(|&(x, y)| (-x, -y)).collect();
        negated += &format!("{seed} {:?}\n", colours(count, &set));
    }
    let path = std::env::var("COLOURS").unwrap();
    std::fs::write(format!("{path}.positive"), positive).unwrap();
    std::fs::write(format!("{path}.negated"), negated).unwrap();
}
EOF
}

# apply <copy> [git apply options]. The ceiling keeps git from taking the copy
# for a part of a repository around it.
apply() {
    local copy=$1
    shift
    (cd "$work/$copy" && GIT_CEILING_DIRECTORIES=$work git apply "$@" "$patch") 2>>"$work/apply.log"
}

make_copy before
make_copy after
state=open
if apply after; then
    echo "Patch: applies to $tree"
    apply before --include='tests/*'
elif apply after --reverse --check; then
    echo "Patch: already in $tree"
    state=applied
else
    cat "$work/apply.log" >&2
    echo "check.sh: the patch does not apply to $tree" >&2
    exit 5
fi
copies=(before after)
[ "$state" = open ] || copies=(after)

# run <copy> <backend> <test binary>: the output goes to $work/run.log and the
# exit status to $status.
run() {
    local cargo=(cargo test --no-default-features --features "scatter,$2"
        --target-dir "$work/target-$1" --test "$3")
    if ! (cd "$work/$1" && "${cargo[@]}" --no-run) >"$work/build.log" 2>&1; then
        cat "$work/build.log"
        echo "check.sh: build error ($1, $2, $3)" >&2
        exit 3
    fi
    status=0
    (cd "$work/$1" && SETS=$sets COLOURS="$work/$1-$2" timeout -k 5 "$limit" "${cargo[@]}") \
        >"$work/run.log" 2>&1 </dev/null || status=$?
    if [ "$status" -eq 124 ] || [ "$status" -eq 137 ]; then
        echo "check.sh: TIMEOUT after $limit s ($1, $2, $3)" >&2
        exit 4
    fi
}

unexpected=0
# bad <message>
bad() {
    echo "UNEXPECTED: $*"
    unexpected=$((unexpected + 1))
}

for backend in "${backends[@]}"; do
    for copy in "${copies[@]}"; do
        run "$copy" "$backend" scatter_value_mapping
        summary=$(grep '^test result:' "$work/run.log" || echo 'no result')
        echo "$backend, $copy: $summary"
        if [ "$copy" = after ]; then
            if [ "$status" -ne 0 ] || ! grep -qx "test $new_test ... ok" "$work/run.log"; then
                cat "$work/run.log"
                bad "$backend: the tests do not pass with the patch"
            fi
        elif [ "$status" -eq 0 ] || ! grep -qx "test $new_test ... FAILED" "$work/run.log" ||
            [[ $summary != *" 1 failed;"* ]]; then
            cat "$work/run.log"
            bad "$backend: without the patch the new test alone should fail"
        else
            grep -A2 '^assertion' "$work/run.log"
        fi

        run "$copy" "$backend" positive_colours
        if [ "$status" -ne 0 ]; then
            cat "$work/run.log"
            bad "$backend, $copy: the colours were not recorded"
        fi
    done
    [ "$state" = open ] || continue
    before=$work/before-$backend after=$work/after-$backend
    if ! [ -s "$before.positive" ] || ! [ -s "$after.positive" ]; then
        continue
    fi
    lines=$(wc -l <"$after.positive")
    if [ "$lines" -ne "$sets" ]; then
        bad "$backend: $lines data sets instead of $sets"
    fi
    if cmp -s "$before.positive" "$after.positive"; then
        echo "$backend: $lines positive data sets, the same colours before and after"
    else
        diff "$before.positive" "$after.positive" | head
        bad "$backend: colours of positive data changed"
    fi
    # The control: the comparison can see the change that the patch makes.
    changed=$(diff "$before.negated" "$after.negated" | grep -c '^>' || true)
    echo "$backend: the same sets negated, $changed change colours"
    [ "$changed" -gt 0 ] || bad "$backend: no negated set changed"
done

echo "Summary: $unexpected unexpected; the fault is $([ "$state" = open ] && echo "present" || echo "fixed") in $tree"
if [ "$unexpected" -ne 0 ]; then exit 5; fi
if [ "$state" = open ]; then exit 1; fi
exit 0
