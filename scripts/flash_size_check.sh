#!/bin/bash
# Flash size of small chart programs, with stored or hand-written limits.
#
# Usage: scripts/flash_size_check.sh [--toolchain NAME] [--check]
#            [--max PROGRAM[:TARGET:OPT]=BYTES]...
#
# Generates the programs below in a temporary directory under ${TMPDIR:-target}
# and builds each for thumbv6m-none-eabi and thumbv7em-none-eabihf at opt-level
# "s" and "z" (LTO, one codegen unit, panic abort, features no_std and
# basic-charts, no inline-threshold or other rustc flags, linked with
# rust-lld). It prints a table of .text + .rodata + .data in bytes, with the size
# of an empty program built the same way subtracted. The numbers are link-time
# sizes only, NOT on-board measurements.
#
# Programs (128x64 1-bit framebuffer; 16 points read at run time, one value for
# a gauge):
#
#   line           one line chart
#   line-twice     two line charts, one draw call each
#   bar            one bar chart
#   line-bar-pie   a line, a bar and a pie chart
#   scatter        one scatter chart without axes, grid or connections, built
#                  before the data is filled
#   gauge          one gauge chart with the default zones
#   line-gauge     the charts of line and gauge
#   line-scatter   a line chart with diamond markers and a scatter chart with
#                  triangle points
#   curve          one curve chart with the default interpolation
#   stacked-bar    one stacked bar chart of two layers
#   stacked-line   one stacked line chart of two layers
#   heatmap        one heatmap of 8x2 cells with a two-colour ramp
#   box-plot       one box plot of four groups
#   error-bar      one set of error bars, without a chart below them
#   line-aa        one anti-aliased line chart
#   line-axes      the line chart of `line` with an x and a y LinearAxis, both
#                  with labels
#   legend         a legend of three line entries from StandardLegendBuilder,
#                  drawn by StandardLegendRenderer, without a chart
#   compact-legend a legend of three entries from CompactLegendBuilder: its size
#                  is computed, its symbols are drawn and its labels are drawn
#                  with embedded-graphics' Text in FONT_6X10 (the library has no
#                  renderer for it)
#   dashboard      a line chart and a bar chart in the two panels of a 1x2
#                  SimpleDashboard, one PanelTarget per panel, placed with
#                  get_viewport
#   dashboard-all  the program of dashboard, placed with get_all_viewports
#   box-plot-range the box plot of box-plot with a fixed value_range
#   box-plot-two   the groups of box-plot, drawn from a data set of capacity 4
#                  and from one of capacity 8
#   error-bar-two  the error bars of error-bar, drawn from a data set of
#                  capacity 16 and from one of capacity 32
#   line-grid      the line chart of `line` with a grid from GridSystem::builder(),
#                  16 pixels apart in both directions
#   line-axes-grid the chart of line-axes with the same grid
#   heatmap-two    two heatmaps with a cell border and a background, of 8x2 and
#                  of 4x4 cells
#   line-title     the line chart of `line` with the title "Temperature"
#   scatter-title  the scatter chart of `scatter` with the same title
#   line-axes-clone
#                  the chart of line-axes, given clones of its axes; the axes are
#                  also passed to GridSystem::draw_with_axes
#   grid-axes      the lines of GridSystem::draw_with_axes for an x and a y
#                  LinearAxis, without a chart
#   grid-x-axis    the program of grid-axes with the x axis only
#   gauge-title    the gauge chart of `gauge` with the title "Temperature"
#
# line-title, scatter-title and line-axes-clone are there to catch code of
# switched-off chart options being linked again. grid-x-axis is there to catch
# the code for the direction of a missing axis being linked, for example when
# the tick line function of the grid is forced out of line.
#
# line-axes, line-axes-grid, line-axes-clone, legend and compact-legend draw
# text, so they link the FONT_6X10 bitmap. Their labels or axis limits are read
# at run time too.
#
# The programs that need a library feature (scatter, gauge, stacked-charts,
# heatmap, box-plot, error-bars or anti-aliasing) are built separately, with
# that feature added: enabling it for all programs would change the sizes of the
# others by a few bytes.
#
# Options:
#
#   --toolchain NAME     build with this rustup toolchain, for example 1.88.0
#                        (default: the toolchain active in the repository)
#   --check              fail if a program is larger than its limit in
#                        scripts/flash_size_limits.txt for this rustc (see
#                        below)
#   --max PROGRAM=BYTES  fail if PROGRAM is larger than BYTES on any target or
#                        opt-level. BYTES is compared with the table values
#                        (empty program subtracted). May be repeated.
#   --max PROGRAM:TARGET:OPT=BYTES
#                        the same limit for one target and opt-level only, for
#                        example line:thumbv6m-none-eabi:s=BYTES. Every --max
#                        given is checked; a narrow one does not replace a wider
#                        one.
#   -h, --help           show this help
#
# Without --check and --max the script only reports and exits 0 when everything
# builds.
#
# Limits: a limit belongs to one program, target, opt-level and toolchain. The
# sizes of one program differ several times over between these (a scatter chart
# is a few KB in one build and tens of KB in another), so one limit taken from
# the largest value hides growth in the smaller builds.
#
# --check reads scripts/flash_size_limits.txt, which holds those limits for the
# exact rustc versions it names. It prints every mismatch to stderr, after the
# table, and exits 1 when
#   - a program is larger than its limit (both numbers are printed),
#   - a program has no limit for a target, opt-level and toolchain listed in the
#     file (checked for every listed toolchain, not only the one in use),
#   - the file names a program, target or opt-level that the script does not
#     have, or has a line it cannot read or a second limit for one cell.
# When the file has no limits for the rustc in use, it exits 2 before building.
#
# --check and --max combine: both are checked, all failures of both are printed
# and any one of them makes the script exit 1. A --max never raises or replaces
# a stored limit.
#
# Refreshing the limits after an intended change: run the script without --check
# with each toolchain in the file,
#
#   scripts/flash_size_check.sh
#   scripts/flash_size_check.sh --toolchain 1.88.0
#
# and for each cell that changed on purpose write the new size plus the headroom
# stated in the file, with the size in its "# measured" comment. A new program
# needs a line for every target, opt-level and toolchain. When the stable
# toolchain moves to a new version, --check refuses it until its section is
# replaced: measure every cell with it and change the "toolchain" line to the
# output of `rustc -V`. Run --check with each toolchain afterwards.
#
# Exit status: 0 success, 1 a program is over its limit or --check found another
# mismatch with the limits file, 2 wrong usage, a missing tool, an unreadable
# limits file or one without limits for the rustc in use, a cargo configuration
# with release settings that cannot be overridden or a work directory that
# cannot be set up; a failed build exits with cargo's status.
#
# Each toolchain needs both targets and llvm-size:
#   rustup target add --toolchain NAME thumbv6m-none-eabi thumbv7em-none-eabihf
#   rustup component add --toolchain NAME llvm-tools
# The dependency versions start from the repository's Cargo.lock; crates the
# lock file lacks (cortex-m-rt) come from the registry.

set -euo pipefail

repo_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
limits="$repo_root/scripts/flash_size_limits.txt"
targets=(thumbv6m-none-eabi thumbv7em-none-eabihf)
opts=(s z)
programs=(line line-twice bar line-bar-pie scatter gauge line-gauge line-scatter
    curve stacked-bar stacked-line heatmap box-plot error-bar line-aa
    line-axes legend compact-legend dashboard dashboard-all box-plot-range
    box-plot-two error-bar-two line-grid line-axes-grid heatmap-two line-title
    scatter-title line-axes-clone grid-axes grid-x-axis gauge-title)
# The programs that need a library feature, as FEATURE:PROGRAM.
feature_programs=(stacked-bars:stacked-bar stacked-lines:stacked-line
    heatmap:heatmap box-plot:box-plot error-bars:error-bar anti-aliasing:line-aa
    box-plot:box-plot-range box-plot:box-plot-two error-bars:error-bar-two heatmap:heatmap-two
    scatter:scatter-title gauge:gauge-title)
max_names=()
max_targets=()
max_opts=()
max_bytes=()
check=""

usage_error() {
    echo "error: $*" >&2
    exit 2
}

# contains VALUE LIST...: whether VALUE is one of LIST.
contains() {
    local value="$1" item
    shift
    for item in "$@"; do
        [ "$item" = "$value" ] && return 0
    done
    return 1
}

add_max() {
    local name target opt bytes
    [[ "$1" =~ ^([^:=]*)(:([^:=]+):([^:=]+))?=([0-9]{1,9})$ ]] ||
        usage_error "--max needs PROGRAM=BYTES or PROGRAM:TARGET:OPT=BYTES, got '$1'"
    name="${BASH_REMATCH[1]}"
    target="${BASH_REMATCH[3]}"
    opt="${BASH_REMATCH[4]}"
    bytes="${BASH_REMATCH[5]}"
    contains "$name" "${programs[@]}" ||
        usage_error "unknown program '$name' (programs: ${programs[*]})"
    [ -z "$target" ] || contains "$target" "${targets[@]}" ||
        usage_error "unknown target '$target' (targets: ${targets[*]})"
    [ -z "$opt" ] || contains "$opt" "${opts[@]}" ||
        usage_error "unknown opt-level '$opt' (opt-levels: ${opts[*]})"
    max_names+=("$name")
    max_targets+=("$target")
    max_opts+=("$opt")
    max_bytes+=("$((10#$bytes))")
}

while [ $# -gt 0 ]; do
    case "$1" in
        --toolchain)
            [ -n "${2-}" ] || usage_error "--toolchain needs a value"
            export RUSTUP_TOOLCHAIN="$2"
            shift 2
            ;;
        --toolchain=*)
            [ -n "${1#--toolchain=}" ] || usage_error "--toolchain needs a value"
            export RUSTUP_TOOLCHAIN="${1#--toolchain=}"
            shift
            ;;
        --max)
            [ $# -ge 2 ] || usage_error "--max needs a value"
            add_max "$2"
            shift 2
            ;;
        --max=*)
            add_max "${1#--max=}"
            shift
            ;;
        --check)
            check=1
            shift
            ;;
        -h | --help)
            awk 'NR > 1 { if (!/^#/) exit; sub(/^# ?/, ""); print }' "${BASH_SOURCE[0]}"
            exit 0
            ;;
        *)
            usage_error "unknown argument '$1' (see --help)"
            ;;
    esac
done

# cargo and rustc run from the repository root, so that its toolchain override
# applies and no cargo configuration around the work directory is read.
cd "$repo_root"

# cargo must compile with the rustc that is asked for and reported below and
# link with its default linker, not with a compiler, wrapper or linker named by
# the environment or a cargo configuration.
export RUSTC=rustc RUSTC_WRAPPER=""
unset RUSTC_WORKSPACE_WRAPPER CARGO_BUILD_RUSTC_WORKSPACE_WRAPPER
export CARGO_TARGET_THUMBV6M_NONE_EABI_LINKER=rust-lld \
    CARGO_TARGET_THUMBV7EM_NONE_EABIHF_LINKER=rust-lld
# Nor with unstable features, such as a rebuilt core library (build-std), taken
# from the environment. CARGO_INCREMENTAL would override the profile.
unset RUSTC_BOOTSTRAP "${!CARGO_UNSTABLE_@}"
export CARGO_INCREMENTAL=0

for tool in cargo rustc; do
    command -v "$tool" >/dev/null 2>&1 || usage_error "'$tool' not found on PATH"
done
rustc_version="$(rustc -V)" || usage_error "cannot run rustc (is the toolchain installed?)"

# read_limits: fills `limit` ("RUSTC_VERSION|PROGRAM:TARGET:OPT" to bytes) and
# `limit_versions` from the limits file, and `limit_errors` with its mistakes.
declare -A limit
limit_versions=()
limit_errors=()
read_limits() {
    local line number=0 version="" key bytes rest program target opt where
    while IFS= read -r line || [ -n "$line" ]; do
        number=$((number + 1))
        where="${limits##*/} line $number"
        read -r key bytes rest <<<"${line%%#*}" || true
        [ -n "$key" ] || continue
        if [ "$key" = toolchain ] && [ -n "$bytes" ]; then
            version="$bytes${rest:+ $rest}"
            if contains "$version" "${limit_versions[@]}"; then
                limit_errors+=("$where: toolchain $version is listed twice")
            else
                limit_versions+=("$version")
            fi
            continue
        fi
        if [ -n "$rest" ] || ! [[ "$key" =~ ^([^:]+):([^:]+):([^:]+)$ && "$bytes" =~ ^[0-9]{1,9}$ ]]; then
            limit_errors+=("$where is not \"PROGRAM:TARGET:OPT BYTES\" or \"toolchain RUSTC_VERSION\"")
            continue
        fi
        IFS=: read -r program target opt <<<"$key"
        contains "$program" "${programs[@]}" ||
            limit_errors+=("$where: unknown program '$program'")
        contains "$target" "${targets[@]}" ||
            limit_errors+=("$where: unknown target '$target'")
        contains "$opt" "${opts[@]}" ||
            limit_errors+=("$where: unknown opt-level '$opt'")
        if [ -z "$version" ]; then
            limit_errors+=("$where: a limit before the first \"toolchain\" line")
        elif [ -n "${limit["$version|$key"]-}" ]; then
            limit_errors+=("$where: $key has more than one limit for $version")
        else
            limit["$version|$key"]=$((10#$bytes))
        fi
    done <"$limits"
}

# Checked before the build, which takes a while.
if [ -n "$check" ]; then
    [ -f "$limits" ] && [ -r "$limits" ] || usage_error "--check cannot read $limits"
    read_limits
    if ! contains "$rustc_version" "${limit_versions[@]}"; then
        # The mistakes of the file may be the reason, so they are shown too.
        for message in "${limit_errors[@]}"; do
            echo "FAIL: $message" >&2
        done
        listed="$(printf '%s, ' "${limit_versions[@]}")"
        usage_error "--check has no limits for $rustc_version in $limits (it has: ${listed%, })"
    fi
fi

size_tool=""
for cand in "$(rustc --print sysroot)"/lib/rustlib/*/bin/llvm-size; do
    if [ -x "$cand" ]; then size_tool="$cand"; break; fi
done
[ -n "$size_tool" ] || usage_error "llvm-size not found: rustup component add llvm-tools (for $rustc_version)"

for target in "${targets[@]}"; do
    libdir="$(rustc --print target-libdir --target "$target")"
    [ -d "$libdir" ] || usage_error "target $target not installed: rustup target add $target (for $rustc_version)"
done

# Some settings in a cargo configuration file cannot be overridden (see the
# exports before the build), so refuse to measure with them: per-package profile
# tables and, on a toolchain that accepts unstable features, rustflags,
# trim-paths and build-std. Listing the merged configuration is unstable in
# cargo; RUSTC_BOOTSTRAP allows it for this one call.
config="$(RUSTC_BOOTSTRAP=1 cargo -Z unstable-options config get)" ||
    usage_error "cannot read the cargo configuration"
# Set only when needed: an empty value alone already shifts a few bytes.
if grep -q '^build\.rustc-workspace-wrapper ' <<<"$config"; then
    export RUSTC_WORKSPACE_WRAPPER=""
fi
refused='^profile\.release\.package\.'
case "$rustc_version" in
    *-nightly* | *-dev*) refused+='|^profile\.release\.(rustflags|trim-paths)|^unstable\.build-std' ;;
esac
overrides="$(grep -E "$refused" <<<"$config" || true)"
[ -z "$overrides" ] ||
    usage_error "a cargo configuration file has release settings that would change the sizes, remove: $overrides"

# A failed preparation step must not exit 1, which means "over a limit".
[ -f "$repo_root/Cargo.lock" ] || usage_error "no Cargo.lock in $repo_root (run: cargo generate-lockfile)"
base="${TMPDIR:-target}"
mkdir -p "$base" || usage_error "cannot create $base"
base="$(cd "$base" && pwd)" || usage_error "cannot enter $base"
work="$(mktemp -d "$base/flash-size-check.XXXXXX")" || usage_error "cannot create a directory in $base"
trap 'rm -rf "$work"' EXIT
trap 'exit 130' INT
trap 'exit 143' TERM

mkdir -p "$work/src/bin" || usage_error "cannot create $work/src/bin"
cp "$repo_root/Cargo.lock" "$work/Cargo.lock" || usage_error "cannot copy $repo_root/Cargo.lock"

# A TOML basic string, so that quotes and backslashes may appear in the path.
repo_toml="${repo_root//\\/\\\\}"
repo_toml="${repo_toml//\"/\\\"}"

cat >"$work/Cargo.toml" <<EOF
[package]
name = "flash-size-check"
version = "0.0.0"
edition = "2021"
rust-version = "1.88"
resolver = "3"
publish = false

[dependencies]
embedded-charts = { path = "$repo_toml", default-features = false, features = ["no_std", "basic-charts"] }
embedded-graphics = { version = "0.8", default-features = false }
cortex-m-rt = "0.7"

# Skipped by a build without their feature; see the later builds below.
[[bin]]
name = "scatter"
path = "src/bin/scatter.rs"
required-features = ["embedded-charts/scatter"]

[[bin]]
name = "gauge"
path = "src/bin/gauge.rs"
required-features = ["embedded-charts/gauge"]

[[bin]]
name = "line-gauge"
path = "src/bin/line-gauge.rs"
required-features = ["embedded-charts/gauge"]

[[bin]]
name = "line-scatter"
path = "src/bin/line-scatter.rs"
required-features = ["embedded-charts/scatter"]

$(for pair in "${feature_programs[@]}"; do
    printf '[[bin]]\nname = "%s"\npath = "src/bin/%s.rs"\n' "${pair#*:}" "${pair#*:}"
    printf 'required-features = ["embedded-charts/%s"]\n\n' "${pair%:*}"
done)

[workspace]

[profile.release]
panic = "abort"
lto = true
codegen-units = 1
incremental = false
debug = false
strip = false
EOF

cat >"$work/build.rs" <<'EOF'
fn main() {
    let dir = std::env::var("CARGO_MANIFEST_DIR").unwrap();
    println!("cargo:rustc-link-search={dir}");
    println!("cargo:rustc-link-arg-bins=-Tlink.x");
}
EOF

cat >"$work/memory.x" <<'EOF'
MEMORY
{
  FLASH : ORIGIN = 0x00000000, LENGTH = 1M
  RAM : ORIGIN = 0x20000000, LENGTH = 256K
}
EOF

cat >"$work/src/bin/empty.rs" <<'EOF'
#![no_std]
#![no_main]

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    loop {}
}

#[cortex_m_rt::entry]
fn main() -> ! {
    loop {}
}
EOF

# Shared by the chart programs. The values pass through black_box before they
# are pushed; the series itself must not, at a draw call or elsewhere, because
# that changes what is linked.
cat >"$work/src/common.rs" <<'EOF'
use core::{convert::Infallible, hint::black_box};
use embedded_charts::prelude::*;
use embedded_graphics::{pixelcolor::BinaryColor, prelude::*, primitives::Rectangle};

pub struct Fb(pub [u8; 1024]);

impl OriginDimensions for Fb {
    fn size(&self) -> Size {
        Size::new(128, 64)
    }
}

impl DrawTarget for Fb {
    type Color = BinaryColor;
    type Error = Infallible;

    fn draw_iter<I>(&mut self, pixels: I) -> Result<(), Infallible>
    where
        I: IntoIterator<Item = Pixel<BinaryColor>>,
    {
        for Pixel(p, c) in pixels {
            if (0..128).contains(&p.x) && (0..64).contains(&p.y) {
                let mask = 1u8 << (p.y & 7);
                if let Some(byte) = self.0.get_mut(p.x as usize + (p.y as usize / 8) * 128) {
                    if c.is_on() {
                        *byte |= mask;
                    } else {
                        *byte &= !mask;
                    }
                }
            }
        }
        Ok(())
    }
}

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    loop {}
}

// Not every program draws a chart of this series.
#[allow(dead_code)]
#[inline(always)]
pub fn data() -> StaticDataSeries<Point2D, 256> {
    let values: [f32; 16] = black_box([
        1., 5., 3., 8., 2., 9., 4., 7., 1., 6., 3., 8., 5., 2., 7., 4.,
    ]);
    let mut data = StaticDataSeries::new();
    for (i, y) in values.iter().enumerate() {
        let _ = data.push(Point2D::new(i as f32, *y));
    }
    data
}

#[inline(always)]
pub fn viewport() -> Rectangle {
    black_box(Rectangle::new(Point::zero(), Size::new(128, 64)))
}
EOF

# program NAME: writes src/bin/NAME.rs; stdin is the body of `main` after the
# framebuffer, data and chart configuration are set up.
program() {
    {
        cat <<'EOF'
#![no_std]
#![no_main]

#[path = "../common.rs"]
mod common;

use core::hint::black_box;
use embedded_charts::prelude::*;
use embedded_graphics::pixelcolor::BinaryColor;

#[cortex_m_rt::entry]
fn main() -> ! {
    let mut fb = common::Fb([0; 1024]);
    let config: ChartConfig<BinaryColor> = ChartConfig::default();
    // Read after the charts are built, as in a real program.
EOF
        cat
        cat <<'EOF'
    black_box(&mut fb);
    loop {}
}
EOF
    } >"$work/src/bin/$1.rs"
}

program line <<'EOF'
    let Ok(line) = LineChart::<BinaryColor>::builder()
        .line_color(BinaryColor::On)
        .line_width(1)
        .build()
    else {
        loop {}
    };
    let data = common::data();
    let _ = black_box(line.draw(&data, &config, common::viewport(), &mut fb));
EOF

program line-twice <<'EOF'
    let Ok(first) = LineChart::<BinaryColor>::builder()
        .line_color(BinaryColor::On)
        .line_width(1)
        .build()
    else {
        loop {}
    };
    let Ok(second) = LineChart::<BinaryColor>::builder()
        .line_color(BinaryColor::On)
        .line_width(2)
        .build()
    else {
        loop {}
    };
    let data = common::data();
    let _ = black_box(first.draw(&data, &config, common::viewport(), &mut fb));
    let _ = black_box(second.draw(&data, &config, common::viewport(), &mut fb));
EOF

program bar <<'EOF'
    let Ok(bar) = BarChart::<BinaryColor>::builder()
        .colors(&[BinaryColor::On])
        .build()
    else {
        loop {}
    };
    let data = common::data();
    let _ = black_box(bar.draw(&data, &config, common::viewport(), &mut fb));
EOF

program line-bar-pie <<'EOF'
    let Ok(line) = LineChart::<BinaryColor>::builder()
        .line_color(BinaryColor::On)
        .line_width(1)
        .build()
    else {
        loop {}
    };
    let Ok(bar) = BarChart::<BinaryColor>::builder()
        .colors(&[BinaryColor::On])
        .build()
    else {
        loop {}
    };
    let Ok(pie) = PieChart::<BinaryColor>::builder()
        .colors(&[BinaryColor::On, BinaryColor::Off])
        .radius(30)
        .build()
    else {
        loop {}
    };
    let data = common::data();
    let _ = black_box(line.draw(&data, &config, common::viewport(), &mut fb));
    let _ = black_box(bar.draw(&data, &config, common::viewport(), &mut fb));
    let _ = black_box(pie.draw(&data, &config, common::viewport(), &mut fb));
EOF

program scatter <<'EOF'
    let Ok(scatter) = ScatterChart::<BinaryColor>::builder()
        .point_color(BinaryColor::On)
        .build()
    else {
        loop {}
    };
    let data = common::data();
    let _ = black_box(scatter.draw(&data, &config, common::viewport(), &mut fb));
EOF

program gauge <<'EOF'
    let Ok(gauge) = GaugeChart::<BinaryColor>::builder().radius(30).build() else {
        loop {}
    };
    // A gauge takes a series of one value.
    let mut value: StaticDataSeries<Point2D, 1> = StaticDataSeries::new();
    let _ = value.push(Point2D::new(0.0, black_box(75.0)));
    let _ = black_box(gauge.draw(&value, &config, common::viewport(), &mut fb));
EOF

program line-gauge <<'EOF'
    let Ok(line) = LineChart::<BinaryColor>::builder()
        .line_color(BinaryColor::On)
        .line_width(1)
        .build()
    else {
        loop {}
    };
    let Ok(gauge) = GaugeChart::<BinaryColor>::builder().radius(30).build() else {
        loop {}
    };
    let data = common::data();
    // A gauge takes a series of one value.
    let mut value: StaticDataSeries<Point2D, 1> = StaticDataSeries::new();
    let _ = value.push(Point2D::new(0.0, black_box(75.0)));
    let _ = black_box(line.draw(&data, &config, common::viewport(), &mut fb));
    let _ = black_box(gauge.draw(&value, &config, common::viewport(), &mut fb));
EOF

program line-scatter <<'EOF'
    let Ok(line) = LineChart::<BinaryColor>::builder()
        .line_color(BinaryColor::On)
        .line_width(1)
        .with_markers(MarkerStyle {
            shape: MarkerShape::Diamond,
            size: 5,
            color: BinaryColor::On,
            visible: true,
        })
        .build()
    else {
        loop {}
    };
    let Ok(scatter) = ScatterChart::<BinaryColor>::builder()
        .point_color(BinaryColor::On)
        .point_shape(PointShape::Triangle)
        .build()
    else {
        loop {}
    };
    let data = common::data();
    let _ = black_box(line.draw(&data, &config, common::viewport(), &mut fb));
    let _ = black_box(scatter.draw(&data, &config, common::viewport(), &mut fb));
EOF

program curve <<'EOF'
    let Ok(curve) = CurveChart::<BinaryColor>::builder()
        .line_color(BinaryColor::On)
        .line_width(1)
        .build()
    else {
        loop {}
    };
    let data = common::data();
    let _ = black_box(curve.draw(&data, &config, common::viewport(), &mut fb));
EOF

# The layer colours of a stacked chart are Rgb565; both of these are "on" in the
# framebuffer.
program stacked-bar <<'EOF'
    use embedded_graphics::pixelcolor::Rgb565;
    let Ok(stacked) = AnimatedStackedBarChart::<BinaryColor>::builder().build() else {
        loop {}
    };
    let mut layers: StackedData<Point2D, 256> = StackedData::new();
    let _ = layers.add_layer(common::data(), "a", Rgb565::WHITE);
    let _ = layers.add_layer(common::data(), "b", Rgb565::YELLOW);
    let _ = black_box(stacked.draw(&layers, &config, common::viewport(), &mut fb));
EOF

program stacked-line <<'EOF'
    use embedded_graphics::pixelcolor::Rgb565;
    let Ok(stacked) = AnimatedStackedLineChart::<BinaryColor>::builder()
        .line_width(1)
        .build()
    else {
        loop {}
    };
    let mut layers: StackedData<Point2D, 256> = StackedData::new();
    let _ = layers.add_layer(common::data(), "a", Rgb565::WHITE);
    let _ = layers.add_layer(common::data(), "b", Rgb565::YELLOW);
    let _ = black_box(stacked.draw(&layers, &config, common::viewport(), &mut fb));
EOF

program heatmap <<'EOF'
    let _ = &config; // Its draw call takes no configuration.
    let Ok(ramp) = ColorRamp::<BinaryColor, 2>::from_colors(&[BinaryColor::Off, BinaryColor::On])
    else {
        loop {}
    };
    let Ok(heatmap) = HeatmapChart::<BinaryColor, 2>::builder().ramp(ramp).build() else {
        loop {}
    };
    let mut cells: HeatmapData<8, 2> = HeatmapData::new();
    for (i, p) in common::data().as_slice().iter().enumerate() {
        let _ = cells.set(i % 8, i / 8, p.y);
    }
    let _ = black_box(heatmap.draw(&cells, common::viewport(), &mut fb));
EOF

program box-plot <<'EOF'
    let _ = &config; // Its draw call takes no configuration.
    let Ok(boxes) = BoxPlotChart::<BinaryColor>::builder()
        .box_color(BinaryColor::On)
        .median_color(BinaryColor::Off)
        .whisker_color(BinaryColor::On)
        .build()
    else {
        loop {}
    };
    let mut groups: BoxPlotData<4> = BoxPlotData::new();
    for chunk in common::data().as_slice().chunks_exact(4) {
        let mut samples = [0.0; 4];
        for (sample, p) in samples.iter_mut().zip(chunk) {
            *sample = p.y;
        }
        if let Ok(stats) = BoxPlotStats::from_samples(&mut samples) {
            let _ = groups.push(stats);
        }
    }
    let _ = black_box(boxes.draw(&groups, common::viewport(), &mut fb));
EOF

program error-bar <<'EOF'
    let _ = &config; // Its draw call takes no configuration.
    let bars = ErrorBarRenderer::<BinaryColor>::builder()
        .color(BinaryColor::On)
        .build();
    let mut points: ErrorBarData<16> = ErrorBarData::new();
    for p in common::data().as_slice() {
        let _ = points.push(ErrorPoint::new(*p, ErrorValue::symmetric(1.0)));
    }
    let _ = black_box(bars.draw(&points, common::viewport(), &mut fb));
EOF

program line-aa <<'EOF'
    let Ok(line) = LineChart::<BinaryColor>::builder()
        .line_color(BinaryColor::On)
        .line_width(1)
        .anti_alias(BinaryColor::Off)
        .build()
    else {
        loop {}
    };
    let data = common::data();
    let _ = black_box(line.draw(&data, &config, common::viewport(), &mut fb));
EOF

program line-axes <<'EOF'
    use embedded_charts::axes::{AxisOrientation, AxisPosition, LinearAxis};
    let x_axis = LinearAxis::new(
        0.0,
        black_box(15.0),
        AxisOrientation::Horizontal,
        AxisPosition::Bottom,
    );
    let y_axis = LinearAxis::new(
        0.0,
        black_box(10.0),
        AxisOrientation::Vertical,
        AxisPosition::Left,
    );
    let Ok(line) = LineChart::<BinaryColor>::builder()
        .line_color(BinaryColor::On)
        .line_width(1)
        .with_x_axis(x_axis)
        .with_y_axis(y_axis)
        .build()
    else {
        loop {}
    };
    let data = common::data();
    let _ = black_box(line.draw(&data, &config, common::viewport(), &mut fb));
EOF

program legend <<'EOF'
    use embedded_charts::error::ChartResult;
    use embedded_charts::legend::{
        LegendBuilder, LegendRenderer, StandardLegendBuilder, StandardLegendRenderer,
    };
    let _ = &config; // Its draw call takes no configuration.
    let build = || -> ChartResult<_> {
        StandardLegendBuilder::<BinaryColor>::new()
            .add_line_entry(black_box("one"), BinaryColor::On)?
            .add_line_entry(black_box("two"), BinaryColor::On)?
            .add_line_entry(black_box("three"), BinaryColor::On)?
            .build()
    };
    let Ok(legend) = build() else {
        loop {}
    };
    let renderer = StandardLegendRenderer::new();
    let _ = black_box(renderer.render(&legend, common::viewport(), &mut fb));
EOF

program compact-legend <<'EOF'
    use embedded_charts::error::ChartResult;
    use embedded_charts::legend::{
        CompactLegendBuilder, Legend, LegendBuilder, LegendEntry, SymbolStyle,
    };
    use embedded_graphics::{
        mono_font::{ascii::FONT_6X10, MonoTextStyle},
        prelude::*,
        primitives::Rectangle,
        text::{Baseline, Text},
    };
    let _ = &config; // A legend takes no chart configuration.
    let build = || -> ChartResult<_> {
        CompactLegendBuilder::<BinaryColor>::new()
            .add_simple_entry(black_box("one"), BinaryColor::On)?
            .add_simple_entry(black_box("two"), BinaryColor::On)?
            .add_simple_entry(black_box("three"), BinaryColor::On)?
            .build()
    };
    let Ok(legend) = build() else {
        loop {}
    };
    // One row per entry: a square symbol, then the label.
    let size = legend.calculate_size();
    let side = size.height / 3;
    let text = MonoTextStyle::new(&FONT_6X10, BinaryColor::On);
    let mut at = common::viewport().top_left;
    for entry in legend.entries() {
        let symbol = Rectangle::new(at, Size::new(side.min(size.width), side));
        let _ = black_box(entry.render_symbol(symbol, &SymbolStyle::default(), &mut fb));
        let label = at + Point::new(side as i32 + 2, 0);
        let _ = black_box(
            Text::with_baseline(entry.label(), label, text, Baseline::Top).draw(&mut fb),
        );
        at.y += side as i32;
    }
EOF

program dashboard <<'EOF'
    use embedded_charts::dashboard::{GridPosition, PanelTarget, SimpleDashboard};
    let Ok(line) = LineChart::<BinaryColor>::builder()
        .line_color(BinaryColor::On)
        .line_width(1)
        .build()
    else {
        loop {}
    };
    let Ok(bar) = BarChart::<BinaryColor>::builder()
        .colors(&[BinaryColor::On])
        .build()
    else {
        loop {}
    };
    let data = common::data();
    let dashboard = SimpleDashboard::new(1, 2, 4);
    let left = dashboard.get_viewport(GridPosition::new(0, 0), common::viewport());
    let right = dashboard.get_viewport(GridPosition::new(0, 1), common::viewport());
    let mut panel = PanelTarget::new(&mut fb);
    let _ = black_box(line.draw(&data, &config, left, &mut panel));
    let _ = black_box(panel.finish());
    let mut panel = PanelTarget::new(&mut fb);
    let _ = black_box(bar.draw(&data, &config, right, &mut panel));
    let _ = black_box(panel.finish());
EOF

program dashboard-all <<'EOF'
    use embedded_charts::dashboard::{PanelTarget, SimpleDashboard};
    let Ok(line) = LineChart::<BinaryColor>::builder()
        .line_color(BinaryColor::On)
        .line_width(1)
        .build()
    else {
        loop {}
    };
    let Ok(bar) = BarChart::<BinaryColor>::builder()
        .colors(&[BinaryColor::On])
        .build()
    else {
        loop {}
    };
    let data = common::data();
    let dashboard = SimpleDashboard::new(1, 2, 4);
    let Ok(viewports) = dashboard.get_all_viewports::<2>(common::viewport(), 2) else {
        loop {}
    };
    let &[left, right] = viewports.as_slice() else {
        loop {}
    };
    let mut panel = PanelTarget::new(&mut fb);
    let _ = black_box(line.draw(&data, &config, left, &mut panel));
    let _ = black_box(panel.finish());
    let mut panel = PanelTarget::new(&mut fb);
    let _ = black_box(bar.draw(&data, &config, right, &mut panel));
    let _ = black_box(panel.finish());
EOF

program box-plot-range <<'EOF'
    let _ = &config; // Its draw call takes no configuration.
    let Ok(boxes) = BoxPlotChart::<BinaryColor>::builder()
        .box_color(BinaryColor::On)
        .median_color(BinaryColor::Off)
        .whisker_color(BinaryColor::On)
        .value_range(2.0, 7.0)
        .build()
    else {
        loop {}
    };
    let mut groups: BoxPlotData<4> = BoxPlotData::new();
    for chunk in common::data().as_slice().chunks_exact(4) {
        let mut samples = [0.0; 4];
        for (sample, p) in samples.iter_mut().zip(chunk) {
            *sample = p.y;
        }
        if let Ok(stats) = BoxPlotStats::from_samples(&mut samples) {
            let _ = groups.push(stats);
        }
    }
    let _ = black_box(boxes.draw(&groups, common::viewport(), &mut fb));
EOF

program box-plot-two <<'EOF'
    let _ = &config; // Its draw call takes no configuration.
    let Ok(boxes) = BoxPlotChart::<BinaryColor>::builder()
        .box_color(BinaryColor::On)
        .median_color(BinaryColor::Off)
        .whisker_color(BinaryColor::On)
        .build()
    else {
        loop {}
    };
    let mut groups: BoxPlotData<4> = BoxPlotData::new();
    let mut more: BoxPlotData<8> = BoxPlotData::new();
    for chunk in common::data().as_slice().chunks_exact(4) {
        let mut samples = [0.0; 4];
        for (sample, p) in samples.iter_mut().zip(chunk) {
            *sample = p.y;
        }
        if let Ok(stats) = BoxPlotStats::from_samples(&mut samples) {
            let _ = groups.push(stats);
            let _ = more.push(stats);
        }
    }
    let _ = black_box(boxes.draw(&groups, common::viewport(), &mut fb));
    let _ = black_box(boxes.draw(&more, common::viewport(), &mut fb));
EOF

program error-bar-two <<'EOF'
    let _ = &config; // Its draw call takes no configuration.
    let bars = ErrorBarRenderer::<BinaryColor>::builder()
        .color(BinaryColor::On)
        .build();
    let mut points: ErrorBarData<16> = ErrorBarData::new();
    let mut more: ErrorBarData<32> = ErrorBarData::new();
    for p in common::data().as_slice() {
        let point = ErrorPoint::new(*p, ErrorValue::symmetric(1.0));
        let _ = points.push(point);
        let _ = more.push(point);
    }
    let _ = black_box(bars.draw(&points, common::viewport(), &mut fb));
    let _ = black_box(bars.draw(&more, common::viewport(), &mut fb));
EOF

program line-grid <<'EOF'
    use embedded_charts::grid::{GridSpacing, GridSystem};
    let grid = GridSystem::builder()
        .horizontal_linear(GridSpacing::Pixels(16))
        .vertical_linear(GridSpacing::Pixels(16))
        .build();
    let Ok(line) = LineChart::<BinaryColor>::builder()
        .line_color(BinaryColor::On)
        .line_width(1)
        .with_grid(grid)
        .build()
    else {
        loop {}
    };
    let data = common::data();
    let _ = black_box(line.draw(&data, &config, common::viewport(), &mut fb));
EOF

program line-axes-grid <<'EOF'
    use embedded_charts::grid::{GridSpacing, GridSystem};
    use embedded_charts::axes::{AxisOrientation, AxisPosition, LinearAxis};
    let x_axis = LinearAxis::new(
        0.0,
        black_box(15.0),
        AxisOrientation::Horizontal,
        AxisPosition::Bottom,
    );
    let y_axis = LinearAxis::new(
        0.0,
        black_box(10.0),
        AxisOrientation::Vertical,
        AxisPosition::Left,
    );
    let grid = GridSystem::builder()
        .horizontal_linear(GridSpacing::Pixels(16))
        .vertical_linear(GridSpacing::Pixels(16))
        .build();
    let Ok(line) = LineChart::<BinaryColor>::builder()
        .line_color(BinaryColor::On)
        .line_width(1)
        .with_x_axis(x_axis)
        .with_y_axis(y_axis)
        .with_grid(grid)
        .build()
    else {
        loop {}
    };
    let data = common::data();
    let _ = black_box(line.draw(&data, &config, common::viewport(), &mut fb));
EOF

program heatmap-two <<'EOF'
    let _ = &config; // Its draw call takes no configuration.
    let Ok(ramp) = ColorRamp::<BinaryColor, 2>::from_colors(&[BinaryColor::Off, BinaryColor::On])
    else {
        loop {}
    };
    let Ok(heatmap) = HeatmapChart::<BinaryColor, 2>::builder()
        .ramp(ramp)
        .cell_border(BinaryColor::On, 1)
        .background(BinaryColor::Off)
        .build()
    else {
        loop {}
    };
    let mut wide: HeatmapData<8, 2> = HeatmapData::new();
    let mut square: HeatmapData<4, 4> = HeatmapData::new();
    for (i, p) in common::data().as_slice().iter().enumerate() {
        let _ = wide.set(i % 8, i / 8, p.y);
        let _ = square.set(i % 4, i / 4, p.y);
    }
    let _ = black_box(heatmap.draw(&wide, common::viewport(), &mut fb));
    let _ = black_box(heatmap.draw(&square, common::viewport(), &mut fb));
EOF

program line-title <<'EOF'
    let Ok(line) = LineChart::<BinaryColor>::builder()
        .line_color(BinaryColor::On)
        .line_width(1)
        .with_title("Temperature")
        .build()
    else {
        loop {}
    };
    let data = common::data();
    let _ = black_box(line.draw(&data, &config, common::viewport(), &mut fb));
EOF

program scatter-title <<'EOF'
    let Ok(scatter) = ScatterChart::<BinaryColor>::builder()
        .point_color(BinaryColor::On)
        .with_title("Temperature")
        .build()
    else {
        loop {}
    };
    let data = common::data();
    let _ = black_box(scatter.draw(&data, &config, common::viewport(), &mut fb));
EOF

program line-axes-clone <<'EOF'
    use embedded_charts::grid::GridSystem;
    use embedded_charts::axes::{AxisOrientation, AxisPosition, LinearAxis};
    let x_axis = LinearAxis::new(
        0.0,
        black_box(15.0),
        AxisOrientation::Horizontal,
        AxisPosition::Bottom,
    );
    let y_axis = LinearAxis::new(
        0.0,
        black_box(10.0),
        AxisOrientation::Vertical,
        AxisPosition::Left,
    );
    let Ok(line) = LineChart::<BinaryColor>::builder()
        .line_color(BinaryColor::On)
        .line_width(1)
        .with_x_axis(x_axis.clone())
        .with_y_axis(y_axis.clone())
        .build()
    else {
        loop {}
    };
    let data = common::data();
    let _ = black_box(GridSystem::<BinaryColor>::new().draw_with_axes(
        common::viewport(),
        Some(&x_axis),
        Some(&y_axis),
        &mut fb,
    ));
    let _ = black_box(line.draw(&data, &config, common::viewport(), &mut fb));
EOF

program grid-axes <<'EOF'
    use embedded_charts::axes::{AxisOrientation, AxisPosition, LinearAxis};
    use embedded_charts::grid::GridSystem;
    let _ = &config; // Its draw call takes no configuration.
    let x_axis = LinearAxis::new(
        0.0,
        black_box(15.0),
        AxisOrientation::Horizontal,
        AxisPosition::Bottom,
    );
    let y_axis = LinearAxis::new(
        0.0,
        black_box(10.0),
        AxisOrientation::Vertical,
        AxisPosition::Left,
    );
    let _ = black_box(GridSystem::<BinaryColor>::new().draw_with_axes(
        common::viewport(),
        Some(&x_axis),
        Some(&y_axis),
        &mut fb,
    ));
EOF

program grid-x-axis <<'EOF'
    use embedded_charts::axes::{AxisOrientation, AxisPosition, LinearAxis};
    use embedded_charts::grid::GridSystem;
    let _ = &config; // Its draw call takes no configuration.
    let x_axis = LinearAxis::new(
        0.0,
        black_box(15.0),
        AxisOrientation::Horizontal,
        AxisPosition::Bottom,
    );
    let _ = black_box(GridSystem::<BinaryColor>::new().draw_with_axes(
        common::viewport(),
        Some(&x_axis),
        None::<&LinearAxis<f32, BinaryColor>>,
        &mut fb,
    ));
EOF

program gauge-title <<'EOF'
    let Ok(gauge) = GaugeChart::<BinaryColor>::builder()
        .radius(30)
        .with_title("Temperature")
        .build()
    else {
        loop {}
    };
    // A gauge takes a series of one value.
    let mut value: StaticDataSeries<Point2D, 1> = StaticDataSeries::new();
    let _ = value.push(Point2D::new(0.0, black_box(75.0)));
    let _ = black_box(gauge.draw(&value, &config, common::viewport(), &mut fb));
EOF

# Flags and profile overrides from the environment would change the sizes; an
# inline threshold in particular hides what this script is meant to show. An
# empty CARGO_ENCODED_RUSTFLAGS also overrides rustflags from cargo config.
unset RUSTFLAGS CARGO_BUILD_RUSTFLAGS "${!CARGO_PROFILE_@}"
export CARGO_ENCODED_RUSTFLAGS=""
# Environment variables override a [profile.release] in a cargo configuration
# file (in the repository, above it or in CARGO_HOME).
export CARGO_PROFILE_RELEASE_LTO=true CARGO_PROFILE_RELEASE_CODEGEN_UNITS=1 \
    CARGO_PROFILE_RELEASE_PANIC=abort CARGO_PROFILE_RELEASE_DEBUG=false \
    CARGO_PROFILE_RELEASE_STRIP=false CARGO_PROFILE_RELEASE_INCREMENTAL=false \
    CARGO_PROFILE_RELEASE_DEBUG_ASSERTIONS=false \
    CARGO_PROFILE_RELEASE_OVERFLOW_CHECKS=false

# .text + .rodata + .data (the initial values are stored in flash) of an ELF.
flash_size() {
    "$size_tool" -A "$1" |
        awk '$1 == ".text" { text = $2 } $1 == ".rodata" { ro = $2 }
             $1 == ".data" { data = $2 }
             END { if (!text) exit 1; print text + ro + data }'
}

declare -A size
for target in "${targets[@]}"; do
    for opt in "${opts[@]}"; do
        echo "building for $target at opt-level $opt..." >&2
        CARGO_PROFILE_RELEASE_OPT_LEVEL="$opt" CARGO_TARGET_DIR="$work/target" \
            cargo build --quiet --release --manifest-path "$work/Cargo.toml" --target "$target" >&2
        CARGO_PROFILE_RELEASE_OPT_LEVEL="$opt" CARGO_TARGET_DIR="$work/target" \
            cargo build --quiet --release --manifest-path "$work/Cargo.toml" --target "$target" \
            --features embedded-charts/scatter --bin scatter --bin line-scatter >&2
        CARGO_PROFILE_RELEASE_OPT_LEVEL="$opt" CARGO_TARGET_DIR="$work/target" \
            cargo build --quiet --release --manifest-path "$work/Cargo.toml" --target "$target" \
            --features embedded-charts/gauge --bin gauge --bin line-gauge >&2
        for pair in "${feature_programs[@]}"; do
            CARGO_PROFILE_RELEASE_OPT_LEVEL="$opt" CARGO_TARGET_DIR="$work/target" \
                cargo build --quiet --release --manifest-path "$work/Cargo.toml" --target "$target" \
                --features "embedded-charts/${pair%:*}" --bin "${pair#*:}" >&2
        done
        out="$work/target/$target/release"
        empty="$(flash_size "$out/empty")" || usage_error "no .text in $out/empty"
        for p in "${programs[@]}"; do
            flash="$(flash_size "$out/$p")" || usage_error "no .text in $out/$p"
            size["$p $target $opt"]=$((flash - empty))
        done
        size["empty $target $opt"]=$empty
    done
done

header="| program |"
rule="|---|"
for target in "${targets[@]}"; do
    for opt in "${opts[@]}"; do
        header+=" $target $opt |"
        rule+="---:|"
    done
done
echo "$header"
echo "$rule"
for p in "${programs[@]}" empty; do
    label="$p"
    [ "$p" = empty ] && label="empty (subtracted)"
    row="| $label |"
    for target in "${targets[@]}"; do
        for opt in "${opts[@]}"; do
            row+=" ${size["$p $target $opt"]} |"
        done
    done
    echo "$row"
done
echo
echo "Flash (.text + .rodata + .data) in bytes, built with $rustc_version. Link-time sizes, not on-board measurements."

status=0
for i in "${!max_names[@]}"; do
    p="${max_names[$i]}"
    for target in "${targets[@]}"; do
        [ -z "${max_targets[$i]}" ] || [ "${max_targets[$i]}" = "$target" ] || continue
        for opt in "${opts[@]}"; do
            [ -z "${max_opts[$i]}" ] || [ "${max_opts[$i]}" = "$opt" ] || continue
            if [ "${size["$p $target $opt"]}" -gt "${max_bytes[$i]}" ]; then
                echo "FAIL: $p is ${size["$p $target $opt"]} bytes on $target at opt-level $opt, limit ${max_bytes[$i]}" >&2
                status=1
            fi
        done
    done
done
if [ -n "$check" ]; then
    for message in "${limit_errors[@]}"; do
        echo "FAIL: $message" >&2
        status=1
    done
    for version in "${limit_versions[@]}"; do
        for p in "${programs[@]}"; do
            for target in "${targets[@]}"; do
                for opt in "${opts[@]}"; do
                    bytes="${limit["$version|$p:$target:$opt"]-}"
                    if [ -z "$bytes" ]; then
                        echo "FAIL: $p has no limit on $target at opt-level $opt for $version" >&2
                        status=1
                    elif [ "$version" = "$rustc_version" ] && [ "${size["$p $target $opt"]}" -gt "$bytes" ]; then
                        echo "FAIL: $p is ${size["$p $target $opt"]} bytes on $target at opt-level $opt, limit $bytes (${limits##*/})" >&2
                        status=1
                    fi
                done
            done
        done
    done
fi
exit "$status"
