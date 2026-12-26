#!/usr/bin/env bash
# Builds the default and the shield image of hardware/frdm-mcxa153 from a copy
# of the library and from the same copy with pie-title-size.patch applied,
# prints the four flash sizes (text + data) and looks for the text code in the
# default image.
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
#      or a step of this script failed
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

# build <copy> <image>: leaves the program in $scratch/<copy>-<image>.elf.
build() {
    local copy=$1 image=$2 features=() dir=$scratch/target-$1-$2
    [ "$image" = default ] || features=(--features "$image")
    if ! (cd "$scratch/$copy/hardware/frdm-mcxa153" &&
        cargo build --release --locked --target "$target" --target-dir "$dir" \
            "${features[@]}") >"$scratch/build.log" 2>&1; then
        cat "$scratch/build.log" >&2
        echo "check.sh: build error ($copy, $image image)" >&2
        exit 3
    fi
    cp "$dir/$target/release/frdm-mcxa153-measure" "$scratch/$copy-$image.elf"
}

print_size() {
    local bytes
    bytes=$("$size_tool" --format=berkeley "$scratch/$1-$2.elf" |
        awk 'NR == 2 { print $1 + $2 }')
    [[ $bytes =~ ^[1-9][0-9]*$ ]]
    echo "$1 $2 image: $bytes bytes (text + data)"
}

# Sets `found` to the text symbols of the default image of <copy>.
text_code() {
    local all
    all=$("$nm_tool" -C "$scratch/$1-default.elf")
    # A stripped image would look free of text code.
    grep -q 'embedded_charts::' <<<"$all" || {
        echo "check.sh: no library symbols in the $1 default image" >&2
        exit 5
    }
    found=$(grep -E "$text_symbols" <<<"$all" || true)
    if [ -z "$found" ]; then
        echo "$1 default image: no Text::draw or mono_font symbols"
    else
        echo "$1 default image links:"
        echo "    ${found//$'\n'/$'\n'    }"
    fi
}

build unpatched default
build unpatched shield
print_size unpatched default
print_size unpatched shield
text_code unpatched
if [ -z "$found" ]; then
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
build patched default
build patched shield
print_size patched default
print_size patched shield
text_code patched
if [ -n "$found" ]; then
    echo "check.sh: the patch no longer cures the fault" >&2
    exit 5
fi
echo "Known fault: the default image links text code; the patch removes it."
exit 1
