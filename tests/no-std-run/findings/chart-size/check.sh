#!/usr/bin/env bash
# Shows how much flash a plain line, scatter and stacked line chart takes
# without and with the two patches of this directory, and that the patches do not
# change a picture. The stacked line chart is fixed in the library and has no
# patch; its image shows when the fault comes back. The images are
# thumbv6m-none-eabi code and run on QEMU mps2-an385, a Cortex-M3 running
# Cortex-M0 code. That is not an on-board result.
#
#   check.sh [--backend <name>]... [<commit>]
#
# <commit> is the library to check (default: HEAD). Its committed tree is copied
# twice, and only the second copy gets the patches. The working tree is only
# read. The images themselves always come from the files next to this script.
# Without --backend only floating-point is built; "--backend all" builds all
# five maths backends.
#
# Scratch files go to a new directory under $TMPDIR, else under target/ here,
# which is removed at the end. RUN_TIMEOUT: seconds for one emulator run
# (default 60). QEMU_SYSTEM_ARM: another qemu-system-arm.
#
# Exit status:
#   0  the library is fixed: no plain chart links the code listed below
#   1  a fault is still there, and its patch removes it without changing a
#      picture
#   2  wrong usage, or a tool is missing
#   3  build error
#   4  an emulator run timed out
#   5  unexpected result: a patch does not apply to a tree that has the fault, or
#      does not help; the stacked line chart links the sort again; a picture
#      changed, is empty or is missing; or a step of this script failed
set -Eeuo pipefail
export LC_ALL=C
trap 'echo "check.sh: line $LINENO failed" >&2; exit 5' ERR

here=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
crate=tests/no-std-run/findings/chart-size
target=thumbv6m-none-eabi
all=(floating-point libm-math fixed-point integer-math cordic-math)

# Images with a size goal. The patterns are parts of mangled symbol names that a
# plain chart must not have; "4axes" is the module `axes`. A chart without a
# patch is fixed in the library, and is an unexpected result if it links them.
charts=(line scatter stacked_lines)
declare -A patches=(
    [line]=01-line-point-map
    [scatter]=02-scatter-unused-code
)
declare -A sources=(
    [line]=src/chart/line.rs
    [scatter]=src/chart/scatter.rs
    [stacked_lines]=src/chart/stacked.rs
)
declare -A unused=(
    [line]='9mono_font|4axes'
    [scatter]='20draw_with_collisions|19draw_dashed_segment|12clip_segment|20calculate_point_size|21calculate_point_color'
    [stacked_lines]='5slice4sort'
)
# The pictures of the image `options`
options=(line-axes-grid line-smooth line-fill line-markers line-all
    scatter-axes-grid scatter-connections scatter-dashed scatter-size-linear
    scatter-size-log scatter-color-value scatter-color-index scatter-collisions
    stacked-steep stacked-flat stacked-three)

die() {
    echo "check.sh: $*" >&2
    exit 2
}

backends=()
commit=
while [ $# -gt 0 ]; do
    case $1 in
        --backend)
            if [ "${2-}" = all ]; then
                backends+=("${all[@]}")
            elif [ $# -ge 2 ] && [[ " ${all[*]} " == *" $2 "* ]]; then
                backends+=("$2")
            else
                die "--backend needs 'all' or one of: ${all[*]}"
            fi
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
[ "${#backends[@]}" -gt 0 ] || backends=(floating-point)
limit=${RUN_TIMEOUT:-60}
[[ $limit =~ ^[1-9][0-9]*$ ]] || die "RUN_TIMEOUT is not a positive number"

# find_tool <name>: from the system, else from rustup's llvm-tools
find_tool() {
    local name
    for name in "$1" "llvm-$1" "rust-$1"; do
        if command -v "$name"; then return; fi
    done
    name=$(find "$(rustc --print sysroot)" -name "llvm-$1" -type f | sed -n 1p)
    [ -n "$name" ] || return 1
    echo "$name"
}
command -v cargo >/dev/null || die "cargo not found"
nm=$(find_tool nm) || die "no nm (binutils, or rustup component add llvm-tools)"
size=$(find_tool size) || die "no size (binutils, or rustup component add llvm-tools)"
qemu=${QEMU_SYSTEM_ARM:-qemu-system-arm}
"$qemu" -machine help 2>/dev/null | grep '^mps2-an385 ' >/dev/null ||
    die "$qemu does not run or has no mps2-an385 machine (Debian/Ubuntu: qemu-system-arm)"
rustc --print target-libdir --target "$target" | xargs test -d ||
    die "no Rust target $target (rustup target add $target)"
root=$(git -C "$here" rev-parse --show-toplevel) || die "not in a git repository"
rev=$(git -C "$root" rev-parse --verify --quiet "${commit:-HEAD}^{commit}") ||
    die "no commit '${commit:-HEAD}'"

base=${TMPDIR:-$here/target}
mkdir -p "$base"
work=$(mktemp -d "$base/chart-size.XXXXXX")
trap 'rm -rf "$work"' EXIT

# Settings from outside that would change what is built or where
unset CARGO_BUILD_TARGET CARGO_TARGET_DIR RUSTFLAGS CARGO_ENCODED_RUSTFLAGS \
    CARGO_BUILD_RUSTFLAGS "${!CARGO_PROFILE_RELEASE_@}"

unexpected=0
fail() {
    echo "FAIL  $*"
    unexpected=1
}

# The library may have other dependencies in another commit.
locked=()
[ -n "$commit" ] || locked=(--locked)
for tree in without with; do
    mkdir "$work/$tree"
    git -C "$root" archive "$rev" | tar -x -C "$work/$tree"
    # The images of this script, at their place in the tree: all Cargo.toml
    # files stay inside the tree.
    rm -rf "${work:?}/$tree/$crate"
    mkdir -p "$work/$tree/$crate"
    cp -r "$here"/{Cargo.toml,Cargo.lock,build.rs,memory.x,src} "$work/$tree/$crate"
done

# apply <tree> <chart> [git apply options]; the ceiling keeps git from taking the
# copy for a part of the repository around it
apply() {
    local tree=$1 chart=$2
    shift 2
    (cd "$work/$tree" && GIT_CEILING_DIRECTORIES=$work \
        git apply "$@" "$here/${patches[$chart]}.patch") 2>>"$work/apply.log"
}

echo "Library ${rev:0:12}, $(rustc --version), $target"
declare -A state
for chart in "${charts[@]}"; do
    [ -n "${patches[$chart]-}" ] || continue
    if apply with "$chart"; then
        state[$chart]=applied
    elif apply without "$chart" --reverse --check; then
        state[$chart]="already in the library"
    else
        state[$chart]=conflicts
    fi
    echo "Patch ${patches[$chart]}: ${state[$chart]}"
done

# build <tree> <image> <backend>
build() {
    local tree=$1 image=$2 features=$3 out=$work/$1.$2.$3
    [ "$image" = empty ] || features+=,$image
    if ! (cd "$work/$tree/$crate" && CARGO_TERM_COLOR=never cargo build --release "${locked[@]}" \
        --target "$target" --target-dir "$work/$tree/target" --features "$features" \
        --bin "$image") >"$work/build.log" 2>&1; then
        cat "$work/build.log" >&2
        echo "check.sh: build error ($tree patches, $image, ${features%%,*})" >&2
        exit 3
    fi
    mv "$work/$tree/target/$target/release/$image" "$out"
    # The sections that go to flash
    "$size" -A "$out" | awk '
        $1 ~ /^\.(vector_table|text|rodata|data)$/ { sum += $2; n++ }
        END { if (n != 4) exit 1; print sum }' >"$out.size"
    "$nm" "$out" >"$out.symbols"
}

# run <tree> <image> <backend>: leaves the lines of the image in <...>.pictures
run() {
    local out=$work/$1.$2.$3 rc=0 name names=("$2")
    [ "$2" != options ] || names=("${options[@]}")
    timeout -k 5 "$limit" "$qemu" -machine mps2-an385 -nographic -monitor none \
        -serial none -semihosting-config enable=on,target=native \
        -kernel "$out" >"$out.pictures" 2>&1 </dev/null || rc=$?
    if [ "$rc" -eq 124 ] || [ "$rc" -eq 137 ]; then
        echo "check.sh: timeout after $limit s ($1 patches, $2, $3)" >&2
        exit 4
    fi
    if [ "$rc" -ne 0 ] || [ "$(tail -n 1 "$out.pictures")" != DONE ]; then
        fail "$3 $2 $1 patches: exit status $rc: $(tail -n 2 "$out.pictures" | tr '\n' ' ')"
        return
    fi
    [ "$(wc -l <"$out.pictures")" -eq $((${#names[@]} + 1)) ] ||
        fail "$3 $2 $1 patches: not ${#names[@]} pictures"
    for name in "${names[@]}"; do
        grep -qE "^$name ok fnv=[0-9a-f]{8} lit=[0-9a-f]{8}\$" "$out.pictures" ||
            fail "$3 $2 $1 patches: no good picture $name"
        if [ "$name" != empty ] && grep -q "^$name .* lit=00000000\$" "$out.pictures"; then
            fail "$3 $2 $1 patches: the picture $name is empty"
        fi
    done
}

# linked <tree> <chart> <backend>: number of symbols the chart does not need
linked() {
    grep -cE "${unused[$2]}" "$work/$1.$2.$3.symbols" || true
}

open=0
notes=()
for backend in "${backends[@]}"; do
    for tree in without with; do
        for image in empty "${charts[@]}" options; do
            build "$tree" "$image" "$backend"
            run "$tree" "$image" "$backend"
        done
    done
    # The image with the options must have the names that the plain ones must not
    # have; otherwise the patterns above no longer find anything.
    for chart in line scatter; do
        for pattern in ${unused[$chart]//|/ }; do
            grep -q "$pattern" "$work/without.options.$backend.symbols" ||
                fail "$backend: no symbol matches '$pattern' in the image 'options'; update the list in check.sh"
        done
    done

    echo
    echo "== $backend: flash bytes above the empty image ($(<"$work/without.empty.$backend.size") bytes)"
    printf '%-14s %8s %8s %8s   %s\n' chart without with saved "unneeded symbols"
    for chart in "${charts[@]}"; do
        before=$(($(<"$work/without.$chart.$backend.size") - $(<"$work/without.empty.$backend.size")))
        after=$(($(<"$work/with.$chart.$backend.size") - $(<"$work/with.empty.$backend.size")))
        before_symbols=$(linked without "$chart" "$backend")
        after_symbols=$(linked with "$chart" "$backend")
        printf '%-14s %8d %8d %8d   %d -> %d\n' "$chart" "$before" "$after" \
            $((before - after)) "$before_symbols" "$after_symbols"
        if [ "$before_symbols" -eq 0 ]; then
            notes+=("$backend $chart: fixed in the library")
            continue
        fi
        open=$((open + 1))
        if [ -z "${patches[$chart]-}" ]; then
            fail "$backend $chart: links code that it does not need again, and there is no patch (${sources[$chart]})"
        elif [ "${state[$chart]}" != applied ]; then
            fail "$backend $chart: the fault is there, but patch ${patches[$chart]}: ${state[$chart]} (${sources[$chart]})"
        elif [ "$after_symbols" -ne 0 ] || [ "$after" -ge "$before" ]; then
            fail "$backend $chart: the patch does not remove the unneeded code"
        else
            notes+=("$backend $chart: fault open, the patch removes it")
        fi
    done
    for image in "${charts[@]}" options; do
        if ! diff "$work/without.$image.$backend.pictures" "$work/with.$image.$backend.pictures"; then
            fail "$backend $image: the patches change a picture (< without, > with)"
        fi
    done
    echo "Picture checksums, without = with unless a line above says otherwise:"
    cat "$work"/with.{line,scatter,stacked_lines,options}."$backend.pictures" |
        grep -v '^DONE$' | sed 's/^/  /' || true
done

echo
[ "${#notes[@]}" -eq 0 ] || printf '%s\n' "${notes[@]}"
if [ "$unexpected" -ne 0 ]; then
    echo "UNEXPECTED ($SECONDS s)"
    exit 5
fi
if [ "$open" -ne 0 ]; then
    echo "OPEN: $open faults, each removed by its patch ($SECONDS s)"
    exit 1
fi
echo "FIXED ($SECONDS s)"
