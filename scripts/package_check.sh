#!/usr/bin/env bash
# Check the package as a crates.io user gets it. `cargo publish` verifies only
# a default build of it.
#
# Usage: scripts/package_check.sh [--list-only] [--allow-dirty]
#
#   --list-only    only check which files the package contains (step 1)
#   --allow-dirty  run although the working tree has uncommitted changes
#
# Steps:
#   1. Cargo.lock matches Cargo.toml; `cargo package --list`: internal files
#      are absent, user files present
#   2. `cargo package --no-verify`: the .crate is below crates.io's 10 MiB limit,
#      its LICENSE-APACHE is the official text (whitespace and the appendix's
#      copyright line aside) and its LICENSE-MIT is not empty
#   3. unpack it outside the repository and build the library with default
#      features, all features, and basic-charts with each math backend
#   4. a host program depending on the unpacked crate draws a line chart and
#      checks that pixels were drawn
#   5. a no_std program depending on the unpacked crate, with no global
#      allocator, draws a chart and links for thumbv6m-none-eabi
#
# Needs: cargo, tar, sha256sum, git (for a checkout), the thumbv6m-none-eabi
# target (`rustup target add thumbv6m-none-eabi`) and the crate registry (or a
# filled cache). Nothing is published.
#
# Scratch files go to a temporary directory under $TMPDIR, which must be outside
# the repository and is removed on exit. Build output goes there too, unless
# CARGO_TARGET_DIR is set; then it goes to that directory, which is kept, and
# the unpacked crate is built again, not taken from an earlier run.
set -euo pipefail

TARGET=thumbv6m-none-eabi
SIZE_LIMIT=$((10 * 1024 * 1024))
BACKENDS=(floating-point libm-math fixed-point integer-math cordic-math)

MIT_URL=https://opensource.org/license/mit
APACHE_URL=https://www.apache.org/licenses/LICENSE-2.0.txt
# Made on 2026-12-24 from the file at APACHE_URL (11358 bytes, SHA-256
# cfc7749b96f63bd31c3c42b5c471bf756814053e847c10f3eb003417bc523d30): the output
# of `apache_words LICENSE-2.0.txt | sha256sum`.
APACHE_WORDS_SHA256=af4c6942a242f8aabd4125dd1b40bddf0cd268986b7951723fb2e43b03b7436a

# The words of a licence text, one per line, so that whitespace does not count.
# The first line after "APPENDIX:" that starts with "Copyright" is left out: it
# is the one that a project fills in.
apache_words() { # file
    awk '
        { gsub(/[\r\f\v]/, " ") }
        /APPENDIX:/ { appendix = 1 }
        appendix && !filled_in && $1 == "Copyright" { filled_in = 1; next }
        { for (i = 1; i <= NF; i++) print $i }
    ' "$1"
}

usage() {
    sed -n '2,/^set -euo/p' "${BASH_SOURCE[0]}" | sed '$d; s/^# \{0,1\}//'
}

list_only=0
allow_dirty=()
while [ $# -gt 0 ]; do
    case "$1" in
        --list-only) list_only=1 ;;
        --allow-dirty) allow_dirty=(--allow-dirty) ;;
        -h | --help)
            usage
            exit 0
            ;;
        *)
            echo "usage: $0 [--list-only] [--allow-dirty]" >&2
            exit 2
            ;;
    esac
    shift
done

step="setup"
fail() {
    echo "FAIL ($step): $*" >&2
    exit 1
}
# Names the step when a command fails without a message of its own.
trap 'echo "FAIL ($step): command failed: $BASH_COMMAND" >&2' ERR

command -v cargo >/dev/null 2>&1 || fail "'cargo' not found on PATH"
repo_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd -P)"

if [ ${#allow_dirty[@]} -eq 0 ] && git -C "$repo_root" rev-parse --is-inside-work-tree >/dev/null 2>&1; then
    changes="$(git -C "$repo_root" status --porcelain)"
    if [ -n "$changes" ]; then
        printf '%s\n' "$changes" >&2
        fail "the working tree has uncommitted changes; commit them or pass --allow-dirty"
    fi
fi

work="$(mktemp -d "${TMPDIR:-/tmp}/package-check.XXXXXX")"
trap 'rm -rf "$work"' EXIT
work="$(cd "$work" && pwd -P)"
case "$work/" in
    "$repo_root"/*) fail "TMPDIR is inside the repository ($work); point it elsewhere" ;;
esac

# The builds run from other directories, so the target directory must be absolute.
target_dir="${CARGO_TARGET_DIR:-$work/target}"
case "$target_dir" in
    /*) ;;
    *) target_dir="$PWD/$target_dir" ;;
esac
export CARGO_TARGET_DIR="$target_dir"
# Debug info and incremental data take disk space and change no result.
export CARGO_PROFILE_DEV_DEBUG=0 CARGO_INCREMENTAL=0
cd "$repo_root"

step="1/5 package contents"
echo "== $step =="
# Without this, cargo rewrites an out-of-date Cargo.lock in the repository.
cargo metadata --locked --format-version 1 >/dev/null ||
    fail "Cargo.lock cannot be used as it is (see above); if it is out of date, update and commit it"
cargo package --list "${allow_dirty[@]}" >"$work/list.txt"

# Extended regular expressions over the paths of the list.
unwanted='(^|/)(\.gitignore|lcov\.info)$'
unwanted+='|^docs/(BENCHMARK_TRACKING|CONTRIBUTING|FEATURE_SWEEP|STACK_AND_DRAW_CALLS|STACK_DATA_PATHS|API_REVIEW)\.md$'
unwanted+='|^(ROADMAP\.md|deny\.toml)$'
unwanted+='|^(\.github|hardware|scripts|coverage_report|docs/api|docs/assets|docs/changelog\.d)/'

problems=0
# Not in a process substitution: a failure of grep there would be lost.
status=0
grep -E "$unwanted" "$work/list.txt" >"$work/unwanted.txt" || status=$?
[ "$status" -le 1 ] || fail "grep failed with status $status"
while IFS= read -r file; do
    echo "  must not be packaged: $file" >&2
    problems=$((problems + 1))
done <"$work/unwanted.txt"
for file in README.md LICENSE-MIT LICENSE-APACHE docs/CHANGELOG.md docs/MIGRATION.md src/lib.rs; do
    if ! grep -qxF "$file" "$work/list.txt"; then
        echo "  missing from the package: $file" >&2
        problems=$((problems + 1))
    fi
done
for dir in examples tests benches; do
    if ! grep -q "^$dir/.*\.rs$" "$work/list.txt"; then
        echo "  missing from the package: every Rust file under $dir/" >&2
        problems=$((problems + 1))
    fi
done
[ "$problems" -eq 0 ] || fail "$problems problem(s) with the package contents; see 'exclude' in Cargo.toml"
echo "OK: $(wc -l <"$work/list.txt") files listed"
if [ "$list_only" = 1 ]; then
    exit 0
fi

step="2/5 package size"
echo "== $step =="
# The package ID ends in "#0.4.0" or "#name@0.4.0".
version="$(cargo pkgid --locked)"
version="${version##*[#@]}"
name="embedded-charts-$version"
archive="$CARGO_TARGET_DIR/package/$name.crate"
rm -f "$archive"
cargo package --locked --no-verify "${allow_dirty[@]}"
[ -f "$archive" ] || fail "cargo package did not write $archive"
size="$(wc -c <"$archive")"
count="$(tar -tzf "$archive" | wc -l)"
echo "$name.crate: $size bytes, $count files (limit $SIZE_LIMIT bytes)"
[ "$size" -lt "$SIZE_LIMIT" ] || fail "$name.crate is $size bytes, not below $SIZE_LIMIT"

# The licence texts as they are in the .crate, not as they are in the checkout.
for file in LICENSE-APACHE LICENSE-MIT; do
    tar -xzOf "$archive" "$name/$file" >"$work/$file" || fail "$file cannot be read from $name.crate"
done
command -v sha256sum >/dev/null 2>&1 || fail "'sha256sum' not found on PATH"
digest="$(apache_words "$work/LICENSE-APACHE" | sha256sum)"
[ "${digest%% *}" = "$APACHE_WORDS_SHA256" ] ||
    fail "LICENSE-APACHE in $name.crate is not the official Apache License 2.0 text: words are changed, missing or added (only whitespace and the appendix's copyright line may differ). Official text: $APACHE_URL"
grep -q '[^[:space:]]' "$work/LICENSE-MIT" ||
    fail "LICENSE-MIT in $name.crate is empty. Official text: $MIT_URL"
echo "OK: LICENSE-APACHE is the official text, LICENSE-MIT is not empty"

step="3/5 library builds of the unpacked crate"
echo "== $step =="
mkdir "$work/unpacked"
tar -xzf "$archive" -C "$work/unpacked"
crate="$work/unpacked/$name"
# The packaged files carry a fixed, old modification time, so cargo would take
# build output left in a reused CARGO_TARGET_DIR as fresh and compile nothing.
find "$crate" -type f -exec touch {} +

build_lib() { # label, cargo arguments...
    local label="$1"
    shift
    echo "-- $label"
    (cd "$crate" && cargo build --lib "$@") || fail "the unpacked crate does not build with $label"
}
build_lib "default features"
build_lib "all features" --all-features
for backend in "${BACKENDS[@]}"; do
    build_lib "basic-charts,$backend" --no-default-features --features "basic-charts,$backend"
done

step="4/5 host program"
echo "== $step =="
mkdir -p "$work/host/src"
cat >"$work/host/Cargo.toml" <<EOF
[package]
name = "package-check-host"
version = "0.0.0"
edition = "2021"
publish = false

[dependencies]
embedded-charts = { path = '$crate' }
embedded-graphics = { version = "0.8", default-features = false }

[workspace]
EOF
cat >"$work/host/src/main.rs" <<'EOF'
use embedded_charts::prelude::*;
use embedded_graphics::{
    geometry::OriginDimensions, pixelcolor::BinaryColor, primitives::Rectangle, Pixel,
};

const W: u32 = 64;
const H: u32 = 48;

struct Frame([bool; (W * H) as usize]);

impl OriginDimensions for Frame {
    fn size(&self) -> Size {
        Size::new(W, H)
    }
}

impl DrawTarget for Frame {
    type Color = BinaryColor;
    type Error = core::convert::Infallible;

    fn draw_iter<I>(&mut self, pixels: I) -> Result<(), Self::Error>
    where
        I: IntoIterator<Item = Pixel<Self::Color>>,
    {
        for Pixel(p, color) in pixels {
            if (0..W as i32).contains(&p.x) && (0..H as i32).contains(&p.y) {
                self.0[(p.y as u32 * W + p.x as u32) as usize] = color.is_on();
            }
        }
        Ok(())
    }
}

fn main() {
    let mut data: StaticDataSeries<Point2D, 256> = StaticDataSeries::new();
    for i in 0..8u8 {
        data.push(Point2D::new(f32::from(i), f32::from(i * i)))
            .expect("push");
    }
    let chart = LineChart::builder()
        .line_color(BinaryColor::On)
        .build()
        .expect("build");
    let mut frame = Frame([false; (W * H) as usize]);
    let viewport = Rectangle::new(Point::zero(), Size::new(W, H));
    chart
        .draw(&data, chart.config(), viewport, &mut frame)
        .expect("draw");
    let drawn = frame.0.iter().filter(|on| **on).count();
    println!("line chart: {drawn} pixels drawn");
    assert!(drawn > 0, "no pixel was drawn");
}
EOF
(cd "$work/host" && cargo run) || fail "the host program does not build or draws nothing"

step="5/5 bare-metal program without a global allocator"
echo "== $step =="
libdir="$(rustc --print target-libdir --target "$TARGET")"
[ -d "$libdir" ] || fail "target $TARGET is not installed: rustup target add $TARGET"
mkdir -p "$work/bare/src"
cat >"$work/bare/Cargo.toml" <<EOF
[package]
name = "package-check-bare"
version = "0.0.0"
edition = "2021"
publish = false

[dependencies]
embedded-charts = { path = '$crate', default-features = false, features = [
    "no_std", "basic-charts",
] }
embedded-graphics = { version = "0.8", default-features = false }
cortex-m-rt = "0.7"

[workspace]

[profile.release]
panic = "abort"
lto = true
EOF
cat >"$work/bare/memory.x" <<'EOF'
MEMORY
{
  FLASH : ORIGIN = 0x08000000, LENGTH = 512K
  RAM   : ORIGIN = 0x20000000, LENGTH = 64K
}
EOF
cat >"$work/bare/src/main.rs" <<'EOF'
#![no_std]
#![no_main]

use core::hint::black_box;
use embedded_charts::prelude::*;
use embedded_graphics::{
    geometry::OriginDimensions, pixelcolor::BinaryColor, primitives::Rectangle, Pixel,
};

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    loop {}
}

/// Folds the pixels into a number, so that drawing cannot be optimised away.
struct Sink(i32);

impl OriginDimensions for Sink {
    fn size(&self) -> Size {
        Size::new(64, 48)
    }
}

impl DrawTarget for Sink {
    type Color = BinaryColor;
    type Error = core::convert::Infallible;

    fn draw_iter<I>(&mut self, pixels: I) -> Result<(), Self::Error>
    where
        I: IntoIterator<Item = Pixel<Self::Color>>,
    {
        for Pixel(p, _) in pixels {
            self.0 = self.0.wrapping_mul(31).wrapping_add(p.x ^ p.y);
        }
        Ok(())
    }
}

#[cortex_m_rt::entry]
fn main() -> ! {
    let mut data: StaticDataSeries<Point2D, 256> = StaticDataSeries::new();
    for i in 0..8u8 {
        let _ = data.push(Point2D::new(f32::from(i), f32::from(i * i)));
    }
    let mut sink = Sink(0);
    if let Ok(chart) = LineChart::builder().line_color(BinaryColor::On).build() {
        let viewport = Rectangle::new(Point::zero(), Size::new(64, 48));
        let _ = chart.draw(black_box(&data), chart.config(), viewport, &mut sink);
    }
    black_box(sink.0);
    loop {}
}
EOF
# `cargo rustc` passes the linker arguments to the program only.
(cd "$work/bare" && cargo rustc --release --target "$TARGET" -- \
    -C "link-arg=-L$work/bare" -C link-arg=-Tlink.x) ||
    fail "the program without a global allocator does not link for $TARGET"

echo
echo "OK: the package of $name passed all checks"
