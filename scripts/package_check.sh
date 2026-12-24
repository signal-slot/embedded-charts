#!/usr/bin/env bash
# Package check: tests the crate as a crates.io user gets it.
#
#   1  contents   `cargo package --list` holds no internal file, and holds the
#                 README, licences, changelog, migration guide, sources,
#                 examples, tests and benches
#   2  size and   the .crate file is below 10 MiB, its LICENSE-APACHE is the
#      licences   official text (whitespace and the appendix's copyright line
#                 aside) and its LICENSE-MIT is not empty
#   3  builds     the unpacked library builds with default features, all
#                 features, and basic-charts with each math backend
#   4  host       a program outside the repository draws a line chart
#   5  bare metal a no_std program without a global allocator links for
#                 thumbv6m-none-eabi
#
# Nothing is published. The unpacked crate and the programs are built outside
# the repository, and the repository's files (Cargo.lock included) are not
# changed: a Cargo.lock that does not match Cargo.toml fails the check.
#
# Usage: scripts/package_check.sh [--list-only] [--allow-dirty]
#   --list-only    run step 1 only
#   --allow-dirty  package uncommitted changes too
# Env: CARGO_TARGET_DIR  target dir, kept (default: in the scratch directory);
#                        the unpacked crate is built again, not taken from an
#                        earlier run
#      TMPDIR            parent of the scratch directory, outside the
#                        repository (default: /tmp)
# Needs: sha256sum for step 2, the thumbv6m-none-eabi target for step 5.
# Exit status: 0 passed, 2 usage error, other: failed, with a FAIL (step) line.
set -euo pipefail

THUMB=thumbv6m-none-eabi
MAX_BYTES=$((10 * 1024 * 1024))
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
    echo "usage: $0 [--list-only] [--allow-dirty]" >&2
    exit 2
}

list_only=0
allow_dirty=()
for arg in "$@"; do
    case "$arg" in
        --list-only) list_only=1 ;;
        --allow-dirty) allow_dirty=(--allow-dirty) ;;
        *) usage ;;
    esac
done

step=setup
fail() {
    echo "FAIL ($step): $1" >&2
    exit 1
}
# Commands that fail under `set -e` get the same line.
trap 'status=$?; echo "FAIL ($step): command failed with status $status" >&2' ERR

repo=$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd -P)
# A relative CARGO_TARGET_DIR is relative to the caller's directory, and the
# builds below run elsewhere.
if [ -n "${CARGO_TARGET_DIR:-}" ]; then
    case "$CARGO_TARGET_DIR" in
        /*) ;;
        *) CARGO_TARGET_DIR="$PWD/$CARGO_TARGET_DIR" ;;
    esac
fi
parent=$(cd "${TMPDIR:-/tmp}" && pwd -P) || fail "TMPDIR is not a directory"
case "$parent/" in
    "$repo"/*) fail "TMPDIR ($parent) is inside the repository" ;;
esac
work=$(mktemp -d "$parent/package_check.XXXXXX")
trap 'rm -rf "$work"' EXIT
export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-$work/target}"
# Debug info and incremental data take disk space and change no result.
export CARGO_PROFILE_DEV_DEBUG=0 CARGO_INCREMENTAL=0
cd "$repo"

step="1/5 package contents"
echo "== $step =="
# Without this, cargo rewrites an out-of-date Cargo.lock in the repository.
cargo metadata --locked --format-version 1 >/dev/null ||
    fail "Cargo.lock cannot be used as it is (see above); if it is out of date, update and commit it"
cargo package --list "${allow_dirty[@]}" >"$work/list.txt"

# Extended regular expressions over the paths of the list.
unwanted='(^|/)\.gitignore$'
unwanted+='|^(\.github|hardware|scripts|coverage_report|docs/api|docs/assets)/'
unwanted+='|^(lcov\.info|deny\.toml|ROADMAP\.md)$'
unwanted+='|^docs/(API_REVIEW|BENCHMARK_TRACKING|CONTRIBUTING|FEATURE_SWEEP|STACK_AND_DRAW_CALLS|STACK_DATA_PATHS)\.md$'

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
        echo "  missing from the package: $dir/" >&2
        problems=$((problems + 1))
    fi
done
[ "$problems" -eq 0 ] ||
    fail "$problems problem(s) with the package contents; see 'exclude' in Cargo.toml"
echo "OK: $(wc -l <"$work/list.txt") files listed"
if [ "$list_only" -eq 1 ]; then
    exit 0
fi

step="2/5 package size"
echo "== $step =="
id=$(cargo pkgid --locked)
name="embedded-charts-${id##*[#@]}"
# Steps 3 to 5 build the unpacked crate, so cargo's own verify build is skipped.
cargo package --locked --no-verify "${allow_dirty[@]}"
archive="$CARGO_TARGET_DIR/package/$name.crate"
bytes=$(wc -c <"$archive")
[ "$bytes" -lt "$MAX_BYTES" ] || fail "$name.crate is $bytes bytes, not below $MAX_BYTES"
echo "OK: $name.crate is $bytes bytes (limit $MAX_BYTES)"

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
    local label=$1
    shift
    echo "-- $label"
    (cd "$crate" && cargo build --lib "$@") ||
        fail "the unpacked crate does not build with $label"
}
build_lib "default features"
build_lib "all features" --all-features
for backend in "${BACKENDS[@]}"; do
    build_lib "basic-charts,$backend" --no-default-features --features "basic-charts,$backend"
done

# new_program <name> <dependency settings>: an empty program outside the
# repository that depends on the unpacked crate. It resolves its dependencies
# afresh, as a new user's program does.
new_program() {
    mkdir -p "$work/$1/src"
    cat >"$work/$1/Cargo.toml" <<EOF
[package]
name = "$1"
version = "0.0.0"
edition = "2021"
publish = false

[dependencies]
embedded-charts = { path = "$crate"$2 }
embedded-graphics = "0.8"

[workspace]
EOF
}

step="4/5 host program"
echo "== $step =="
new_program package-check-host ""
cat >"$work/package-check-host/src/main.rs" <<'EOF'
use embedded_charts::prelude::*;
use embedded_graphics::{geometry::OriginDimensions, pixelcolor::Rgb565, Pixel};

const SIDE: u32 = 64;

/// Counts the pixels drawn in the line colour.
struct Counter(usize);

impl OriginDimensions for Counter {
    fn size(&self) -> Size {
        Size::new(SIDE, SIDE)
    }
}

impl DrawTarget for Counter {
    type Color = Rgb565;
    type Error = core::convert::Infallible;

    fn draw_iter<I>(&mut self, pixels: I) -> Result<(), Self::Error>
    where
        I: IntoIterator<Item = Pixel<Rgb565>>,
    {
        self.0 += pixels.into_iter().filter(|p| p.1 == Rgb565::BLUE).count();
        Ok(())
    }
}

fn main() -> ChartResult<()> {
    let data = data_points![(0.0, 10.0), (1.0, 20.0), (2.0, 15.0), (3.0, 25.0)];
    let chart = LineChart::builder().line_color(Rgb565::BLUE).build()?;
    let mut display = Counter(0);
    let viewport = Rectangle::new(Point::zero(), Size::new(SIDE, SIDE));
    chart.draw(&data, chart.config(), viewport, &mut display)?;
    println!("line chart: {} pixels drawn", display.0);
    assert!(display.0 > 0, "the line chart drew nothing");
    Ok(())
}
EOF
(cd "$work/package-check-host" && cargo run) ||
    fail "the host program does not build or draws nothing"

step="5/5 bare-metal program without a global allocator"
echo "== $step =="
if command -v rustup >/dev/null &&
    ! rustup target list --installed | grep -x "$THUMB" >/dev/null; then
    fail "the $THUMB target is missing; add it with: rustup target add $THUMB"
fi
new_program package-check-thumb ', default-features = false, features = ["basic-charts", "no_std"]'
cat >"$work/package-check-thumb/src/main.rs" <<'EOF'
#![no_std]
#![no_main]

use core::hint::black_box;
use embedded_charts::prelude::*;
use embedded_graphics::{geometry::OriginDimensions, pixelcolor::Rgb565, Pixel};

struct Sink;

impl OriginDimensions for Sink {
    fn size(&self) -> Size {
        Size::new(64, 64)
    }
}

impl DrawTarget for Sink {
    type Color = Rgb565;
    type Error = core::convert::Infallible;

    fn draw_iter<I>(&mut self, pixels: I) -> Result<(), Self::Error>
    where
        I: IntoIterator<Item = Pixel<Rgb565>>,
    {
        pixels.into_iter().for_each(|p| {
            black_box(p);
        });
        Ok(())
    }
}

/// Draws a chart, so that the linker has to keep the drawing code.
fn draw() -> ChartResult<()> {
    let mut data: StaticDataSeries<Point2D, 256> = StaticDataSeries::new();
    data.push(Point2D::new(0.0, black_box(1.0)))?;
    data.push(Point2D::new(1.0, black_box(2.0)))?;
    let chart = LineChart::builder().line_color(Rgb565::BLUE).build()?;
    let viewport = Rectangle::new(Point::zero(), Size::new(64, 64));
    chart.draw(&data, chart.config(), viewport, &mut Sink)
}

#[no_mangle]
pub extern "C" fn _start() -> ! {
    let _ = black_box(draw());
    loop {}
}

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    loop {}
}
EOF
(cd "$work/package-check-thumb" && cargo build --release --target "$THUMB") ||
    fail "the bare-metal program does not link for $THUMB"

echo
echo "OK: the package of $name passed all checks"
