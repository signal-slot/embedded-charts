#!/bin/bash
# Flash size of small chart programs, with optional limits.
#
# Usage: scripts/flash_size_check.sh [--toolchain NAME] [--max PROGRAM=BYTES]...
#
# Generates the programs below in a temporary directory under ${TMPDIR:-target}
# and builds each for thumbv6m-none-eabi and thumbv7em-none-eabihf at opt-level
# "s" and "z" (LTO, one codegen unit, panic abort, features no_std and
# basic-charts, no inline-threshold or other rustc flags). It prints a table of
# .text + .rodata in bytes, with the size of an empty program built the same way
# subtracted. The numbers are link-time sizes only, NOT on-board measurements.
#
# Programs (128x64 1-bit framebuffer, 16 points read at run time):
#
#   line           one line chart
#   line-twice     two line charts, one draw call each
#   bar            one bar chart
#   line-bar-pie   a line, a bar and a pie chart
#
# Options:
#
#   --toolchain NAME     build with this rustup toolchain, for example 1.88.0
#                        (default: the toolchain active in the repository)
#   --max PROGRAM=BYTES  fail if PROGRAM is larger than BYTES on any target or
#                        opt-level. BYTES is compared with the table values
#                        (empty program subtracted). May be repeated.
#   -h, --help           show this help
#
# Without --max the script only reports and exits 0 when everything builds.
#
# Setting limits: run the script without --max with each toolchain you care
# about, take the largest value of each program's row over all tables, add some
# headroom for compiler updates and pass that, for example
#
#   scripts/flash_size_check.sh --toolchain 1.88.0 \
#       --max line=BYTES --max bar=BYTES
#
# The sizes depend on inlining, so they differ a lot between toolchains; a limit
# must hold on every toolchain it is checked with. No limits are built in.
#
# Exit status: 0 success, 1 a program is over its limit, 2 wrong usage or a
# missing tool; a failed build exits with cargo's status.
#
# Each toolchain needs both targets and llvm-size:
#   rustup target add --toolchain NAME thumbv6m-none-eabi thumbv7em-none-eabihf
#   rustup component add --toolchain NAME llvm-tools
# The dependency versions start from the repository's Cargo.lock; crates the
# lock file lacks (cortex-m-rt) come from the registry.

set -euo pipefail

repo_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
targets=(thumbv6m-none-eabi thumbv7em-none-eabihf)
opts=(s z)
programs=(line line-twice bar line-bar-pie)
max_names=()
max_bytes=()

usage_error() {
    echo "error: $*" >&2
    exit 2
}

add_max() {
    local name="${1%%=*}" bytes="${1#*=}" p known=""
    [[ "$1" == *=* && "$bytes" =~ ^[0-9]{1,9}$ ]] ||
        usage_error "--max needs PROGRAM=BYTES, got '$1'"
    for p in "${programs[@]}"; do
        [ "$p" = "$name" ] && known=1
    done
    [ -n "$known" ] || usage_error "unknown program '$name' (programs: ${programs[*]})"
    max_names+=("$name")
    max_bytes+=("$((10#$bytes))")
}

while [ $# -gt 0 ]; do
    case "$1" in
        --toolchain)
            [ $# -ge 2 ] || usage_error "--toolchain needs a value"
            export RUSTUP_TOOLCHAIN="$2"
            shift 2
            ;;
        --toolchain=*)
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

for tool in cargo rustc; do
    command -v "$tool" >/dev/null 2>&1 || usage_error "'$tool' not found on PATH"
done
rustc_version="$(rustc -V)" || usage_error "cannot run rustc (is the toolchain installed?)"

size_tool=""
for cand in "$(rustc --print sysroot)"/lib/rustlib/*/bin/llvm-size; do
    if [ -x "$cand" ]; then size_tool="$cand"; break; fi
done
[ -n "$size_tool" ] || usage_error "llvm-size not found: rustup component add llvm-tools (for $rustc_version)"

for target in "${targets[@]}"; do
    libdir="$(rustc --print target-libdir --target "$target")"
    [ -d "$libdir" ] || usage_error "target $target not installed: rustup target add $target (for $rustc_version)"
done

base="${TMPDIR:-target}"
mkdir -p "$base"
base="$(cd "$base" && pwd)"
work="$(mktemp -d "$base/flash-size-check.XXXXXX")"
trap 'rm -rf "$work"' EXIT
trap 'exit 130' INT
trap 'exit 143' TERM

mkdir -p "$work/src/bin"
cp "$repo_root/Cargo.lock" "$work/Cargo.lock"

cat >"$work/Cargo.toml" <<EOF
[package]
name = "flash-size-check"
version = "0.0.0"
edition = "2021"
rust-version = "1.88"
resolver = "3"
publish = false

[dependencies]
embedded-charts = { path = '$repo_root', default-features = false, features = ["no_std", "basic-charts"] }
embedded-graphics = { version = "0.8", default-features = false }
cortex-m-rt = "0.7"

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

# Flags and profile overrides from the environment would change the sizes; an
# inline threshold in particular hides what this script is meant to show. An
# empty CARGO_ENCODED_RUSTFLAGS also overrides rustflags from cargo config.
unset RUSTFLAGS CARGO_BUILD_RUSTFLAGS "${!CARGO_PROFILE_@}"
export CARGO_ENCODED_RUSTFLAGS=""

# .text + .rodata of a linked ELF.
flash_size() {
    "$size_tool" -A "$1" |
        awk '$1 == ".text" { text = $2 } $1 == ".rodata" { ro = $2 }
             END { if (!text) exit 1; print text + ro }'
}

declare -A size
for target in "${targets[@]}"; do
    for opt in "${opts[@]}"; do
        echo "building for $target at opt-level $opt..." >&2
        CARGO_PROFILE_RELEASE_OPT_LEVEL="$opt" CARGO_TARGET_DIR="$work/target" \
            cargo build --quiet --release --manifest-path "$work/Cargo.toml" --target "$target" >&2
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
echo "Flash (.text + .rodata) in bytes, built with $rustc_version. Link-time sizes, not on-board measurements."

status=0
for i in "${!max_names[@]}"; do
    p="${max_names[$i]}"
    for target in "${targets[@]}"; do
        for opt in "${opts[@]}"; do
            if [ "${size["$p $target $opt"]}" -gt "${max_bytes[$i]}" ]; then
                echo "FAIL: $p is ${size["$p $target $opt"]} bytes on $target at opt-level $opt, limit ${max_bytes[$i]}" >&2
                status=1
            fi
        done
    done
done
exit "$status"
