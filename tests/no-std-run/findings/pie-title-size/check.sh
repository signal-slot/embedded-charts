#!/usr/bin/env bash
# Builds the default and the shield image of hardware/frdm-mcxa153 and a small
# probe image from a copy of the library and from the same copy with
# pie-title-size.patch applied, prints their flash sizes (text + data) and
# looks for the text code in the probe and in the default image.
#
# The probe draws one untitled pie with the config of the chart itself
# (chart.config()). It decides whether the fault is there: the board image
# would hide it if chart-bench passed a config that is known to have no title.
#
#   check.sh [<library tree>]
#
# <library tree> is another checkout of embedded-charts (default: the one that
# holds this directory). It is only read; all work is done in a scratch
# directory under $TMPDIR, which must be set and is removed afterwards.
#
# Exit status:
#   0  the unpatched library no longer links the text code
#   1  the known fault is there, and the patch still cures it
#   2  wrong usage, or a tool is missing
#   3  build error
#   5  unexpected result: the patch does not apply or does not cure the fault,
#      only the probe is free of text code, or a step of this script failed
set -Eeuo pipefail
export LC_ALL=C
trap 'echo "check.sh: line $LINENO failed" >&2; exit 5' ERR

here=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
target=thumbv8m.main-none-eabi
# Demangled names of Text::draw, and anything from embedded-graphics' fonts.
text_symbols='embedded_graphics::text::.*Text.*Drawable>::draw|mono_font'

die() {
    echo "check.sh: $*" >&2
    exit 2
}

case ${1:-} in
    -h | --help)
        sed -n '2,/^set /{/^set /d;s/^# \{0,1\}//;p}' "${BASH_SOURCE[0]}"
        exit 0
        ;;
    -*) die "unknown option '$1'" ;;
esac
[ $# -le 1 ] || die "only one library tree"
tree=${1:-$here/../../../..}
grep -qx 'name = "embedded-charts"' "$tree/Cargo.toml" 2>/dev/null ||
    die "$tree is not a checkout of embedded-charts"
tree=$(cd "$tree" && pwd)
[ -n "${TMPDIR:-}" ] || die "TMPDIR is not set"
for tool in cargo git tar; do
    command -v "$tool" >/dev/null || die "$tool not found"
done

# The first of these that exists, on PATH or among rustup's llvm-tools.
find_tool() {
    local name path
    for name in "$@"; do
        if command -v "$name" >/dev/null; then
            echo "$name"
            return
        fi
        for path in "$(rustc --print sysroot)"/lib/rustlib/*/bin/"$name"; do
            if [ -x "$path" ]; then
                echo "$path"
                return
            fi
        done
    done
    die "none of these found: $*"
}
size_tool=$(find_tool rust-size llvm-size arm-none-eabi-size size)
nm_tool=$(find_tool rust-nm llvm-nm arm-none-eabi-nm nm)

# Settings from outside that would change what is built. RUSTFLAGS would
# replace the inline threshold in the crate's .cargo/config.toml.
unset CARGO_BUILD_TARGET CARGO_TARGET_DIR CARGO_BUILD_TARGET_DIR RUSTFLAGS \
    CARGO_ENCODED_RUSTFLAGS CARGO_BUILD_RUSTFLAGS

scratch=$(mktemp -d "$TMPDIR/pie-title-size.XXXXXX")
trap 'rm -rf "${scratch:?}"' EXIT

mkdir "$scratch/unpatched"
parts=(Cargo.toml README.md src benches examples
    hardware/chart-bench hardware/frdm-mcxa153 hardware/frdm-shield)
tar -C "$tree" --exclude=target -cf - "${parts[@]}" | tar -C "$scratch/unpatched" -xf -
rustc -V

# Adds the probe to <copy> as a second program of the firmware crate, so that
# it is built with the lock file, profile and flags of the board image.
add_probe() {
    local bin=$scratch/$1/hardware/frdm-mcxa153/src/bin
    mkdir -p "$bin"
    cat >"$bin/pie-probe.rs" <<'EOF'
#![no_std]
#![no_main]

use chart_bench::{FrameBuffer, FRDM_MCXA153};
use core::hint::black_box;
use embedded_charts::prelude::*;

#[link_section = ".vector_table.interrupts"]
#[no_mangle]
static __INTERRUPTS: [u32; 1] = [0];

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    loop {}
}

#[cortex_m_rt::entry]
fn main() -> ! {
    let mut data = StaticDataSeries::<Point2D, 256>::new();
    let _ = data.push(Point2D::new(black_box(1.0), black_box(30.0)));
    let mut frame = FrameBuffer::new();
    if let Ok(chart) = PieChart::builder()
        .radius(28)
        .colors(FRDM_MCXA153.pie_colors)
        .build()
    {
        let _ = chart.draw(
            black_box(&data),
            chart.config(),
            FRDM_MCXA153.pie_viewport,
            &mut frame,
        );
    }
    black_box(&frame);
    loop {}
}
EOF
}

# build <copy> <image>: leaves the program in $scratch/<copy>-<image>.elf, and
# with the default image the probe in $scratch/<copy>-probe.elf.
build() {
    local copy=$1 image=$2 features=(--bins) dir=$scratch/target-$1-$2
    [ "$image" = default ] ||
        features=(--bin frdm-mcxa153-measure --features "$image")
    (cd "$scratch/$copy/hardware/frdm-mcxa153" &&
        cargo build --release --locked --target "$target" --target-dir "$dir" \
            "${features[@]}") >"$scratch/$copy-$image.log" 2>&1 &&
        cp "$dir/$target/release/frdm-mcxa153-measure" "$scratch/$copy-$image.elf" &&
        { [ "$image" != default ] ||
            cp "$dir/$target/release/pie-probe" "$scratch/$copy-probe.elf"; }
}

# Builds both images of <copy> at the same time.
build_both() {
    local copy=$1 image failed='' pids=()
    for image in default shield; do
        # `||` keeps the ERR trap out of a failed build, reported below.
        build "$copy" "$image" || exit 1 &
        pids+=($!)
    done
    for image in default shield; do
        wait "${pids[0]}" || failed+=" $image"
        pids=("${pids[@]:1}")
    done
    for image in $failed; do
        cat "$scratch/$copy-$image.log" >&2
        echo "check.sh: build error ($copy, $image image)" >&2
    done
    [ -z "$failed" ] || exit 3
}

print_size() {
    local bytes
    bytes=$("$size_tool" --format=berkeley "$scratch/$1-$2.elf" |
        awk 'NR == 2 { print $1 + $2 }')
    [[ $bytes =~ ^[1-9][0-9]*$ ]]
    echo "$1 $2 image: $bytes bytes (text + data)"
}

# text_code <copy> <image>: sets `found` to the text symbols of the image.
text_code() {
    local all
    all=$("$nm_tool" -C "$scratch/$1-$2.elf")
    # A stripped image would look free of text code.
    grep -q 'embedded_charts::' <<<"$all" || {
        echo "check.sh: no library symbols in the $1 $2 image" >&2
        exit 5
    }
    found=$(grep -E "$text_symbols" <<<"$all" || true)
    if [ -z "$found" ]; then
        echo "$1 $2 image: no Text::draw or mono_font symbols"
    else
        echo "$1 $2 image links:"
        echo "    ${found//$'\n'/$'\n'    }"
    fi
}

# measure <copy>: builds and reports all images of <copy>. Sets `probe_text` and
# `board_text` to the text symbols of the probe and of the default image.
measure() {
    local image
    build_both "$1"
    for image in default shield probe; do
        print_size "$1" "$image"
    done
    text_code "$1" probe
    probe_text=$found
    text_code "$1" default
    board_text=$found
}

add_probe unpatched
measure unpatched
if [ -z "$probe_text" ]; then
    if [ -n "$board_text" ]; then
        echo "check.sh: the probe is free of text code, the default image is not" >&2
        exit 5
    fi
    echo "The unpatched library no longer links the text code."
    exit 0
fi

cp -r "$scratch/unpatched" "$scratch/patched"
# The ceiling keeps git from taking a repository above TMPDIR for this copy's
# own, in which case it would silently skip the patch.
if ! (cd "$scratch/patched" && GIT_CEILING_DIRECTORIES=$scratch \
    git apply --verbose "$here/pie-title-size.patch") ||
    cmp -s "$scratch/unpatched/src/chart/pie.rs" "$scratch/patched/src/chart/pie.rs"; then
    echo "check.sh: pie-title-size.patch does not apply" >&2
    exit 5
fi
measure patched
if [ -n "$probe_text$board_text" ]; then
    echo "check.sh: the patch no longer cures the fault" >&2
    exit 5
fi
echo "Known fault: an untitled pie links text code; the patch removes it."
exit 1
