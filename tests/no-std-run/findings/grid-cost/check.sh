#!/usr/bin/env bash
# Applies grid-cost.patch to a copy of a committed tree and compares every draw
# call of patterned grid lines with a copy of the old calculation, with each
# maths backend. Then makes the new code wrong by one pixel, in four ways, and
# requires that the comparison fails each time.
#
#   check.sh [--counts] [--period <file>] [<commit>]
#
# <commit> is the library to check (default: HEAD); the working tree is only
# read. --period names grid-pattern-period.patch of the finding size-and-dash,
# and the comparison is repeated on top of it. Default: ../size-and-dash/
# grid-pattern-period.patch, if it is there.
# --counts also counts instructions and flash without and with the patch, as
# thumbv6m-none-eabi code on QEMU mps2-an385 (a Cortex-M3 running Cortex-M0
# code). These are instruction counts on an emulator, not times. With --period
# on the command line it does so on top of that patch too.
#
# Scratch files go to a new directory under $TMPDIR, else under target/, which
# is removed at the end. Environment: QEMU_SYSTEM_ARM, JOBS (default: one per
# processor, at most 5).
#
# Exit status:
#   0  all calls are the same, every wrong version was noticed and, with
#      --counts, all pictures are the same and every pattern along an axis is
#      cheaper
#   1  one of these does not hold
#   2  the check could not run: wrong usage, missing tool, patch that does not
#      apply, build error, timeout or unexpected output
set -Eeuo pipefail
export LC_ALL=C
trap 'echo "check.sh: line $LINENO failed" >&2; exit 2' ERR

here=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
backends=(floating-point libm-math fixed-point integer-math cordic-math)
target=thumbv6m-none-eabi
qemu=${QEMU_SYSTEM_ARM:-qemu-system-arm}

die() {
    echo "check.sh: $*" >&2
    exit 2
}

counts=false
period_counts=false
commit=
period=$here/../size-and-dash/grid-pattern-period.patch
[ -e "$period" ] || period=
while [ $# -gt 0 ]; do
    case $1 in
        --counts) counts=true ;;
        --period)
            [ $# -ge 2 ] || die "--period needs a file"
            [ -f "$2" ] || die "no file '$2'"
            period=$(realpath "$2")
            period_counts=true
            shift
            ;;
        -h | --help)
            sed -n '2,/^set /{/^set /d;s/^# \{0,1\}//;p}' "${BASH_SOURCE[0]}"
            exit 0
            ;;
        -*) die "unknown option '$1'" ;;
        *)
            [ -z "$commit" ] || die "only one commit"
            commit=$1
            ;;
    esac
    shift
done
tools=(cargo rustc git tar timeout xargs realpath)
if [ "$counts" = true ]; then tools+=("$qemu" size); fi
for tool in "${tools[@]}"; do
    command -v "$tool" >/dev/null || die "$tool not found"
done
if [ "$counts" = true ]; then
    libdir=$(rustc --print target-libdir --target "$target")
    [ -d "$libdir" ] || die "no Rust target $target (rustup target add $target)"
fi
jobs=${JOBS:-$(nproc)}
[[ $jobs =~ ^[1-9][0-9]*$ ]] || die "JOBS must be a number from 1"
[ "$jobs" -le 5 ] || jobs=5
root=$(git -C "$here" rev-parse --show-toplevel) || die "not in a git repository"
rev=$(git -C "$root" rev-parse --verify --quiet "${commit:-HEAD}^{commit}") ||
    die "no commit '${commit:-HEAD}'"

base=${TMPDIR:-$root/target}
mkdir -p "$base"
work=$(mktemp -d "$base/grid-cost.XXXXXX")
# Absolute: a relative ceiling makes `git apply` skip every patch silently
work=$(cd "$work" && pwd)
trap 'rm -rf "${work:?}"' EXIT
cd "$work"

# Settings from outside that would change what is built or where
unset CARGO_BUILD_TARGET CARGO_TARGET_DIR CARGO_BUILD_TARGET_DIR RUSTFLAGS \
    CARGO_ENCODED_RUSTFLAGS CARGO_BUILD_RUSTFLAGS "${!CARGO_PROFILE_@}"
export CARGO_PROFILE_DEV_DEBUG=0 CARGO_INCREMENTAL=0 CARGO_BUILD_JOBS=1 CARGO_TERM_COLOR=never

settle_lock() {
    cargo metadata --format-version 1 --manifest-path "$1/Cargo.toml" >/dev/null 2>metadata.log || {
        cat metadata.log >&2
        die "cargo metadata failed"
    }
}

# apply <tree> <patch>: "applied", "present" if the tree has it, or an error
apply() {
    if (cd "$1" && GIT_CEILING_DIRECTORIES=$work git apply "$2") 2>apply.log; then
        echo applied
    elif (cd "$1" && GIT_CEILING_DIRECTORIES=$work git apply --reverse --check \
        --exclude='tests/*' "$2") 2>/dev/null; then
        echo present
    else
        cat apply.log >&2
        return 1
    fi
}

# The committed tree without its dev-dependencies, so that no SDL is needed
mkdir before
git -C "$root" archive "$rev" Cargo.toml Cargo.lock README.md src tests/*.rs benches examples |
    tar -x -C before
awk '/^\[/ { skip = ($0 == "[dev-dependencies]") } !skip' before/Cargo.toml >Cargo.toml.new
printf '\n[workspace]\n' >>Cargo.toml.new
mv Cargo.toml.new before/Cargo.toml
settle_lock before

echo "Library ${rev:0:12}, $(rustc --version)"
cp -r before after
state=$(apply after "$here/grid-cost.patch") || die "grid-cost.patch does not apply"
if [ "$state" = present ]; then
    echo "The patch is already in src/"
    [ "$counts" = false ] || die "--counts needs a tree without the patch"
else
    mkdir -p after/src/grid/traits
    cp "$here/pattern_tests.rs" after/src/grid/traits/
fi

trees=(after)
if [ -n "$period" ]; then
    cp -r before period-before
    state=$(apply period-before "$period") || die "$period does not apply"
    [ "$state" = applied ] || echo "grid-pattern-period.patch is already in src/"
    # The other order than below, where the wrong versions are made
    cp -r period-before period-after
    apply period-after "$here/grid-cost.patch" >/dev/null ||
        die "grid-cost.patch does not apply on top of $period"
    mkdir -p period-after/src/grid/traits
    cp "$here/pattern_tests.rs" period-after/src/grid/traits/
    trees+=(period-after)
else
    echo "grid-pattern-period.patch is not here: give it with --period to check on top of it"
fi

# A copy that can be made wrong in four ways, one at a time: GRID_COST_WRONG
# names it when the tests run. One build serves all of them.
cp -r after wrong
trees+=(wrong)
wrongs=(none dash rounding end dot)
change() {
    local file=wrong/src/grid/traits.rs text
    text=$(<"$file")
    [ "$(grep -cF -- "$1" "$file")" = 1 ] || die "'$1' is not in the new code exactly once"
    printf '%s\n' "${text/"$1"/"$2"}" >"$file"
}
change 'let mut offset = distance + (product >> 24);' \
    'let mut offset = distance + (product >> 24) + i32::from(wrong("dash"));'
change 'offset += 1;' 'offset += i32::from(!wrong("rounding"));'
change 'has_rest: (whole as f32) < length,' 'has_rest: (whole as f32) < length && !wrong("end"),'
change 'Point::new(center.x - 1, y)' 'Point::new(center.x - i32::from(!wrong("dot")), y)'
cat >>wrong/src/grid/traits.rs <<'RUST'

fn wrong(kind: &str) -> bool {
    static CHOSEN: std::sync::OnceLock<std::string::String> = std::sync::OnceLock::new();
    CHOSEN.get_or_init(|| std::env::var("GRID_COST_WRONG").unwrap()) == kind
}
RUST

# fresh <tree> <target directory> <log> <cargo arguments>: builds the tree. The
# trees share the built dependencies, and cargo takes the library in one tree for
# that in another: remove it first, and require that this one was compiled.
# shellcheck disable=SC2317  # called through xargs
fresh() {
    local tree=$1 dir=$2 log=$3 manifest=$4
    shift 4
    cargo clean -p embedded-charts --manifest-path "$manifest" --target-dir "$dir" >"$log" 2>&1 &&
        cargo "$@" --manifest-path "$manifest" --target-dir "$dir" >"$log" 2>&1 &&
        grep -q "Compiling embedded-charts .*/$tree)" "$log"
}

# compare <backend> <tree>...: runs the tests of each tree; result in
# <tree>.<backend>, for the wrong versions in wrong-<name>.<backend>
# shellcheck disable=SC2317  # called through xargs
compare() {
    local backend=$1 tree name rc kind kinds
    shift
    for tree in "$@"; do
        local log=$tree.$backend.log
        local options=(--locked --lib --no-default-features --features "$backend")
        kinds=("")
        [ "$tree" != wrong ] || read -r -a kinds <<<"$wrong_list"
        if ! fresh "$tree" "target.$backend" "$log" "$tree/Cargo.toml" test --no-run "${options[@]}"; then
            cat "$log" >&2
            echo "$tree, $backend" >>broken
            return
        fi
        for kind in "${kinds[@]}"; do
            name=$tree${kind:+-$kind}.$backend
            rc=0
            GRID_COST_WRONG=$kind timeout -k 5 300 cargo test --manifest-path "$tree/Cargo.toml" \
                --target-dir "target.$backend" "${options[@]}" grid::traits::pattern_tests:: \
                >"$name.log" 2>&1 || rc=$?
            if [ "$rc" = 0 ] && grep -q '^test result: ok\. 4 passed; 0 failed' "$name.log"; then
                echo same
            elif [ "$rc" = 101 ] && grep -q '^test result: FAILED\.' "$name.log"; then
                echo "differs in $(grep -c '^test .* FAILED$' "$name.log") of 4 tests"
            else
                echo "no result (exit status $rc)"
            fi >"$name"
        done
    done
}
export -f fresh compare
export wrong_list="${wrongs[*]}"
printf '%s\n' "${backends[@]}" |
    xargs -P "$jobs" -I{} bash -c 'compare "$@"' _ {} "${trees[@]}"

[ ! -e broken ] || die "build error: $(tr '\n' ' ' <broken)"

bad=0
# judge <title> <name> <same|differs>
judge() {
    local backend result
    echo
    echo "$1"
    for backend in "${backends[@]}"; do
        result=$(cat "$2.$backend")
        if [[ $result == "no result"* ]]; then
            cat "$2.$backend.log" >&2
            die "$2, $backend: $result"
        elif [[ $result == "$3"* ]]; then
            printf 'ok    %-15s %s\n' "$backend" "$result"
        else
            printf 'FAIL  %-15s %s\n' "$backend" "$result"
            grep -A4 'panicked at' "$2.$backend.log" || true
            bad=1
        fi
    done
}
judge "Old and new calls, with the patch" after same
[ -z "$period" ] || judge "Old and new calls, on top of grid-pattern-period.patch" period-after same
judge "The copy for the wrong versions, not made wrong" wrong-none same
judge "Wrong: every dash and dot one pixel further along the line" wrong-dash differs
judge "Wrong: an f32 product that rounds up to the next pixel does not" wrong-rounding differs
judge "Wrong: a length that is not whole is cut to whole pixels" wrong-end differs
judge "Wrong: every dot one pixel to the right" wrong-dot differs

# The programs for QEMU: one that counts, two whose size is measured
make_image() {
    mkdir -p "image-$1/src/bin"
    cp "$1/Cargo.lock" "image-$1/"
    cat >"image-$1/Cargo.toml" <<TOML
[package]
name = "grid-cost-image"
version = "0.0.0"
edition = "2021"
[dependencies]
embedded-charts = { path = "../$1", default-features = false }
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
    cat >"image-$1/src/lib.rs" <<'RUST'
#![no_std]
use core::ptr::addr_of_mut;
use embedded_graphics::{pixelcolor::Rgb565, prelude::*, primitives::Rectangle};

pub const SCREEN: Rectangle = Rectangle::new(Point::zero(), Size::new(320, 240));
static mut PIXELS: [u16; 320 * 240] = [0; 320 * 240];

/// 320x240 pixels; every other draw call ends in `draw_iter`.
pub struct Frame;

impl Frame {
    pub fn clear() {
        for i in 0..320 * 240 {
            // SAFETY: one thread; i is in range
            unsafe { addr_of_mut!(PIXELS).cast::<u16>().add(i).write_volatile(0) }
        }
    }
    /// FNV-1a over the pixels
    pub fn hash() -> u32 {
        (0..320 * 240).fold(0x811c_9dc5, |h, i| {
            // SAFETY: as above
            let p = unsafe { addr_of_mut!(PIXELS).cast::<u16>().add(i).read_volatile() };
            (h ^ u32::from(p)).wrapping_mul(0x0100_0193)
        })
    }
}

impl OriginDimensions for Frame {
    fn size(&self) -> Size {
        SCREEN.size
    }
}

impl DrawTarget for Frame {
    type Color = Rgb565;
    type Error = core::convert::Infallible;
    fn draw_iter<I: IntoIterator<Item = Pixel<Rgb565>>>(&mut self, pixels: I) -> Result<(), Self::Error> {
        for Pixel(p, c) in pixels {
            if (0..320).contains(&p.x) && (0..240).contains(&p.y) {
                // SAFETY: one thread; p is in range
                unsafe {
                    let first = addr_of_mut!(PIXELS).cast::<u16>();
                    first.add((p.y * 320 + p.x) as usize).write_volatile(c.into_storage());
                }
            }
        }
        Ok(())
    }
}

unsafe extern "C" {
    fn start() -> !;
}

#[unsafe(no_mangle)]
extern "C" fn reset() -> ! {
    // SAFETY: every program defines it; QEMU starts with zeroed memory
    unsafe { start() }
}

/// Initial stack pointer, reset, NMI and hard fault
#[unsafe(link_section = ".vectors")]
#[used]
static VECTORS: (u32, [extern "C" fn() -> !; 3]) = (0x2040_0000, [reset, fault, fault]);

extern "C" fn fault() -> ! {
    exit(false)
}

/// Semihosting call
fn host(operation: u32, argument: u32) {
    // SAFETY: QEMU handles the breakpoint and changes r0 only
    unsafe { core::arch::asm!("bkpt 0xab", inout("r0") operation => _, in("r1") argument) }
}

pub fn exit(success: bool) -> ! {
    host(0x18, if success { 0x20026 } else { 0x20023 });
    loop {}
}

pub struct Out;
impl core::fmt::Write for Out {
    fn write_str(&mut self, s: &str) -> core::fmt::Result {
        for b in s.bytes() {
            host(3, &raw const b as u32);
        }
        Ok(())
    }
}

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    exit(false)
}
RUST
    cat >"image-$1/src/bin/count.rs" <<'RUST'
//! Counts instructions: with `-icount shift=0` one instruction takes 1 ns, and
//! SysTick counts down once per 40 ns.
#![no_std]
#![no_main]
use core::fmt::Write;
use embedded_charts::grid::{DefaultGridRenderer, GridRenderer};
use embedded_charts::style::{LinePattern, LineStyle};
use embedded_graphics::{pixelcolor::Rgb565, prelude::*};
use grid_cost_image::{exit, Frame, Out};

const SYST: *mut u32 = 0xE000_E010 as *mut u32;

#[inline(never)]
fn count(f: impl FnOnce()) -> u32 {
    // SAFETY: SysTick registers: control, reload, current
    unsafe {
        SYST.write_volatile(0);
        SYST.add(1).write_volatile(0xFF_FFFF);
        SYST.add(2).write_volatile(0);
        SYST.write_volatile(5);
        let before = SYST.add(2).read_volatile();
        f();
        let after = SYST.add(2).read_volatile();
        // Bit 16: counted down to zero, the region was too long
        if SYST.read_volatile() & 1 << 16 != 0 && before != 0 {
            exit(false)
        }
        (before.wrapping_sub(after) & 0xFF_FFFF) * 40
    }
}

/// `2 * n` instructions
fn spin(n: u32) {
    // SAFETY: changes one register and the flags
    unsafe { core::arch::asm!("2: subs {n}, #1", "bne 2b", n = inout(reg) n => _) }
}

type Lines = fn(i32, i32) -> (Point, Point);

#[unsafe(no_mangle)]
extern "C" fn start() -> ! {
    for n in [1000, 100_000, 1_000_000] {
        let _ = writeln!(Out, "loop {} {}", 2 * n, count(|| spin(n)));
    }
    let lines: [(&str, Lines); 4] = [
        ("horizontal", |i, l| (Point::new(10, 10 + 20 * i), Point::new(10 + l, 10 + 20 * i))),
        ("vertical", |i, l| (Point::new(10 + 20 * i, 10), Point::new(10 + 20 * i, 10 + l))),
        ("clipped", |i, l| (Point::new(-50, 10 + 20 * i), Point::new(l, 10 + 20 * i))),
        ("sloping", |i, l| (Point::new(10, 10 + 20 * i), Point::new(10 + l, 30 + 20 * i))),
    ];
    let patterns = [
        ("solid", LinePattern::Solid),
        ("dashed", LinePattern::Dashed),
        ("dotted", LinePattern::Dotted),
        ("dash-dot", LinePattern::DashDot),
    ];
    for (kind, ends) in lines {
        for length in if kind == "vertical" { [70, 200] } else { [140, 280] } {
            for (name, pattern) in patterns {
                let style = LineStyle::solid(Rgb565::WHITE).pattern(core::hint::black_box(pattern));
                Frame::clear();
                let n = count(|| {
                    for i in 0..8 {
                        let (a, b) = ends(i, length);
                        if DefaultGridRenderer.draw_grid_line(a, b, &style, &mut Frame).is_err() {
                            exit(false)
                        }
                    }
                });
                let _ = writeln!(Out, "{kind} {length} {name} {n} {:08x}", Frame::hash());
            }
        }
    }
    let _ = writeln!(Out, "end");
    exit(true)
}
RUST
    local kind
    for kind in solid dashed; do
        cat >"image-$1/src/bin/flash-$kind.rs" <<RUST
#![no_std]
#![no_main]
use embedded_charts::grid::{Grid, GridSpacing, GridStyle, LinearGrid};
use embedded_charts::style::LineStyle;
use embedded_graphics::pixelcolor::{Rgb565, RgbColor};
use grid_cost_image::{exit, Frame, SCREEN};

#[unsafe(no_mangle)]
extern "C" fn start() -> ! {
    let mut style = GridStyle::<Rgb565>::default();
    style.major.line.line_style = LineStyle::$kind(Rgb565::WHITE);
    let area = core::hint::black_box(SCREEN);
    let across = LinearGrid::horizontal(GridSpacing::Pixels(30)).with_style(style.clone());
    let down = LinearGrid::vertical(GridSpacing::Pixels(40)).with_style(style);
    exit(across.draw(area, &mut Frame).is_ok() && down.draw(area, &mut Frame).is_ok())
}
RUST
    done
}

# measure <backend> <tree>...: counts in <tree>.<backend>.count, bytes in .size
# shellcheck disable=SC2317  # called through xargs
measure() {
    local backend=$1 tree out rc
    shift
    for tree in "$@"; do
        out=$tree.$backend
        if ! fresh "$tree" "target.$backend" "$out.log" "image-$tree/Cargo.toml" \
            build --release --locked --target "$target" --features "$backend"; then
            echo "build error" >"$out.count"
            continue
        fi
        rc=0
        timeout -k 5 60 "$qemu" -machine mps2-an385 -nographic -monitor none -serial none \
            -icount shift=0 -semihosting-config enable=on,target=native \
            -kernel "target.$backend/$target/release/count" >"$out.count" 2>&1 </dev/null || rc=$?
        echo "exit status $rc" >>"$out.count"
        size "target.$backend/$target/release/"flash-{solid,dashed} |
            awk 'NR > 1 { printf "%d ", $1 + $2 }' >"$out.size"
    done
}
export -f measure

# table <before> <after>: prints the counts, false if a picture differs, a
# pattern along an axis is not cheaper or the known loop is miscounted
table() {
    local backend good=0
    echo
    echo "Instructions for 8 lines, $1 / $2"
    for backend in "${backends[@]}"; do
        echo "$backend"
        awk -v good=0 '
            function wrong(text) { print "FAIL  " text; good = 1 }
            NR == FNR { old[FNR] = $0; next }
            { split(old[FNR], o, " ") }
            $1 == "loop" {
                if (o[3] - $2 > 40 || $2 - o[3] > 40 || $3 - $2 > 40 || $2 - $3 > 40)
                    wrong("loop of " $2 ": counted " o[3] " and " $3)
            }
            NF == 5 {
                printf "  %-10s %3d px %-8s %7d %7d %4d %%\n", $1, $2, $3, o[4], $4, 100 * $4 / o[4] + 0.5
                if ($5 != o[5]) wrong("the picture differs")
                if ($1 != "sloping" && $3 != "solid" && $4 >= o[4]) wrong("not cheaper")
            }
            END { exit good }' "$1.$backend.count" "$2.$backend.count" || good=1
    done
    echo
    echo "Flash in bytes, code and constants: solid grid, dashed grid"
    for backend in "${backends[@]}"; do
        read -r -a old <"$1.$backend.size" || true
        read -r -a new <"$2.$backend.size" || true
        printf '%-15s %6d %6d %+5d   %6d %6d %+5d\n' "$backend" "${old[0]}" "${new[0]}" \
            $((new[0] - old[0])) "${old[1]}" "${new[1]}" $((new[1] - old[1]))
    done
    return "$good"
}

if [ "$counts" = true ]; then
    pairs=(before after)
    if [ "$period_counts" = true ]; then pairs+=(period-before period-after); fi
    cat >link.x <<'LD'
/* QEMU mps2-an385: SSRAM1 at 0, SSRAM2 and 3 at 0x20000000 */
ENTRY(reset)
SECTIONS
{
  .text 0 : { KEEP(*(.vectors)) *(.text .text.*) }
  .rodata : { *(.rodata .rodata.*) }
  .bss 0x20000000 (NOLOAD) : { *(.bss .bss.* COMMON) }
  .data : { *(.data .data.*) }
  ASSERT(SIZEOF(.data) == 0, "nothing copies .data")
  /DISCARD/ : { *(.ARM.exidx .ARM.exidx.*) }
}
LD
    export target qemu
    export CARGO_TARGET_THUMBV6M_NONE_EABI_RUSTFLAGS="-C link-arg=-T$work/link.x"
    for tree in "${pairs[@]}"; do
        make_image "$tree"
        settle_lock "image-$tree"
    done
    printf '%s\n' "${backends[@]}" |
        xargs -P "$jobs" -I{} bash -c 'measure "$@"' _ {} "${pairs[@]}"
    for tree in "${pairs[@]}"; do
        for backend in "${backends[@]}"; do
            file=$tree.$backend.count
            # 3 loops, 4 kinds of line, 2 lengths, 4 patterns, the end, the status
            if [ "$(wc -l <"$file")" != 37 ] || [ "$(tail -n 2 "$file" | tr '\n' ' ')" != "end exit status 0 " ]; then
                cat "$tree.$backend.log" "$file" >&2
                die "$tree, $backend: no counts"
            fi
        done
    done
    for ((i = 0; i < ${#pairs[@]}; i += 2)); do
        table "${pairs[i]}" "${pairs[i + 1]}" || bad=1
    done
fi

echo
if [ "$bad" = 0 ]; then echo "PASS ($SECONDS s)"; else echo "FAIL ($SECONDS s)"; fi
exit "$bad"
