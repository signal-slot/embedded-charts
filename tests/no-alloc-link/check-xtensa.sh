#!/usr/bin/env bash
# Link guard for the ESP32 (xtensa-esp32-none-elf), opt-in: it is in no other
# script's default targets and in no workflow.
#
# Builds every guard binary (src/main.rs and src/bin/) with core only and no
# global allocator, and fails unless each image exists, has text and has
# embedded_charts symbols (platform_render, if present, also symbols of
# platform::esp32). Without the linker script the link succeeds with an empty
# image, so a successful build alone proves nothing. Then, in a scratch copy, it
# shows that an added allocation makes the link fail.
#
# The images are for linking only: nothing sets up a stack or .bss, so they
# cannot run.
#
# Usage: check-xtensa.sh [--selftest]
#   --selftest  shows that an empty image and a missing binary are reported
#
# Needs the `esp` toolchain (espup) with its gcc linker on PATH
# (. ~/export-esp.sh).
# Build tree: target/xtensa, or $CARGO_TARGET_DIR/xtensa. Scratch copies go
# under $TMPDIR (the repository's target/ if it is unset).
# Exit status: 0 passed, 1 failed, 2 not run (bad argument or missing tool).
set -euo pipefail

TARGET=xtensa-esp32-none-elf
GCC=xtensa-esp32-elf-gcc
NM=xtensa-esp32-elf-nm
SIZE=xtensa-esp32-elf-size
ALLOC_ERROR="no global memory allocator found but one is required"

usage="usage: $0 [--selftest]"
selftest=0
for arg in "$@"; do
    case "$arg" in
        --selftest) selftest=1 ;;
        -h|--help) echo "$usage"; exit 0 ;;
        *) echo "unknown argument: $arg" >&2; echo "$usage" >&2; exit 2 ;;
    esac
done

missing=0
if ! rustc +esp -V >/dev/null 2>&1; then
    echo "missing: the Rust toolchain 'esp' (install it with espup)" >&2
    missing=1
fi
for tool in "$GCC" "$NM" "$SIZE"; do
    if ! command -v "$tool" >/dev/null 2>&1; then
        echo "missing: $tool on PATH (. ~/export-esp.sh)" >&2
        missing=1
    fi
done
if [ "$missing" -ne 0 ]; then
    echo "NOT RUN: the Xtensa link check did not run, this is not a pass" >&2
    exit 2
fi

# A relative CARGO_TARGET_DIR is relative to the caller's directory.
target_base=""
if [ -n "${CARGO_TARGET_DIR:-}" ]; then
    mkdir -p "$CARGO_TARGET_DIR"
    target_base=$(cd "$CARGO_TARGET_DIR" && pwd)
fi
scratch_base=""
if [ -n "${TMPDIR:-}" ]; then
    mkdir -p "$TMPDIR"
    scratch_base=$(cd "$TMPDIR" && pwd)
fi

# cargo and rustup find their settings from the current directory.
cd "$(dirname "${BASH_SOURCE[0]}")"
crate=$(pwd)
root=$(cd ../.. && pwd)
target_dir="${target_base:-$crate/target}/xtensa"

# Not below the crate: cargo would read its .cargo/config.toml a second time.
scratch_base=${scratch_base:-$root/target}
mkdir -p "$scratch_base"
scratch=$(mktemp -d "$scratch_base/check-xtensa.XXXXXX")
trap 'rm -rf "${scratch:?}"' EXIT

# Binary names: the package's main binary plus everything in src/bin.
main_bin=$(sed -n 's/^name *= *"\(.*\)"/\1/p' Cargo.toml | head -n 1)
bins=("$main_bin")
for f in src/bin/*.rs src/bin/*/main.rs; do
    [ -e "$f" ] || continue
    case "$f" in
        */main.rs) bins+=("$(basename "$(dirname "$f")")") ;;
        *) bins+=("$(basename "$f" .rs)") ;;
    esac
done

# build <target dir> <build-std crates> [cargo argument...], in the current dir.
build() {
    local dir=$1 std=$2
    shift 2
    cargo +esp build -Z "build-std=$std" --release --target "$TARGET" \
        --target-dir "$dir" "$@"
}

# check_images <release dir> <binary>...: one line per binary with its text size
# and symbol count; fails if any image is missing or lacks text or symbols.
check_images() {
    local dir=$1 status=0 b elf text count listing="$scratch/listing"
    shift
    for b in "$@"; do
        elf="$dir/$b"
        if [ ! -f "$elf" ]; then
            echo "FAIL $b: image is missing ($elf)"
            status=1
            continue
        fi
        if ! "$SIZE" -A "$elf" >"$listing"; then
            echo "FAIL $b: $SIZE cannot read the image"
            status=1
            continue
        fi
        text=$(awk '$1 == ".text" { print $2 }' "$listing")
        if ! "$NM" -C "$elf" >"$listing"; then
            echo "FAIL $b: $NM cannot read the image"
            status=1
            continue
        fi
        count=$(grep -c -F 'embedded_charts::' "$listing" || true)
        echo "     $b: text ${text:-0} bytes, $count embedded_charts symbols"
        if [ "${text:-0}" -eq 0 ]; then
            echo "FAIL $b: image has no text"
            status=1
        fi
        if [ "$count" -eq 0 ]; then
            echo "FAIL $b: image has no embedded_charts symbols"
            status=1
        fi
        if [ "$b" = platform_render ] &&
            ! grep -q -F 'embedded_charts::platform::esp32::' "$listing"; then
            echo "FAIL $b: image has no symbols of platform::esp32"
            status=1
        fi
    done
    return "$status"
}

# A copy of the crate, without build trees, that uses this repository's library.
copy_crate() {
    local dest=$1
    mkdir -p "$dest"
    cp -R Cargo.toml Cargo.lock build.rs .cargo src "$dest/"
    sed -i.orig "s|path = \"\\.\\./\\.\\.\"|path = \"$root\"|" "$dest/Cargo.toml"
    if ! grep -q -F "path = \"$root\"" "$dest/Cargo.toml"; then
        echo "FAIL: cannot point the scratch copy at the library" >&2
        exit 1
    fi
}

run_selftest() {
    local copy="$scratch/copy" dir="$scratch/target" out="$scratch/report" status=0
    local release="$dir/$TARGET/release"
    copy_crate "$copy"

    echo "== control: the unchanged copy gives a good image"
    (cd "$copy" && build "$dir" core --bin "$main_bin")
    if ! check_images "$release" "$main_bin"; then
        echo "FAIL selftest: a good image is reported as bad" >&2
        status=1
    fi

    echo "== empty image: the copy links without the linker script"
    sed -i.orig '/rustc-link-arg-bins=-Txtensa-link\.x/d' "$copy/build.rs"
    if grep -q 'rustc-link-arg-bins=-Txtensa-link' "$copy/build.rs"; then
        echo "FAIL selftest: cannot remove the linker script from the copy" >&2
        return 1
    fi
    (cd "$copy" && build "$dir" core --bin "$main_bin")
    if check_images "$release" "$main_bin" >"$out"; then
        echo "FAIL selftest: an empty image passes" >&2
        status=1
    fi
    cat "$out"
    for want in "image has no text" "image has no embedded_charts symbols"; do
        if ! grep -q -F "FAIL $main_bin: $want" "$out"; then
            echo "FAIL selftest: not reported: $want" >&2
            status=1
        fi
    done

    echo "== missing binary"
    if check_images "$release" no_such_binary >"$out"; then
        echo "FAIL selftest: a missing binary passes" >&2
        status=1
    fi
    cat "$out"
    if ! grep -q -F "FAIL no_such_binary: image is missing" "$out"; then
        echo "FAIL selftest: not reported: missing image" >&2
        status=1
    fi

    if [ "$status" -eq 0 ]; then
        echo "ok   selftest: an empty image and a missing binary are reported"
    fi
    return "$status"
}

run_check() {
    local release="$target_dir/$TARGET/release" b status=0

    echo "== $TARGET: build ${#bins[@]} binaries with core only"
    mkdir -p "$target_dir"
    # Two checks at once would overwrite each other's programs and logs.
    exec 9>"$target_dir/lock"
    flock 9
    # So that an image left by an earlier run cannot pass for this one.
    for b in "${bins[@]}"; do rm -f "${release:?}/${b:?}"; done
    if ! build "$target_dir" core --bins; then
        echo "FAIL: the guard does not build" >&2
        return 1
    fi
    if check_images "$release" "${bins[@]}"; then
        echo "ok   all ${#bins[@]} images linked and have embedded_charts symbols"
    else
        status=1
    fi

    local copy="$scratch/copy" dir="$scratch/target" log="$scratch/negative.log"
    local image="$scratch/target/$TARGET/release/$main_bin"
    copy_crate "$copy"
    echo "== negative control: $main_bin with core,alloc and no allocation must link"
    if ! (cd "$copy" && build "$dir" core,alloc --bin "$main_bin") ||
        ! check_images "$dir/$TARGET/release" "$main_bin"; then
        echo "FAIL: the unchanged copy does not link" >&2
        return 1
    fi

    echo "== negative case: $main_bin with an added Box::new must not link"
    sed -i.orig '/^fn main() -> ! {$/a\
    ::core::hint::black_box(::alloc::boxed::Box::new(::core::hint::black_box(0u32)));
' "$copy/src/main.rs"
    echo 'extern crate alloc;' >>"$copy/src/main.rs"
    if [ "$(grep -c -F 'Box::new' "$copy/src/main.rs")" -ne 1 ]; then
        echo "FAIL: cannot add the allocation to src/main.rs" >&2
        return 1
    fi
    rm -f "${image:?}"
    if (cd "$copy" && build "$dir" core,alloc --bin "$main_bin" --color never) >"$log" 2>&1; then
        cat "$log"
        echo "FAIL: an allocation links without an allocator" >&2
        status=1
    elif ! grep -q "^error: $ALLOC_ERROR" "$log" ||
        grep '^error' "$log" |
        grep -v -e "^error: $ALLOC_ERROR" -e '^error: could not compile' >/dev/null; then
        cat "$log"
        echo "FAIL: the build with an allocation failed for another reason" >&2
        status=1
    else
        grep "^error: $ALLOC_ERROR" "$log"
        echo "ok   the added allocation makes the link fail"
    fi
    return "$status"
}

# Not `if run_...`: that would switch off `set -e` inside the functions.
if [ "$selftest" -eq 1 ]; then
    run_selftest
else
    run_check
fi
