#!/usr/bin/env bash
# Negative check for the no-alloc-link guard (issue #50): shows that linking
# really fails once an allocator is needed.
#
# The crate is copied (without target/) into a new directory under $TMPDIR, with
# the path to embedded-charts made absolute, and built there for each target:
#
#   unchanged   the copy as it is: must link, and the image of the crate's main
#               binary must have a `main` symbol (without the linker arguments
#               the link succeeds with an empty image).
#   alloc-use   the library's `alloc` feature on, plus a binary that builds
#               AxisScale::Custom(Box<dyn ScaleTransform>): must fail, and the
#               missing global allocator must be the only error. That binary has
#               to say `extern crate alloc` itself to name Box.
#   alloc-only  the library's `alloc` feature on and nothing uses it: the result
#               is printed to show the guard's limits; either a link or the
#               allocator error is accepted, any other failure is not.
#
# The feature is turned on with `--features embedded-charts/alloc`, so nothing
# here depends on how Cargo.toml lists its features.
#
# Usage: check-negative.sh [target...]
# KEEP=1 keeps the copy, its build trees and the logs.
# Needs llvm-nm, rust-nm or nm; exits 2 if there is none.
set -eu
unset CDPATH

DEFAULT_TARGETS="thumbv6m-none-eabi riscv32imac-unknown-none-elf"
CASES="unchanged alloc-use alloc-only"
NO_ALLOCATOR="error: no global memory allocator found but one is required"
USE_BIN=negative_alloc_use

die() {
    echo "error: $*" >&2
    exit 2
}

case "${1:-}" in
    -h|--help) echo "usage: $0 [target...]"; exit 0 ;;
    -*) die "unknown option: $1" ;;
esac
targets=${*:-$DEFAULT_TARGETS}

[ -n "${TMPDIR:-}" ] || die "TMPDIR is not set; the copy and its build trees go there"
[ -d "$TMPDIR" ] || die "TMPDIR is not a directory: $TMPDIR"
NM=$(command -v llvm-nm || command -v rust-nm || command -v nm) || die "no llvm-nm, rust-nm or nm found"

crate=$(cd "$(dirname "$0")" && pwd -P)
repo=$(cd "$crate/../.." && pwd -P)
case "$repo" in
    *'"'*|*\\*) die "cannot write this repository path into TOML: $repo" ;;
esac

# Settings from the caller would replace the linker arguments of
# .cargo/config.toml or move the build trees.
unset RUSTFLAGS CARGO_ENCODED_RUSTFLAGS CARGO_TARGET_DIR CARGO_BUILD_TARGET_DIR
export CARGO_TERM_COLOR=never

work=$(mktemp -d "$(cd "$TMPDIR" && pwd -P)/no-alloc-negative.XXXXXX")
pids=()
cleanup() {
    [ "${#pids[@]}" -eq 0 ] || kill "${pids[@]}" 2>/dev/null || true
    if [ -n "${KEEP:-}" ]; then
        echo "kept: $work"
    else
        rm -rf "$work"
    fi
}
trap cleanup EXIT
trap 'exit 130' INT
trap 'exit 143' TERM

copy="$work/crate"
mkdir "$copy"
for entry in "$crate"/* "$crate"/.[!.]*; do
    [ -e "$entry" ] || continue
    [ "$(basename "$entry")" != target ] || continue
    cp -R "$entry" "$copy/"
done

# Point the copy at this repository, and check that the edit applied.
manifest=$(cat "$copy/Cargo.toml")
relative='path[[:space:]]*=[[:space:]]*"\.\./\.\."'
[[ $manifest =~ $relative ]] || die "no 'path = \"../..\"' in Cargo.toml: cannot make the dependency path absolute"
old=${BASH_REMATCH[0]}
new="path = \"$repo\""
printf '%s\n' "${manifest//"$old"/"$new"}" >"$copy/Cargo.toml"
grep -F -q "$new" "$copy/Cargo.toml" || die "the dependency path edit did not apply"

# The binary of the alloc-use case. Cargo discovers it in src/bin/; it is only
# added to that case's own copy.
[ ! -e "$copy/src/bin/$USE_BIN.rs" ] || die "src/bin/$USE_BIN.rs already exists"
for c in $CASES; do
    cp -R "$copy" "$work/$c"
done
mkdir -p "$work/alloc-use/src/bin"
cat >"$work/alloc-use/src/bin/$USE_BIN.rs" <<'EOF'
#![no_std]
#![no_main]

extern crate alloc;

#[path = "../common.rs"]
mod common;

use alloc::boxed::Box;
use core::hint::black_box;
use embedded_charts::axes::{AxisScale, LinearScale, ScaleConfig, ScaleTransform};

#[cfg_attr(target_arch = "arm", cortex_m_rt::entry)]
#[cfg_attr(target_arch = "riscv32", riscv_rt::entry)]
fn main() -> ! {
    if let Ok(linear) = LinearScale::new(black_box(ScaleConfig::new(0.0, 10.0))) {
        let boxed: Box<dyn ScaleTransform> = Box::new(linear);
        let scale = AxisScale::Custom(boxed);
        let _ = black_box(scale.transform(black_box(5.0)));
    }
    loop {
        core::hint::spin_loop();
    }
}
EOF

# Builds one case for one target, with its own target directory. The exit status
# and output are left in $work/logs.
build() {
    local c=$1 t=$2 status=0
    local args=(build --release --target "$t" --target-dir "$work/target/$c-$t")
    case "$c" in
        alloc-use) args+=(--features embedded-charts/alloc --bin "$USE_BIN") ;;
        alloc-only) args+=(--features embedded-charts/alloc) ;;
    esac
    (cd "$work/$c" && exec cargo "${args[@]}") >"$work/logs/$c-$t.log" 2>&1 || status=$?
    echo "$status" >"$work/logs/$c-$t.status"
}

# True if the log reports the missing allocator and no other error. Cargo's own
# "could not compile" summary counts the errors of each failed binary.
only_allocator_error() {
    local log=$1 line found=1
    while IFS= read -r line; do
        case "$line" in
            "$NO_ALLOCATOR"*) found=0 ;;
            'error: could not compile '*' due to 1 previous error'*) ;;
            error*) return 1 ;;
        esac
    done <"$log"
    return "$found"
}

# True if the image holds the program; otherwise says why. A link without the
# linker script succeeds, but keeps no code.
has_code() {
    local syms
    [ -f "$1" ] || { echo "error: empty image: $1 was not built"; return 1; }
    [ -s "$1" ] || { echo "error: empty image: $1 has 0 bytes"; return 1; }
    syms=$("$NM" "$1") || { echo "error: $NM cannot read $1"; return 1; }
    grep ' T main$' >/dev/null <<<"$syms" ||
        { echo "error: empty image: $1 has no 'T main' symbol; was the linker script applied?"; return 1; }
}

show_log() {
    echo "--- last lines of $1 ---"
    tail -n 30 "$1"
    echo "--- end ---"
}

mkdir "$work/logs"
echo "building $CASES for: $targets"
# Fetch once, so that the parallel builds do not queue on the download lock.
(cd "$work/unchanged" && cargo fetch) >"$work/logs/fetch.log" 2>&1 ||
    { show_log "$work/logs/fetch.log" >&2; die "cargo fetch failed"; }
for t in $targets; do
    for c in $CASES; do
        build "$c" "$t" &
        pids+=($!)
    done
done
wait "${pids[@]}"
pids=()

main_bin=$(sed -n 's/^name *= *"\(.*\)"/\1/p' "$crate/Cargo.toml" | head -n 1)
failed=0
fail() {
    echo "FAIL $1" >&2
    show_log "$2" >&2
    failed=1
}

for t in $targets; do
    log="$work/logs/unchanged-$t.log"
    if [ "$(cat "$work/logs/unchanged-$t.status")" -ne 0 ]; then
        fail "$t unchanged: the copy does not link" "$log"
    elif ! has_code "$work/target/unchanged-$t/$t/release/$main_bin" >>"$log"; then
        fail "$t unchanged: links, but the image is empty" "$log"
    else
        echo "ok   $t unchanged: links"
    fi

    log="$work/logs/alloc-use-$t.log"
    if [ "$(cat "$work/logs/alloc-use-$t.status")" -eq 0 ]; then
        fail "$t alloc-use: linked, so the guard does not detect the allocation" "$log"
    elif only_allocator_error "$log"; then
        echo "ok   $t alloc-use: does not link"
        echo "     $(grep -F -m 1 "$NO_ALLOCATOR" "$log")"
    else
        fail "$t alloc-use: failed, but not only for the missing allocator" "$log"
    fi

    log="$work/logs/alloc-only-$t.log"
    if [ "$(cat "$work/logs/alloc-only-$t.status")" -eq 0 ]; then
        echo "note $t alloc-only: links; the guard sees alloc only once it is used"
    elif only_allocator_error "$log"; then
        echo "note $t alloc-only: does not link; the feature alone trips the guard, used or not"
        echo "     $(grep -F -m 1 "$NO_ALLOCATOR" "$log")"
    else
        fail "$t alloc-only: failed, but not only for the missing allocator" "$log"
    fi
done

[ "$failed" -eq 0 ] || exit 1
echo "negative check passed for: $targets"
