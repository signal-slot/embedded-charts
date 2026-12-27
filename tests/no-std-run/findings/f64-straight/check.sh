#!/usr/bin/env bash
# Shows that images with only axes, grids and line charts link 64-bit
# floating-point routines, that f64-straight.patch removes them, and that it
# changes no picture and no draw call. The thumbv6m-none-eabi images are only
# linked; nothing runs on an emulator or a board.
#
#   check.sh [--backend <name>]... [--cases <n>] [--on <patch>]... [<commit>]
#
# <commit> is the library to check (default: HEAD). Its committed tree is copied
# and the patch is applied to one of the copies. The working tree is only read.
# The programs always come from the files next to this script.
# --backend  one maths backend, or "all" (default: all five)
# --cases    drawings per family and backend (default: 100000; five families)
# --on       first applies another patch to all copies, so that this one is
#            checked on top of it; can be repeated. If f64-straight.patch does
#            not apply then, f64-straight.on-grid-cost.patch is tried.
#
# Scratch files go to a new directory under $TMPDIR, else under target/ here,
# which is removed at the end. RUN_TIMEOUT: seconds for one run of the host
# program (default 300). JOBS: backends at a time (default: one per processor).
#
# Exit status:
#   0  the library is fixed: no axis, grid or line chart image has an f64 routine
#   1  the fault is still there, and the patch removes it without changing a
#      picture or draw call
#   2  wrong usage, or a tool is missing
#   3  build error
#   4  the host program timed out
#   5  unexpected result: a patch does not apply; the patch does not help; a
#      picture, a draw call or the dash distance changed; the check did not
#      notice a dash distance that rounds differently; or a step of this script
#      failed
set -Eeuo pipefail
export LC_ALL=C
trap 'echo "check.sh: line $LINENO failed" >&2; exit 5' ERR

here=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
export crate=tests/no-std-run/findings/f64-straight
export target=thumbv6m-none-eabi
all=(floating-point libm-math fixed-point integer-math cordic-math)
families=(axis grid chart straight diagonal)
# The images that must have no f64 routine, and all others
export straight_images="axis grid line line_axes"
export images="empty $straight_images scatter renderer"
# Names of f64 routines of compiler-builtins, for Arm and in general:
# arithmetic, comparison, and conversion from and to f64
f64_names='__aeabi_(c?d(add|sub|rsub|mul|div|neg|cmp)|d2|[a-z]+2d($|[^a-z]))'
f64_names+='|__(add|sub|mul|div|neg|cmp|eq|ne|lt|le|gt|ge|unord|pow)i?df[23i]'
f64_names+='|__(extend[sh]fdf2|truncdf[sh]f2|float[a-z]*df|fix[a-z]*df[sdt]i)'
export f64_names

die() {
    echo "check.sh: $*" >&2
    exit 2
}

backends=()
patches=()
cases=100000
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
        --cases)
            [[ ${2-} =~ ^[1-9][0-9]{3,6}$ ]] || die "--cases needs a number from 1000 to 9999999"
            cases=$2
            shift
            ;;
        --on)
            [ -f "${2-}" ] || die "--on needs a patch file"
            patches+=("$(realpath "$2")")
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
[ "${#backends[@]}" -gt 0 ] || backends=("${all[@]}")
mapfile -t backends < <(printf '%s\n' "${backends[@]}" | awk '!seen[$0]++')
export cases limit=${RUN_TIMEOUT:-300}
[[ $limit =~ ^[1-9][0-9]*$ ]] || die "RUN_TIMEOUT is not a positive number"
jobs=${JOBS:-$(nproc)}
[[ $jobs =~ ^[1-9][0-9]*$ ]] || die "JOBS is not a positive number"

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
for tool in cargo rustc git tar timeout xargs realpath; do
    command -v "$tool" >/dev/null || die "$tool not found"
done
nm=$(find_tool nm) || die "no nm (binutils, or rustup component add llvm-tools)"
size=$(find_tool size) || die "no size (binutils, or rustup component add llvm-tools)"
export nm size
libdir=$(rustc --print target-libdir --target "$target")
[ -d "$libdir" ] || die "no Rust target $target (rustup target add $target)"
root=$(git -C "$here" rev-parse --show-toplevel) || die "not in a git repository"
rev=$(git -C "$root" rev-parse --verify --quiet "${commit:-HEAD}^{commit}") ||
    die "no commit '${commit:-HEAD}'"

base=${TMPDIR:-$here/target}
mkdir -p "$base"
work=$(mktemp -d "$base/f64-straight.XXXXXX")
# Absolute: a relative ceiling makes `git apply` skip every patch silently
work=$(cd "$work" && pwd)
export work
trap 'rm -rf "${work:?}"' EXIT

# Settings from outside that would change what is built or where
unset CARGO_BUILD_TARGET CARGO_TARGET_DIR CARGO_BUILD_TARGET_DIR RUSTFLAGS \
    CARGO_ENCODED_RUSTFLAGS CARGO_BUILD_RUSTFLAGS "${!CARGO_PROFILE_@}"
export CARGO_TERM_COLOR=never CARGO_INCREMENTAL=0

unexpected=0
fail() {
    echo "FAIL  $*"
    unexpected=1
}

# apply <tree> <patch> [git apply options]; the ceiling keeps git from taking
# the copy for a part of the repository around it
apply() {
    local tree=$1 patch=$2
    shift 2
    (cd "$work/$tree" && GIT_CEILING_DIRECTORIES=$work git apply "$@" "$patch") 2>>"$work/apply.log"
}

echo "Library ${rev:0:12}, $(rustc --version), $target"
mkdir "$work/without"
git -C "$root" archive "$rev" | tar -x -C "$work/without"
# The programs of this script, at their place in the tree: all Cargo.toml files
# stay inside the tree.
rm -rf "${work:?}/without/$crate"
mkdir -p "$work/without/$crate"
cp -r "$here"/{Cargo.toml,Cargo.lock,build.rs,link.x,src} "$work/without/$crate"
for patch in ${patches[@]+"${patches[@]}"}; do
    if ! apply without "$patch"; then
        cat "$work/apply.log" >&2
        fail "$(basename "$patch") does not apply to this library"
        exit 5
    fi
    # grid-cost.patch declares a test module that is a file of its own.
    if grep -q '^+mod pattern_tests;' "$patch"; then
        mkdir -p "$work/without/src/grid/traits"
        cp "$(dirname "$patch")/pattern_tests.rs" "$work/without/src/grid/traits/"
    fi
    echo "Patch $(basename "$patch"): applied to all copies"
done
cp -r "$work/without" "$work/with"
state=conflicts
for patch in f64-straight f64-straight.on-grid-cost; do
    if apply with "$here/$patch.patch"; then
        state="applied"
    elif apply without "$here/$patch.patch" --reverse --check; then
        state="already in the library"
    else
        continue
    fi
    break
done
echo "Patch f64-straight: $state$([ "$state" = conflicts ] || echo " ($patch.patch)")"
trees=(without)
[ "$state" != applied ] || trees+=(with wrong)

# The library may have other dependencies in another commit or with a patch.
locked=--locked
[ -z "$commit$([ "${#patches[@]}" -eq 0 ] || echo x)" ] || locked=
export locked

if [ "$state" = applied ]; then
    # A third copy with a plain integer formula for the dash distance: it is
    # wrong only where f64 rounds. The check has to notice it.
    cp -r "$work/with" "$work/wrong"
    awk '
        { print }
        /^fn part_of_length\(/ { found++; print "    if whole != 0 {";
            print "        return (u64::from(part) * length as u64 / u64::from(whole)) as i64;"; print "    }" }
        END { exit found != 1 }' "$work/with/src/grid/traits.rs" >"$work/wrong/src/grid/traits.rs" ||
        fail "the patched library has no function part_of_length"
fi

# build <tree> <backend> <log> <cargo arguments>
# shellcheck disable=SC2317  # called through xargs
build() {
    local tree=$1 backend=$2 log=$3
    shift 3
    # shellcheck disable=SC2086  # $locked is empty or one word
    (cd "$work/$tree/$crate" && cargo build $locked --features "$backend" \
        --target-dir "$work/target.$tree.$backend" "$@") >"$log" 2>&1 || {
        { cat "$log"; echo "check.sh: build error ($tree the patch, $backend)"; } >&2
        echo "$tree $backend" >>"$work/broken"
        return 1
    }
}

# measure <backend> <tree>...: leaves drawings, sizes and symbols in $work
# shellcheck disable=SC2317  # called through xargs
measure() {
    local backend=$1 tree image out rc bins=()
    shift
    for image in $images; do bins+=(--bin "$image"); done
    for tree in "$@"; do
        out=$work/$tree.$backend
        if [ "$with_drawings" = yes ]; then
            build "$tree" "$backend" "$out.log" --profile compare --bin compare || return 0
            rc=0
            timeout -k 5 "$limit" "$work/target.$tree.$backend/compare/compare" "$cases" \
                >"$out.drawings" 2>"$out.stderr" || rc=$?
            echo "$rc" >"$out.status"
        fi
        [ "$tree" != wrong ] || continue
        build "$tree" "$backend" "$out.log" --release --target "$target" "${bins[@]}" || return 0
        for image in $images; do
            local file=$work/target.$tree.$backend/$target/release/$image
            # The sections that go to flash; .data is empty (link.x)
            "$size" -A "$file" | awk '
                $1 ~ /^\.(vector_table|text|rodata)$/ { sum += $2 }
                $1 ~ /^\.(vector_table|text)$/ && $2 > 0 { n++ }
                END { if (n != 2) exit 1; print sum }' >"$out.$image.size"
            "$nm" "$file" >"$out.$image.symbols"
            grep -E "$f64_names" "$out.$image.symbols" >"$out.$image.f64" || true
        done
    done
}
export -f build measure
with_drawings=no
[ "$state" != applied ] || with_drawings=yes
export with_drawings
printf '%s\n' "${backends[@]}" |
    xargs -P "$jobs" -I{} bash -c 'set -euo pipefail; measure "$@"' _ {} "${trees[@]}"
[ ! -e "$work/broken" ] || exit 3

# drawings <tree> <backend>: checks that a run is complete and not empty
drawings() {
    local out=$work/$1.$2 rc family counts
    rc=$(<"$out.status")
    if [ "$rc" -eq 124 ] || [ "$rc" -eq 137 ]; then
        echo "check.sh: timeout after $limit s ($1 the patch, $2)" >&2
        exit 4
    fi
    if [ "$rc" -ne 0 ] || [ "$(tail -n 1 "$out.drawings")" != DONE ]; then
        fail "$2 $1 the patch: exit status $rc: $(tail -n 2 "$out.stderr" | tr '\n' ' ')"
        return
    fi
    for family in "${families[@]}"; do
        # Cases, and those with a lit pixel
        read -r -a counts < <(awk -v name="$family" '
            $1 == name { n++; if (!/ lit=0 /) lit++ } END { print n + 0, lit + 0 }' "$out.drawings")
        if [ "${counts[0]}" -ne "$cases" ] || [ "${counts[1]}" -lt $((cases / 10)) ]; then
            fail "$2 $1 the patch, $family: ${counts[0]} of $cases cases, ${counts[1]} not empty"
        fi
    done
}

# different <tree> <backend>: number of cases that differ from the library's
different() {
    diff "$work/without.$2.drawings" "$work/$1.$2.drawings" | grep -c '^>' || true
}

if [ "$state" = applied ]; then
    echo
    echo "== Drawings, 5 x $cases per backend: axes, grids, line charts, straight and diagonal lines"
    printf '%-15s %12s   %s\n' backend "patch differs" "simpler dash distance differs"
    noticed=0
    for backend in "${backends[@]}"; do
        for tree in without with wrong; do drawings "$tree" "$backend"; done
        changed=$(different with "$backend")
        wrong=$(different wrong "$backend")
        printf '%-15s %12d   %d\n' "$backend" "$changed" "$wrong"
        [ "$wrong" -eq 0 ] || noticed=$((noticed + 1))
        if [ "$changed" -ne 0 ]; then
            fail "$backend: the patch changes a picture or draw call; the first (< without, > with):"
            diff "$work/without.$backend.drawings" "$work/with.$backend.drawings" | grep '^[<>]' |
                sort -k3,3n -s | sed -n 1,4p || true
        fi
    done
    [ "$noticed" -gt 0 ] || fail "no drawing notices a dash distance that rounds differently"

    # The unit test in the patch: dev-dependencies are cut, so that no SDL is
    # needed. Its result does not depend on the backend.
    echo
    echo "== Unit test of the dash distance against the f64 expression"
    for tree in with wrong; do
        awk '/^\[/ { skip = ($0 == "[dev-dependencies]") } !skip' "$work/$tree/Cargo.toml" >"$work/Cargo.toml.new"
        printf '\n[workspace]\n' >>"$work/Cargo.toml.new"
        mv "$work/Cargo.toml.new" "$work/$tree/Cargo.toml"
        options=(--lib --no-default-features --features floating-point --target-dir "$work/target.unit.$tree")
        (cd "$work/$tree" && cargo test --no-run "${options[@]}") >"$work/unit.log" 2>&1 || {
            cat "$work/unit.log" >&2
            echo "check.sh: build error (unit test, $tree)" >&2
            exit 3
        }
        rc=0
        (cd "$work/$tree" && timeout -k 5 "$limit" cargo test "${options[@]}" part_of_length_equals_f64) \
            >"$work/unit.$tree.log" 2>&1 || rc=$?
        if [ "$tree" = with ]; then
            if [ "$rc" -eq 0 ] && grep -q '^test result: ok\. 1 passed' "$work/unit.with.log"; then
                echo "patch: passes"
            else
                grep -A3 'panicked at' "$work/unit.with.log" || true
                fail "the unit test part_of_length_equals_f64 fails or is missing"
            fi
        elif [ "$rc" -eq 101 ] && grep -q '^test .*part_of_length_equals_f64 \.\.\. FAILED$' "$work/unit.wrong.log"; then
            echo "simpler formula: fails, as it must"
        else
            fail "the unit test does not notice a dash distance that rounds differently"
        fi
    done
fi

echo
echo "== Flash of the $target images in bytes, and number of f64 routines"
open=0
for backend in "${backends[@]}"; do
    echo "$backend"
    for image in $images; do
        out=$work/without.$backend.$image
        before=$(<"$out.size")
        before_f64=$(wc -l <"$out.f64")
        if [ "$state" != applied ]; then
            printf '  %-10s %6d            f64: %d\n' "$image" "$before" "$before_f64"
        else
            out=$work/with.$backend.$image
            after=$(<"$out.size")
            after_f64=$(wc -l <"$out.f64")
            printf '  %-10s %6d -> %6d %+6d   f64: %d -> %d\n' "$image" "$before" "$after" \
                $((after - before)) "$before_f64" "$after_f64"
        fi
        [[ " $straight_images " == *" $image "* ]] || continue
        # A grep that finds nothing must mean that nothing is there.
        [ "$(wc -l <"$work/without.$backend.$image.symbols")" -gt 20 ] ||
            fail "$backend $image: no symbols"
        [ "$before_f64" -ne 0 ] || continue
        open=$((open + 1))
        if [ "$state" != applied ]; then
            fail "$backend $image: f64 routines are linked, but the patch: $state"
        elif [ "$after_f64" -ne 0 ]; then
            fail "$backend $image: the patch leaves $(awk '{ printf "%s ", $NF }' "$out.f64")"
        elif [ "$after" -ge "$before" ]; then
            fail "$backend $image: the patch does not make the image smaller"
        fi
    done
done
# The names above must still fit: this image draws a line of any direction.
for backend in "${backends[@]}"; do
    [ -s "$work/without.$backend.renderer.f64" ] ||
        fail "$backend: no f64 routine found in the image 'renderer'; update the names in check.sh"
done

echo
if [ "$unexpected" -ne 0 ]; then
    echo "UNEXPECTED ($SECONDS s)"
    exit 5
fi
if [ "$open" -ne 0 ]; then
    echo "OPEN: $open images link f64 routines, and the patch removes them ($SECONDS s)"
    exit 1
fi
echo "FIXED: no axis, grid or line chart image links f64 routines ($SECONDS s)"
