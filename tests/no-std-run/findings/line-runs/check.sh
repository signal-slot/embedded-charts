#!/usr/bin/env bash
# Checks line-runs.patch: applies line-stack.patch and then this patch to a
# scratch copy of the library, runs the tests that the patch changes, and draws
# lines through mipidsi's ST7789 driver on a simulated bus without and with the
# patch. Lines one pixel wide must need fewer address windows, lines two pixels
# wide the same traffic, and every picture must stay the same.
#
#   check.sh [--tree <checkout>] [backend...]
#   check.sh --self-test
#
#   backend      maths backends (default: floating-point; "all" for all five)
#   --tree       check the library of another checkout (default: this one)
#   --self-test  damage the patch in five ways; each must be refused
#
# The library is only read. Everything is built in a new directory under $TMPDIR,
# which must be set, and removed at the end. No window count or checksum is
# stored here.
#
# Exit status:
#   0  all of this is so, or the library contains the change already
#   1  a test fails, the windows do not fall, or a picture changes
#   2  wrong usage, or a tool is missing
#   3  a patch does not apply, or a build failed
set -Eeuo pipefail
export LC_ALL=C CARGO_TERM_COLOR=never
trap 'echo "check.sh: line $LINENO failed" >&2; exit 3' ERR

here=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
tree=$(cd "$here/../../../.." && pwd)
all=(floating-point libm-math fixed-point integer-math cordic-math)

stop() {
    echo "check.sh: ${*:2}" >&2
    exit "$1"
}

backends=()
self_test=
patch=${LINE_RUNS_PATCH:-$here/line-runs.patch} # set by --self-test
stack_patch=$here/../line-stack/line-stack.patch
while [ $# -gt 0 ]; do
    case $1 in
        --self-test) self_test=1 ;;
        --tree)
            if [ $# -lt 2 ] || [ ! -d "$2/src" ]; then stop 2 "--tree needs a checkout of the library"; fi
            tree=$(cd "$2" && pwd)
            shift
            ;;
        all) backends=("${all[@]}") ;;
        *)
            [[ " ${all[*]} " == *" $1 "* ]] || stop 2 "unknown argument '$1' (${all[*]}, or all)"
            [[ " ${backends[*]} " == *" $1 "* ]] || backends+=("$1")
            ;;
    esac
    shift
done
[ "${#backends[@]}" -gt 0 ] || backends=(floating-point)
[ -d "${TMPDIR:-}" ] || stop 2 "TMPDIR must name a directory; the builds go there"
for tool in cargo git tar; do
    command -v "$tool" >/dev/null || stop 2 "$tool not found"
done
[ -f "$patch" ] || stop 2 "$patch not found"
# Settings from outside that would change what is built, or where.
unset CARGO_BUILD_TARGET CARGO_TARGET_DIR CARGO_BUILD_TARGET_DIR CARGO_BUILD_BUILD_DIR \
    RUSTFLAGS CARGO_ENCODED_RUSTFLAGS CARGO_BUILD_RUSTFLAGS
export CARGO_PROFILE_DEV_DEBUG=0 CARGO_INCREMENTAL=0 CARGO_BUILD_JOBS=2

work=$(mktemp -d "$TMPDIR/line-runs.XXXXXX")
work=$(cd "$work" && pwd)
trap 'rm -rf "${work:?}"' EXIT

# in_copy <copy> <git apply arguments>: git must not take the copy for a part of a
# repository around it, or it would skip a patch silently.
in_copy() { (cd "$work/$1" && GIT_CEILING_DIRECTORIES=$work git apply "${@:2}"); }

# Without dev-dependencies: that avoids SDL and keeps `std` out of the library.
mkdir "$work/without"
tar -C "$tree" --exclude=stack-usage\* --exclude=no-std-run --exclude=no-alloc-link \
    -cf - Cargo.toml README.md src tests benches examples | tar -C "$work/without" -xf -
awk '/^\[/ { skip = ($0 == "[dev-dependencies]") } !skip; END { print "\n[workspace]" }' \
    "$tree/Cargo.toml" >"$work/without/Cargo.toml"
[ ! -f "$tree/Cargo.lock" ] || cp "$tree/Cargo.lock" "$work/without"

# The program that draws and counts. It takes the library beside it.
probe() { # <copy>
    local dir=$work/probe-$1
    mkdir -p "$dir/src"
    [ ! -f "$tree/Cargo.lock" ] || cp "$tree/Cargo.lock" "$dir"
    {
        printf '[package]\nname = "probe"\nversion = "0.0.0"\nedition = "2021"\n[features]\n'
        for b in "${all[@]}"; do echo "$b = [\"embedded-charts/$b\"]"; done
        printf '[dependencies]\nembedded-graphics = "0.8"\nembedded-hal = "1.0"\nmipidsi = "=0.10.0"\n'
        echo "embedded-charts = { path = \"../$1\", default-features = false, features = [\"line\"] }"
        echo '[workspace]'
    } >"$dir/Cargo.toml"
    cat >"$dir/src/main.rs" <<'EOF'
//! Draws line charts through mipidsi on a simulated SPI bus. One line per chart
//! and driver: name, windows, transactions, bytes, checksum, lit pixels.
use std::{cell::RefCell, convert::Infallible};

use embedded_charts::prelude::*;
use embedded_graphics::{draw_target::DrawTarget, pixelcolor::Rgb565, prelude::*, primitives::Rectangle};
use embedded_hal::{delay::DelayNs, digital, spi};
use mipidsi::{interface::SpiInterface, models::ST7789, options::ColorInversion, Builder};

const W: usize = 240;
const H: usize = 320;

/// The controller at the other end of the bus: windows and memory writes.
struct Panel {
    data: bool,
    command: u8,
    args: Vec<u8>,
    x: (usize, usize),
    y: (usize, usize),
    at: (usize, usize),
    memory: Vec<u16>,
    windows: u32,
    transactions: u32,
    bytes: u32,
}

impl Panel {
    fn byte(&mut self, byte: u8) {
        self.bytes += 1;
        if !self.data {
            self.command = byte;
            self.args.clear();
            if byte == 0x2c {
                self.windows += 1;
                self.at = (self.x.0, self.y.0);
            }
            return;
        }
        self.args.push(byte);
        let pair = |a: &[u8]| usize::from(u16::from_be_bytes([a[0], a[1]]));
        match (self.command, self.args.len()) {
            (0x2a, 4) => self.x = (pair(&self.args), pair(&self.args[2..])),
            (0x2b, 4) => self.y = (pair(&self.args), pair(&self.args[2..])),
            (0x2c, 2) => {
                let (x, y) = self.at;
                assert!(x <= self.x.1 && y <= self.y.1, "more pixels than the window holds");
                self.memory[y * W + x] = pair(&self.args) as u16;
                self.at = if x == self.x.1 { (self.x.0, y + 1) } else { (x + 1, y) };
                self.args.clear();
            }
            _ => {}
        }
    }
}

struct Bus<'a>(&'a RefCell<Panel>);
struct DataPin<'a>(&'a RefCell<Panel>);
struct NoDelay;

impl spi::ErrorType for Bus<'_> {
    type Error = Infallible;
}

impl spi::SpiDevice for Bus<'_> {
    fn transaction(&mut self, operations: &mut [spi::Operation<'_, u8>]) -> Result<(), Infallible> {
        let mut panel = self.0.borrow_mut();
        panel.transactions += 1;
        for operation in operations {
            match operation {
                spi::Operation::Write(bytes) => bytes.iter().for_each(|&b| panel.byte(b)),
                _ => panic!("the driver only writes"),
            }
        }
        Ok(())
    }
}

impl digital::ErrorType for DataPin<'_> {
    type Error = Infallible;
}

impl digital::OutputPin for DataPin<'_> {
    fn set_low(&mut self) -> Result<(), Infallible> {
        self.0.borrow_mut().data = false;
        Ok(())
    }
    fn set_high(&mut self) -> Result<(), Infallible> {
        self.0.borrow_mut().data = true;
        Ok(())
    }
}

impl DelayNs for NoDelay {
    fn delay_ns(&mut self, _: u32) {}
}

/// A driver that opens a window for every pixel of `draw_iter`.
struct EachPixel<'a, D>(&'a mut D);

impl<D: OriginDimensions> OriginDimensions for EachPixel<'_, D> {
    fn size(&self) -> Size {
        self.0.size()
    }
}

impl<D: DrawTarget<Color = Rgb565> + OriginDimensions> DrawTarget for EachPixel<'_, D> {
    type Color = Rgb565;
    type Error = D::Error;
    fn draw_iter<I: IntoIterator<Item = Pixel<Rgb565>>>(&mut self, pixels: I) -> Result<(), D::Error> {
        pixels.into_iter().try_for_each(|p| self.0.draw_iter([p]))
    }
    fn fill_solid(&mut self, area: &Rectangle, color: Rgb565) -> Result<(), D::Error> {
        self.0.fill_solid(area, color)
    }
}

fn draw<D: DrawTarget<Color = Rgb565>>(ys: &[f32], width: u32, target: &mut D)
where
    D::Error: core::fmt::Debug,
{
    let mut data: StaticDataSeries<Point2D, 256> = StaticDataSeries::new();
    for (i, y) in ys.iter().enumerate() {
        data.push(Point2D::new(i as f32, *y)).unwrap();
    }
    let chart = LineChart::builder()
        .line_color(Rgb565::YELLOW)
        .line_width(width)
        .margins(Margins::all(0))
        .build()
        .unwrap();
    let area = Rectangle::new(Point::zero(), Size::new(240, 100));
    chart.draw(&data, chart.config(), area, target).unwrap();
}

fn main() {
    let mut seed = 1u32;
    let mut random = || {
        seed = seed.wrapping_mul(1_103_515_245).wrapping_add(12_345);
        (seed >> 16) % 1000
    };
    // 32 slowly changing points and one outlier; 16 points of a pulse; 64
    // random points; 48 of a wave; 120 of a random walk; two at 45 degrees.
    let mut flat: Vec<f32> = (0..32).map(|i| 20.0 + ((i * 7) % 5) as f32 * 0.2).collect();
    flat[20] = 40.0;
    let steep: Vec<f32> = (0..16).map(|i| if i % 4 < 2 { 1.0 } else { 9.0 }).collect();
    let noisy: Vec<f32> = (0..64).map(|_| random() as f32).collect();
    let wave: Vec<f32> = (0..48).map(|i| 20.0 + (i as f32 * 0.4).sin() * 15.0).collect();
    let mut level = 0.0;
    let walk: Vec<f32> = (0..120)
        .map(|_| {
            level += random() as f32 - 499.5;
            level
        })
        .collect();
    let diagonal: Vec<f32> = [0.0, 5.0, 2.0, 7.0, 4.0, 9.0].to_vec();

    for (name, ys) in [
        ("flat", &flat),
        ("steep", &steep),
        ("noisy", &noisy),
        ("wave", &wave),
        ("walk", &walk),
        ("diagonal", &diagonal),
    ] {
        for width in [1, 2] {
            for driver in ["mipidsi", "each-pixel"] {
                let panel = RefCell::new(Panel {
                    data: false,
                    command: 0,
                    args: Vec::new(),
                    x: (0, 0),
                    y: (0, 0),
                    at: (0, 0),
                    memory: vec![0; W * H],
                    windows: 0,
                    transactions: 0,
                    bytes: 0,
                });
                let mut buffer = [0; 512];
                let mut display = Builder::new(
                    ST7789,
                    SpiInterface::new(Bus(&panel), DataPin(&panel), &mut buffer),
                )
                .invert_colors(ColorInversion::Inverted)
                .init(&mut NoDelay)
                .unwrap();
                {
                    let mut p = panel.borrow_mut();
                    (p.windows, p.transactions, p.bytes) = (0, 0, 0);
                }
                if driver == "mipidsi" {
                    draw(ys, width, &mut display);
                } else {
                    draw(ys, width, &mut EachPixel(&mut display));
                }
                let p = panel.borrow();
                let fnv = p.memory.iter().flat_map(|v| v.to_be_bytes()).fold(0x811c_9dc5_u32, |h, b| {
                    (h ^ u32::from(b)).wrapping_mul(0x0100_0193)
                });
                let lit = p.memory.iter().filter(|&&v| v != 0).count();
                println!(
                    "{width} {name} {driver} {} {} {} {fnv:08x} {lit}",
                    p.windows, p.transactions, p.bytes
                );
            }
        }
    }
}
EOF
    if ! (cd "$dir" && cargo metadata --format-version 1 >/dev/null 2>"$work/probe-$1.log"); then
        cat "$work/probe-$1.log" >&2
        stop 3 "the dependencies of the probe cannot be resolved"
    fi
}
# measure <copy> <backend>: the output goes to <copy>.<backend>
measure() {
    (cd "$work/probe-$1" && cargo run --locked --quiet --features "$2" --target-dir "$work/target-probe-$1") \
        >"$work/$1.$2" 2>"$work/probe-$1.log"
}

landed() {
    echo "LANDED the library contains the change of line-runs.patch: $*"
    echo "== nothing to check; this directory can be deleted"
    exit 0
}
# Without its part for src/ the patch would count as landed.
grep -q '^+++ b/src/chart/line\.rs' "$patch" || stop 3 "line-runs.patch has no change of src/chart/line.rs"
if in_copy without --reverse --check --include='src/*' "$patch" 2>/dev/null; then
    landed "the patch is in src/chart/line.rs"
fi

# refuse <message>: a patch does not apply. Either it is damaged or out of date, or
# the change is in the library in another form. Then no segment one pixel wide
# is left for draw_iter, and the driver of a window per pixel needs no more
# windows than mipidsi, on any data set.
refuse() {
    probe without
    if measure without floating-point &&
        awk '$1 == 1 && $3 == "mipidsi" { m[$2] = $4; n++ }
             $1 == 1 && $3 != "mipidsi" { e[$2] = $4 }
             END { for (k in m) if (m[k] != e[k]) exit 1; exit n != 6 }' "$work/without.floating-point"; then
        landed "lines one pixel wide are drawn as runs"
    fi
    stop 3 "$1"
}

if grep -q 'fn draw_thin_segment' "$work/without/src/chart/line.rs"; then
    echo "STACK the library contains line-stack.patch"
else
    [ -f "$stack_patch" ] || stop 3 "$stack_patch not found"
    in_copy without --check "$stack_patch" || refuse "line-stack.patch does not apply"
    in_copy without "$stack_patch"
    echo "STACK line-stack.patch applied"
fi

changed=(axes_grid_draw_calls board_draw_calls chart_draw_call_counts curve_backends_draw_calls
    everyday_data line_thin_segments smoothed_fill_draw_calls smoothed_line_draw_calls)
# Older trees do not have this test.
options=()
if [ ! -f "$work/without/tests/everyday_data.rs" ]; then
    echo "SKIP tests/everyday_data.rs: not in this library, so its part of the patch is left out"
    options=(--exclude=tests/everyday_data.rs)
    changed=("${changed[@]/everyday_data/}")
fi
cp -r "$work/without" "$work/with"
in_copy with "${options[@]}" --check "$patch" || refuse "line-runs.patch does not apply"
in_copy with "${options[@]}" "$patch"
echo "PATCH line-runs.patch applied"

if [ -n "$self_test" ]; then
    # damage <name> <expected status> <expected text> <sed command>
    damage() {
        local got=0 dir=$work/$1
        mkdir "$dir"
        sed "$4" "$here/line-runs.patch" >"$dir/patch"
        if cmp -s "$dir/patch" "$here/line-runs.patch"; then
            echo "FAIL $1: the patch was not changed"
            return 1
        fi
        TMPDIR=$dir LINE_RUNS_PATCH=$dir/patch "$here/check.sh" --tree "$tree" >"$dir/log" 2>&1 || got=$?
        if [ "$got" -eq "$2" ] && grep -q "$3" "$dir/log"; then
            echo "REFUSED $1: status $got, $(grep -m 1 "$3" "$dir/log")"
        else
            cat "$dir/log"
            echo "FAIL $1: status $got instead of $2, or no '$3'"
            return 1
        fi
    }
    fill='target.fill_solid(&Rectangle::with_corners(first, last), color)'
    pixels='target.draw_iter(Rectangle::with_corners(first, last).points().map(|p| Pixel(p, color)))'
    pids=()
    damage lost-pixels 1 '^DIFF .*picture' "s/^+  *$fill\$/+        target.fill_solid(\&Rectangle::with_corners(first, first), color)/" &
    pids+=($!)
    damage single-pixels 1 '^DIFF .*each-pixel.*windows' "s/$fill/$pixels/" &
    pids+=($!)
    failed=0
    for p in "${pids[@]}"; do wait "$p" || failed=1; done
    damage old-limit 1 '^DIFF .*board_draw_calls' 's/^+        133,/+        35,/' &
    pids=($!)
    damage other-context 3 'does not apply' 's/^         let (mut at, mut error)/         let (mut here, mut error)/' &
    pids+=($!)
    damage no-source 3 'has no change of src' '/^diff --git a.src/,/^diff --git a.tests/d' &
    pids+=($!)
    for p in "${pids[@]}"; do wait "$p" || failed=1; done
    [ "$failed" -eq 0 ] || exit 1
    echo "== self-test passed"
    exit 0
fi

(cd "$work/with" && cargo metadata --format-version 1 >/dev/null 2>"$work/metadata.log") || {
    cat "$work/metadata.log" >&2
    stop 3 "cargo metadata failed"
}
probe without
probe with

# tests: the changed test files with each backend. The features are those that
# the default build tests, and the charts of chart_draw_call_counts.
tests() {
    local b names=()
    for t in "${changed[@]}"; do [ -z "$t" ] || names+=(--test "$t"); done
    for b in "${backends[@]}"; do
        (cd "$work/with" && cargo test --locked --no-fail-fast --no-default-features \
            --features "$b,basic-charts,advanced-charts,heatmap,box-plot,error-bars" \
            --target-dir "$work/target-tests" "${names[@]}") >"$work/tests.$b" 2>&1 || true
    done
}
tests &
tests_job=$!
# A side has its own target directory, so both can be built at the same time.
sides() {
    local b
    for b in "${backends[@]}"; do measure "$1" "$b" || return 1; done
}
sides without &
a=$!
sides with &
c=$!
wait "$a" || { cat "$work/probe-without.log" >&2; stop 3 "the probe failed without the patch"; }
wait "$c" || { cat "$work/probe-with.log" >&2; stop 3 "the probe failed with the patch"; }
wait "$tests_job"

status=0
bad() {
    echo "DIFF $*"
    status=1
}

for b in "${backends[@]}"; do
    # Every changed file must have run; without floating-point some hold no test.
    want=(thin_segments_are_styled_lines curve_cubic_spline_draw_calls)
    if [ "$b" = floating-point ]; then
        want+=(line_32_points_128x64_binary line_48_points_320x240_rgb565 curve_draw_calls
            line_axes_grid_legend_draw_calls dashboard_two_panels_draw_calls
            smoothed_fill_binary_128x64 smoothed_fill_rgb565_320x240
            smoothed_line_128x64_binary_counts smoothed_line_320x240_rgb565_counts)
    fi
    if ! grep -q '^test result' "$work/tests.$b"; then
        cat "$work/tests.$b" >&2
        stop 3 "the tests do not build with $b"
    fi
    ok=1
    for t in "${want[@]}"; do
        grep -q "^test $t \.\.\. ok$" "$work/tests.$b" || { bad "$b: test $t did not pass"; ok=0; }
    done
    while read -r t; do
        bad "$b: $t fails"
        ok=0
    done < <(sed -n 's/^error: test failed, to rerun pass `--test \(.*\)`$/\1/p' "$work/tests.$b")
    files=$(grep -c '^test result: ok' "$work/tests.$b" || true)
    passed=$(awk '/^test result: ok/ { n += $4 } END { print n + 0 }' "$work/tests.$b")
    if [ "$ok" -eq 1 ]; then echo "TESTS $b: $passed passed in $files files"; fi
done

for b in "${backends[@]}"; do
    [ "$(wc -l <"$work/without.$b")" -eq 24 ] || stop 3 "$b: the probe did not draw everything"
    echo
    echo "$b, simulated ST7789, line area 240x100"
    printf '%-6s%-10s%-12s%20s%20s%20s\n' width data driver windows transactions bytes
    paste -d ' ' "$work/without.$b" "$work/with.$b" >"$work/both"
    while read -r w n d w0 t0 b0 f0 l0 w1 n1 d1 w2 t2 b2 f2 l2; do
        [ "$w $n $d" = "$w1 $n1 $d1" ] || stop 3 "$b: the two sides drew different charts"
        printf '%-6s%-10s%-12s%20s%20s%20s\n' "$w" "$n" "$d" "$w0 -> $w2" "$t0 -> $t2" "$b0 -> $b2"
        where="$b: width $w, $n, $d:"
        if [ "$f0 $l0" != "$f2 $l2" ] || [ "$l0" -eq 0 ]; then bad "$where the picture changes, or is empty"; fi
        if [ "$w" -eq 2 ]; then
            [ "$w0 $t0 $b0" = "$w2 $t2 $b2" ] || bad "$where the traffic of a wide line changes"
        elif [ "$n" = diagonal ] && [ "$d" = mipidsi ]; then
            # The worst case for runs: the driver joins as much by itself.
            [ "$w2" -le "$w0" ] || bad "$where more windows"
        elif [ "$w2" -ge "$w0" ]; then
            bad "$where the windows do not fall"
        fi
    done <"$work/both"
done
echo
if [ "$status" -eq 0 ]; then
    echo "SAME every picture, without and with the patch"
    echo "== passed"
else
    for b in "${backends[@]}"; do grep -h -A 4 panicked "$work/tests.$b" | head -n 20 || true; done
    echo "== failed" >&2
fi
exit "$status"
