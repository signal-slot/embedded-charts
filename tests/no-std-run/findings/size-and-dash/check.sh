#!/usr/bin/env bash
# Applies the three patches of this directory to a copy of a committed tree and
# runs their regression tests without and with them, with each maths backend
# alone and with none. Then prints the flash size of four small
# thumbv6m-none-eabi programs without and with the patches.
#
#   check.sh [--flash-all] [<commit>]
#
# <commit> is the library to check (default: HEAD). The working tree is only
# read. The flash sizes are for floating-point; --flash-all prints them for all
# five maths backends. Nothing runs on a processor or an emulator.
#
# The copies have no dev-dependencies, so no SDL is needed. Scratch files go to
# a new directory under $TMPDIR, else under target/, which is removed at the end.
#
# Exit status:
#   0  every fault is cured by its patch, or already fixed in src/
#   1  a check failed
#   2  wrong usage, a tool is missing, or a build failed
set -Eeuo pipefail
export LC_ALL=C
trap 'echo "check.sh: line $LINENO failed" >&2; exit 2' ERR

here=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
target=thumbv6m-none-eabi
all=(floating-point libm-math fixed-point integer-math cordic-math)

# patch | regression test | backends on which the test fails without the patch
faults=(
    "scatter-square-root|scatter_square_root_size|floating-point integer-math"
    "error-bar-ends|error_bar_exact_ends|${all[*]} none"
    "grid-pattern-period|grid_pattern_period|floating-point"
)
# Programs whose flash size is measured
programs=(scatter-square-root error-bar-ends error-bar-given-bounds grid-pattern-period)
# Existing tests whose expectations grid-pattern-period.patch changes
changed=(grid_dashed grid_dashed_draw_calls)

die() {
    echo "check.sh: $*" >&2
    exit 2
}

flash=(floating-point)
commit=
for arg in "$@"; do
    case $arg in
        --flash-all) flash=("${all[@]}") ;;
        -h | --help)
            sed -n '2,/^set /{/^set /d;s/^# \{0,1\}//;p}' "${BASH_SOURCE[0]}"
            exit 0
            ;;
        -*) die "unknown option '$arg'" ;;
        *)
            [ -z "$commit" ] || die "only one commit"
            commit=$arg
            ;;
    esac
done
for tool in cargo git tar size; do
    command -v "$tool" >/dev/null || die "$tool not found"
done
libdir=$(rustc --print target-libdir --target "$target")
[ -d "$libdir" ] || die "no Rust target $target (rustup target add $target)"
root=$(git -C "$here" rev-parse --show-toplevel) || die "not in a git repository"
rev=$(git -C "$root" rev-parse --verify --quiet "${commit:-HEAD}^{commit}") ||
    die "no commit '${commit:-HEAD}'"

base=${TMPDIR:-$root/target}
mkdir -p "$base"
work=$(mktemp -d "$base/size-and-dash.XXXXXX")
# Absolute: a relative ceiling makes `git apply` skip every patch silently
work=$(cd "$work" && pwd)
trap 'rm -rf "${work:?}"' EXIT
cd "$work"

# Settings from outside that would change what is built or where
unset CARGO_BUILD_TARGET CARGO_TARGET_DIR CARGO_BUILD_TARGET_DIR RUSTFLAGS \
    CARGO_ENCODED_RUSTFLAGS CARGO_BUILD_RUSTFLAGS "${!CARGO_PROFILE_@}"
export CARGO_PROFILE_DEV_DEBUG=0 CARGO_INCREMENTAL=0 CARGO_BUILD_JOBS=2 CARGO_TERM_COLOR=never

bad=0
fail() {
    echo "FAIL  $*"
    bad=1
}

# make_tree <name>: the committed tree without its dev-dependencies
make_tree() {
    mkdir "$1"
    git -C "$root" archive "$rev" Cargo.toml Cargo.lock README.md src tests/*.rs benches examples |
        tar -x -C "$1"
    awk '/^\[/ { skip = ($0 == "[dev-dependencies]") } !skip' "$1/Cargo.toml" >"$1/Cargo.toml.new"
    printf '\n[workspace]\n' >>"$1/Cargo.toml.new"
    mv "$1/Cargo.toml.new" "$1/Cargo.toml"
    # Settle Cargo.lock once: the parallel runs must not rewrite it
    cargo metadata --format-version 1 --manifest-path "$1/Cargo.toml" >/dev/null 2>metadata.log || {
        cat metadata.log >&2
        exit 2
    }
}

# apply <tree> <patch> [git apply options]
apply() {
    local tree=$1 patch=$here/$2.patch
    shift 2
    (cd "$tree" && GIT_CEILING_DIRECTORIES=$work git apply "$@" "$patch") 2>>apply.log
}

# The programs whose size is measured: one per patch, and a second one for the
# error bars, which draws within given bounds only.
make_flash() {
    mkdir -p "$1/flash/src/bin"
    cp "$1/Cargo.lock" "$1/flash/"
    cat >"$1/flash/Cargo.toml" <<'TOML'
[package]
name = "flash"
version = "0.0.0"
edition = "2021"
[dependencies]
embedded-charts = { path = "..", default-features = false, features = ["scatter", "error-bars"] }
embedded-graphics = { version = "0.8", default-features = false }
[features]
floating-point = ["embedded-charts/floating-point"]
libm-math = ["embedded-charts/libm-math"]
fixed-point = ["embedded-charts/fixed-point"]
integer-math = ["embedded-charts/integer-math"]
cordic-math = ["embedded-charts/cordic-math"]
[profile.release]
panic = "abort"
opt-level = "s"
lto = true
codegen-units = 1
[workspace]
TOML
    cat >"$1/flash/src/lib.rs" <<'RUST'
#![no_std]
use core::ptr::addr_of_mut;
use embedded_graphics::{pixelcolor::BinaryColor, prelude::*, primitives::Rectangle};

pub const VIEWPORT: Rectangle = Rectangle::new(Point::zero(), Size::new(128, 64));
static mut FRAME: [u8; 1024] = [0; 1024];

pub struct Frame;

impl OriginDimensions for Frame {
    fn size(&self) -> Size {
        VIEWPORT.size
    }
}

impl DrawTarget for Frame {
    type Color = BinaryColor;
    type Error = core::convert::Infallible;
    fn draw_iter<I: IntoIterator<Item = Pixel<BinaryColor>>>(&mut self, pixels: I) -> Result<(), Self::Error> {
        for Pixel(p, c) in pixels {
            if VIEWPORT.contains(p) {
                let i = p.x as usize + p.y as usize * 128;
                // SAFETY: one thread, and i / 8 is below 1024 in the viewport
                unsafe {
                    let byte = addr_of_mut!(FRAME).cast::<u8>().add(i / 8);
                    byte.write_volatile(byte.read_volatile() | u8::from(c.is_on()) << (i % 8));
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
RUST
    local head='#![no_std]
#![no_main]
use core::hint::black_box;
use embedded_charts::prelude::*;
use embedded_graphics::pixelcolor::BinaryColor;
use flash::{Frame, VIEWPORT};

#[no_mangle]
extern "C" fn start() -> ! {'
    { echo "$head" && cat <<'RUST'; } >"$1/flash/src/bin/scatter-square-root.rs"
    use embedded_charts::chart::{SizeMapping, SizeScaling};
    let mapping = SizeMapping { min_size: 1, max_size: 21, scaling: SizeScaling::SquareRoot };
    if let Ok(chart) = ScatterChart::builder().point_color(BinaryColor::On).with_size_mapping(mapping).build() {
        let mut data = StaticDataSeries::<Point2D, 256>::new();
        for (x, y) in black_box([(0., 3.), (1., 9.), (2., 4.), (3., 12.)]) {
            let _ = data.push(Point2D::new(x, y));
        }
        let _ = black_box(chart.draw(&data, chart.config(), VIEWPORT, &mut Frame));
    }
    loop {}
}
RUST
    { echo "$head" && cat <<'RUST'; } >"$1/flash/src/bin/error-bar-ends.rs"
    use embedded_charts::chart::{ErrorBarData, ErrorBarRenderer, ErrorPoint, ErrorValue};
    let mut data = ErrorBarData::<8>::new();
    for (x, y, e) in black_box([(0., 3., 1.), (1., 9., 2.), (2., 4., 1.), (3., 12., 3.)]) {
        let _ = data.push(ErrorPoint::new(Point2D::new(x, y), ErrorValue::symmetric(e).with_x(e)));
    }
    let bars = ErrorBarRenderer::builder().color(BinaryColor::On).build();
    let _ = black_box(bars.draw(&data, VIEWPORT, &mut Frame));
    loop {}
}
RUST
    { echo "$head" && cat <<'RUST'; } >"$1/flash/src/bin/error-bar-given-bounds.rs"
    use embedded_charts::chart::{ErrorBarData, ErrorBarRenderer, ErrorPoint, ErrorValue};
    let mut data = ErrorBarData::<8>::new();
    for (x, y, e) in black_box([(0., 3., 1.), (1., 9., 2.), (2., 4., 1.), (3., 12., 3.)]) {
        let _ = data.push(ErrorPoint::new(Point2D::new(x, y), ErrorValue::symmetric(e).with_x(e)));
    }
    let bounds = black_box(DataBounds { min_x: 0.0, max_x: 5.0, min_y: 0.0, max_y: 20.0 });
    let bars = ErrorBarRenderer::builder().color(BinaryColor::On).build();
    let _ = black_box(bars.draw_with_bounds(&data, VIEWPORT, &bounds, &mut Frame));
    loop {}
}
RUST
    { echo "$head" && cat <<'RUST'; } >"$1/flash/src/bin/grid-pattern-period.rs"
    use embedded_charts::grid::{DefaultGridRenderer, GridRenderer};
    use embedded_charts::style::LineStyle;
    use embedded_graphics::prelude::*;
    let style = LineStyle::dashed(BinaryColor::On);
    for (from, to) in black_box([(Point::new(0, 9), Point::new(127, 9)), (Point::new(9, 0), Point::new(9, 63))]) {
        let _ = black_box(DefaultGridRenderer.draw_grid_line(from, to, &style, &mut Frame));
    }
    loop {}
}
RUST
}

# run <tree> <backend>: "<verdict> <counts>" per test in <tree>.<backend>.<test>
# shellcheck disable=SC2317  # called through `start`
run() {
    local tree=$1 backend=$2 tag=$1.$2 features=basic-charts,scatter,error-bars t names=() options targets=()
    [ "$backend" = none ] || features+=,$backend
    for t in "${faults[@]}"; do
        t=${t#*|}
        names+=("${t%%|*}")
    done
    [ "$tree" = without ] || names+=("${changed[@]}")
    for t in "${names[@]}"; do targets+=(--test "$t"); done
    options=(--manifest-path "$tree/Cargo.toml" --target-dir "target.$tag" --locked
        --no-default-features --features "$features")
    if ! cargo test --no-run "${options[@]}" "${targets[@]}" >"$tag.log" 2>&1; then
        cat "$tag.log" >&2
        echo "$tag" >>broken
        return
    fi
    for t in "${names[@]}"; do
        local rc=0 counts
        timeout -k 5 60 cargo test "${options[@]}" --test "$t" >"$tag.$t.log" 2>&1 || rc=$?
        counts=$(sed -n 's/^test result: .*\. \([0-9]*\) passed; \([0-9]*\) failed.*/\1 \2/p' "$tag.$t.log")
        case "$rc ${counts:-none}" in
            "0 "[1-9]*" 0") echo "passes (${counts% *} tests)" ;;
            "101 "*" "[1-9]*) echo "fails (${counts#* } of $((${counts% *} + ${counts#* })) tests)" ;;
            *) echo "gives no result (exit status $rc)" ;;
        esac >"$tag.$t"
    done
}

# measure <tree> <backend>: code and constants of each program in bytes
# shellcheck disable=SC2317  # called through `start`
measure() {
    local tree=$1 backend=$2 name out
    out=target.flash.$tree.$backend
    if ! CARGO_TARGET_THUMBV6M_NONE_EABI_RUSTFLAGS="-C link-arg=--entry=start" \
        cargo build --release --manifest-path "$tree/flash/Cargo.toml" --target "$target" \
        --target-dir "$out" --features "$backend" >"$out.log" 2>&1; then
        cat "$out.log" >&2
        echo "$out" >>broken
        return
    fi
    for name in "${programs[@]}"; do
        size -A "$out/$target/release/$name" |
            awk '$1 ~ /^\.(text|rodata|data)/ { sum += $2 } END { print sum + 0 }' >"$tree.$backend.$name.size"
    done
}

echo "Library ${rev:0:12}, $(rustc --version)"
make_tree without
make_tree with
declare -A state
for entry in "${faults[@]}"; do
    IFS='|' read -r patch test _ <<<"$entry"
    if apply with "$patch"; then
        state[$patch]=applies
    elif apply without "$patch" --reverse --check; then
        state[$patch]="already in src/"
    else
        state[$patch]="does not apply"
    fi
    cp "$here/$test.rs" without/tests/
    cp "$here/$test.rs" with/tests/
done
for tree in without with; do
    make_flash "$tree"
    # The lock file of the library names more crates than these programs use
    cargo metadata --format-version 1 --manifest-path "$tree/flash/Cargo.toml" >/dev/null 2>metadata.log || {
        cat metadata.log >&2
        exit 2
    }
done

# At most one job per two processors, as each may use two
jobs=$((($(nproc) + 1) / 2))
[ "$jobs" -le 4 ] || jobs=4
start() {
    while [ "$(jobs -rp | wc -l)" -ge "$jobs" ]; do wait -n || true; done
    "$@" &
}
for backend in "${all[@]}" none; do
    start run without "$backend"
    start run with "$backend"
done
for backend in "${flash[@]}"; do
    start measure without "$backend"
    start measure with "$backend"
done
wait
[ ! -e broken ] || die "build failed: $(tr '\n' ' ' <broken)"

for entry in "${faults[@]}"; do
    IFS='|' read -r patch test expect <<<"$entry"
    echo
    echo "$patch.patch: ${state[$patch]}"
    open=0
    for backend in "${all[@]}" none; do
        before=$(cat "without.$backend.$test")
        after=$(cat "with.$backend.$test")
        text="$backend: $test without the patch $before, with it $after"
        shows=passes
        [[ " $expect " != *" $backend "* ]] || shows=fails
        [ "${before%% *}" != fails ] || open=1
        if [ "${state[$patch]}" = applies ]; then
            if [ "${before%% *}" = "$shows" ] && [ "${after%% *}" = passes ]; then
                echo "ok    $text"
            else
                fail "$text; expected: $shows, passes"
            fi
        else
            [[ $before == gives* ]] && fail "$text"
            echo "      $backend: $test $before"
        fi
    done
    if [ "${state[$patch]}" != applies ]; then
        if [ "$open" = 0 ]; then
            echo "note  the fault is fixed in src/"
        else
            fail "the fault is in src/, and $patch.patch ${state[$patch]}"
        fi
    fi
done

if [ "${state[grid-pattern-period]}" = applies ]; then
    echo
    echo "Existing tests with new expectations, with the patches"
    for test in "${changed[@]}"; do
        for backend in "${all[@]}" none; do
            after=$(cat "with.$backend.$test")
            if [ "${after%% *}" = passes ]; then
                echo "ok    $backend: $test $after"
            else
                fail "$backend: $test $after"
            fi
        done
    done
fi

echo
echo "Flash of a small $target program, bytes (code and constants)"
printf '%-22s %-15s %8s %8s %8s\n' program backend without with change
for name in "${programs[@]}"; do
    for backend in "${flash[@]}"; do
        before=$(cat "without.$backend.$name.size")
        after=$(cat "with.$backend.$name.size")
        # A program that lost its chart would be far smaller
        if [ "$before" -lt 2000 ] || [ "$after" -lt 2000 ]; then
            fail "$name $backend: no code"
        fi
        printf '%-22s %-15s %8d %8d %+8d\n' "$name" "$backend" "$before" "$after" $((after - before))
    done
done

echo
if [ "$bad" = 0 ]; then echo "PASS ($SECONDS s)"; else echo "FAIL ($SECONDS s)"; fi
exit "$bad"
