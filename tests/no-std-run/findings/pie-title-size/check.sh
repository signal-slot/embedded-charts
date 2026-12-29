#!/usr/bin/env bash
# Builds the small image of image/ (one untitled pie, drawn with
# chart.config()) from a copy of the library and from the same copy with
# pie-title-size.patch applied, looks for the title's text code in it and
# prints the flash sizes (text + data). The image alone decides the exit status.
#
# For information it also prints the sizes of the default and the shield image
# of hardware/frdm-mcxa153 with and without the patch. They do not count: those
# images can be free of text code while the library has the fault, because
# chart-bench passes a constant config without a title.
#
#   check.sh [<library tree>]
#
# <library tree> is another checkout of embedded-charts (default: the one that
# holds this directory). It is only read; all work is done in a scratch
# directory under $TMPDIR, which must be set and is removed afterwards. The
# image, the patch and this script always come from the directory of the script.
#
# Exit status:
#   0  the unpatched library no longer links the text code
#   1  the known fault is there, and the patch still cures it
#   2  wrong usage, or a tool is missing
#   3  build error of the small image
#   5  unexpected result: the patch does not apply or does not cure the fault,
#      the image with a title shows no text code (so the symbols looked for are
#      out of date), or a step of this script failed
set -Eeuo pipefail
export LC_ALL=C
trap 'echo "check.sh: line $LINENO failed" >&2; exit 5' ERR

here=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
target=thumbv8m.main-none-eabi
# Where the image is in a tree; its Cargo.toml names the library relative to it.
crate=tests/no-std-run/findings/pie-title-size/image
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
    CARGO_ENCODED_RUSTFLAGS CARGO_BUILD_RUSTFLAGS "${!CARGO_PROFILE_RELEASE_@}"

scratch=$(mktemp -d "$TMPDIR/pie-title-size.XXXXXX")
trap 'rm -rf "${scratch:?}"' EXIT

# The image's lock file is the one of this checkout; another library tree may
# have other dependencies.
locked=()
[ "$tree" != "$(cd "$here/../../../.." && pwd)" ] || locked=(--locked)

mkdir "$scratch/unpatched"
tar -C "$tree" --exclude=target -cf - Cargo.toml README.md src benches examples |
    tar -C "$scratch/unpatched" -xf -
mkdir -p "$scratch/unpatched/$crate"
cp -r "$here"/image/{Cargo.toml,Cargo.lock,build.rs,memory.x,src} "$scratch/unpatched/$crate"
rustc -V

size_of() {
    local bytes
    bytes=$("$size_tool" --format=berkeley "$1" | awk 'NR == 2 { print $1 + $2 }')
    [[ $bytes =~ ^[1-9][0-9]*$ ]] || return 1
    echo "$bytes"
}

# text_symbols_of <elf>: sets `found` to the text symbols of the program.
text_symbols_of() {
    local all
    all=$("$nm_tool" -C "$1") || return 1
    # A stripped image would look free of text code.
    grep -q 'embedded_charts::' <<<"$all" || return 1
    found=$(grep -E "$text_symbols" <<<"$all" || true)
}

report_text() {
    if [ -z "$found" ]; then
        echo "$1: no Text::draw or mono_font symbols"
    else
        echo "$1 links:"
        # Generic names run to thousands of characters.
        cut -c1-200 <<<"$found" | sed 's/^/    /'
    fi
}

# measure <copy> <name> [cargo options]: builds the small image from <copy>,
# prints its size and sets `found` to its text symbols.
measure() {
    local copy=$1 name=$2 dir=$scratch/target-$1 bytes
    shift 2
    if ! (cd "$scratch/$copy/$crate" &&
        cargo build --release "${locked[@]}" --target "$target" \
            --target-dir "$dir" "$@") >"$scratch/build.log" 2>&1; then
        cat "$scratch/build.log" >&2
        echo "check.sh: build error ($copy, $name)" >&2
        exit 3
    fi
    bytes=$(size_of "$dir/$target/release/pie-title-size")
    echo "$copy $name: $bytes bytes (text + data)"
    text_symbols_of "$dir/$target/release/pie-title-size" || {
        echo "check.sh: cannot read library symbols from the $copy $name" >&2
        exit 5
    }
    report_text "$copy $name"
}

# build_board <copy> <image>: leaves the program in $scratch/<copy>-<image>.elf.
build_board() {
    local copy=$1 image=$2 features=() dir=$scratch/target-$1-$2
    [ "$image" = default ] || features=(--features "$image")
    (cd "$scratch/$copy/hardware/frdm-mcxa153" &&
        cargo build --release --locked --target "$target" --target-dir "$dir" \
            --bin frdm-mcxa153-measure "${features[@]}") >"$scratch/$copy-$image.log" 2>&1 &&
        cp "$dir/$target/release/frdm-mcxa153-measure" "$scratch/$copy-$image.elf"
}

# board_info <copy>: prints what is known of the two board images of <copy>.
# Nothing here changes the exit status.
board_info() {
    local copy=$1 image bytes part pids=()
    for part in chart-bench frdm-mcxa153 frdm-shield; do
        if [ -d "$tree/hardware/$part" ]; then
            mkdir -p "$scratch/$copy/hardware"
            tar -C "$tree" --exclude=target -cf - "hardware/$part" |
                tar -C "$scratch/$copy" -xf - || true
        fi
    done
    for image in default shield; do
        build_board "$copy" "$image" &
        pids+=($!)
    done
    for image in default shield; do
        if wait "${pids[0]}" && bytes=$(size_of "$scratch/$copy-$image.elf") &&
            text_symbols_of "$scratch/$copy-$image.elf"; then
            echo "$copy FRDM $image image: $bytes bytes (text + data)"
            report_text "$copy FRDM $image image"
        else
            tail -n 20 "$scratch/$copy-$image.log" >&2 || true
            echo "$copy FRDM $image image: not measured (information only)"
        fi
        pids=("${pids[@]:1}")
    done
}

# The control: with a title the text code must be there and be recognised.
measure unpatched "image with a title" --features title
if [ -z "$found" ]; then
    echo "check.sh: no text code found even with a title" >&2
    exit 5
fi
measure unpatched "image"
if [ -z "$found" ]; then
    board_info unpatched
    echo "The unpatched library no longer links the text code."
    exit 0
fi

mkdir "$scratch/patched"
tar -C "$scratch/unpatched" --exclude=hardware -cf - . | tar -C "$scratch/patched" -xf -
# The ceiling keeps git from taking a repository above TMPDIR for this copy's
# own, in which case it would silently skip the patch.
if ! (cd "$scratch/patched" && GIT_CEILING_DIRECTORIES=$scratch \
    git apply --verbose "$here/pie-title-size.patch") ||
    cmp -s "$scratch/unpatched/src/chart/pie.rs" "$scratch/patched/src/chart/pie.rs"; then
    echo "check.sh: pie-title-size.patch does not apply" >&2
    exit 5
fi
measure patched "image"
if [ -n "$found" ]; then
    echo "check.sh: the patch no longer cures the fault" >&2
    exit 5
fi
board_info unpatched
board_info patched
echo "Known fault: an untitled pie links text code; the patch removes it."
exit 1
