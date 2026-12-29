#!/usr/bin/env bash
# Measures the peak stack needed to build and draw a legend without and with the
# patch of this directory, and shows that the patch does not change a picture.
# The images run on QEMU: thumbv6m-none-eabi code on mps2-an385, a Cortex-M3
# running Cortex-M0 code. That is not an on-board result.
#
#   check.sh [--backend <name>]... [--opt-level z|3]... [--target <triple>] [<commit>]
#
# <commit> is the library to check (default: HEAD). Its committed tree is copied
# twice, and only the second copy gets the patch: legend-stack.patch, or where
# that does not apply legend-stack.port-for-legend-fixes.patch. The working tree
# is only read. The images always come from the files next to this script.
#
# --backend    maths backend (default: floating-point); "all" for all five
# --opt-level  also show the peaks at this level. Only level s, which is always
#              measured, decides the exit status; pictures must be equal at all.
# --target     thumbv6m-none-eabi (default) or thumbv8m.main-none-eabi, which
#              runs on mps2-an505, a Cortex-M33
#
# Scratch files go to a new directory under $TMPDIR, else under target/ here,
# which is removed at the end. RUN_TIMEOUT: seconds for one emulator run
# (default 60). QEMU_SYSTEM_ARM: another qemu-system-arm.
#
# Exit status:
#   0  the library is fixed: it keeps the limits below without the patch
#   1  the known excess is there, and the patch lowers the peaks without changing
#      a picture
#   2  wrong usage, or a tool is missing
#   3  build error
#   4  an emulator run timed out
#   5  unexpected result: no patch applies to a tree that has the excess, or the
#      patch does not help; a picture changed, is empty or is missing; or a step
#      of this script failed
set -Eeuo pipefail
export LC_ALL=C
trap 'echo "check.sh: line $LINENO failed" >&2; exit 5' ERR

here=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
crate=tests/no-std-run/findings/legend-stack
all=(floating-point libm-math fixed-point integer-math cordic-math)
patches=(legend-stack.patch legend-stack.port-for-legend-fixes.patch)

# The images whose peak the patch must lower at level s, and the others: some do
# not change, and some get worse (see README.md).
lower=(standard_build standard_loop standard_styled standard_chain3
    standard_chain6 standard_reassign compact_build compact_chain custom_build)
other=(standard_and_then3 standard_and_then6 standard_unwrap6 compact_unwrap6
    custom_chain standard_draw advice_local advice_default)
# A fixed library stays below this many copies of StandardLegendBuilder, at
# level s.
declare -A limits=([standard_build]=1 [standard_loop]=3 [standard_styled]=4)

die() {
    echo "check.sh: $*" >&2
    exit 2
}

backends=()
levels=(s)
target=thumbv6m-none-eabi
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
        --opt-level)
            [[ ${2-} =~ ^[z3]$ ]] || die "--opt-level needs z or 3"
            levels+=("$2")
            shift
            ;;
        --target)
            [ $# -ge 2 ] || die "--target needs a value"
            target=$2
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
case $target in
    thumbv6m-none-eabi) machine=mps2-an385 ;;
    thumbv8m.main-none-eabi) machine=mps2-an505 ;;
    *) die "--target must be thumbv6m-none-eabi or thumbv8m.main-none-eabi" ;;
esac
limit=${RUN_TIMEOUT:-60}
[[ $limit =~ ^[1-9][0-9]*$ ]] || die "RUN_TIMEOUT is not a positive number"

for tool in cargo git tar timeout; do
    command -v "$tool" >/dev/null || die "$tool not found"
done
qemu=${QEMU_SYSTEM_ARM:-qemu-system-arm}
"$qemu" -machine help 2>/dev/null | grep "^$machine " >/dev/null ||
    die "$qemu does not run or has no $machine machine (Debian/Ubuntu: qemu-system-arm)"
rustc --print target-libdir --target "$target" | xargs test -d ||
    die "no Rust target $target (rustup target add $target)"
root=$(git -C "$here" rev-parse --show-toplevel) || die "not in a git repository"
rev=$(git -C "$root" rev-parse --verify --quiet "${commit:-HEAD}^{commit}") ||
    die "no commit '${commit:-HEAD}'"

base=${TMPDIR:-$here/target}
mkdir -p "$base"
work=$(mktemp -d "$base/legend-stack.XXXXXX")
trap 'rm -rf "${work:?}"' EXIT

# Settings from outside that would change what is built or where
unset CARGO_BUILD_TARGET CARGO_TARGET_DIR CARGO_BUILD_TARGET_DIR RUSTFLAGS \
    CARGO_ENCODED_RUSTFLAGS CARGO_BUILD_RUSTFLAGS "${!CARGO_PROFILE_RELEASE_@}"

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
    cp -r "$here"/{Cargo.toml,Cargo.lock,build.rs,memory,src} "$work/$tree/$crate"
done

echo "Library ${rev:0:12}, $(rustc --version), $target on $machine"
applied=
for patch in "${patches[@]}"; do
    # The ceiling keeps git from taking the copy for a part of the repository
    # around it, in which case it would silently skip the patch.
    if (cd "$work/with" && GIT_CEILING_DIRECTORIES=$work \
        git apply "$here/$patch") 2>>"$work/apply.log"; then
        cmp -s "$work/without/src/legend/builder.rs" "$work/with/src/legend/builder.rs" ||
            applied=$patch
        break
    fi
done
trees=(without)
if [ -n "$applied" ]; then
    echo "Patch: $applied"
    trees+=(with)
else
    echo "Patch: none applies"
    sed 's/^/    /' "$work/apply.log"
fi

# build <tree> <backend> <level>: leaves the images in <work>/<tree>.<backend>.<level>
build() {
    local out=$work/$1.$2.$3
    if ! (cd "$work/$1/$crate" && CARGO_TERM_COLOR=never CARGO_PROFILE_RELEASE_OPT_LEVEL=$3 \
        cargo build --release "${locked[@]}" --target "$target" \
        --target-dir "$work/$1/target" --features "$2" --bins) >"$work/build.log" 2>&1; then
        cat "$work/build.log" >&2
        echo "check.sh: build error ($1 patch, $2, level $3)" >&2
        exit 3
    fi
    mkdir "$out"
    local name
    for name in "${lower[@]}" "${other[@]}"; do
        mv "$work/$1/target/$target/release/$name" "$out/$name"
    done
}

# run <tree> <backend> <level> <image>: sets peak[<tree> <image>] and
# picture[<tree> <image>], both 0 if the image gave no good line
declare -A peak picture
builder=0
run() {
    local rc=0 line key="$1 $4" image=$work/$1.$2.$3/$4
    local re="^$4 ok stack=([0-9]+) (fnv=[0-9a-f]{8} lit=[1-9][0-9]*) builder=([1-9][0-9]*) legend=[1-9][0-9]*\$"
    peak[$key]=0
    picture[$key]=0
    timeout -k 5 "$limit" "$qemu" -machine "$machine" -nographic -monitor none \
        -serial none -semihosting-config enable=on,target=native \
        -kernel "$image" >"$image.out" 2>&1 </dev/null || rc=$?
    if [ "$rc" -eq 124 ] || [ "$rc" -eq 137 ]; then
        echo "check.sh: timeout after $limit s ($1 patch, $2, level $3, $4)" >&2
        exit 4
    fi
    line=$(<"$image.out")
    if [ "$rc" -ne 0 ] || ! [[ $line =~ $re ]]; then
        fail "$2 level $3 $4 $1 patch: exit status $rc, '$line'"
        return
    fi
    peak[$key]=${BASH_REMATCH[1]}
    picture[$key]=${BASH_REMATCH[2]}
    builder=${BASH_REMATCH[3]}
}

excess=0
for level in "${levels[@]}"; do
    for backend in "${backends[@]}"; do
        for tree in "${trees[@]}"; do
            build "$tree" "$backend" "$level"
            for name in "${lower[@]}" "${other[@]}"; do
                run "$tree" "$backend" "$level" "$name"
            done
        done
        echo
        echo "== $backend, opt-level $level: peak stack in bytes (StandardLegendBuilder: $builder)"
        printf '%-20s %8s %8s %8s   %s\n' image without with change "picture without patch"
        for name in "${lower[@]}" "${other[@]}"; do
            before=${peak["without $name"]}
            if [ -z "$applied" ]; then
                printf '%-20s %8d %8s %8s   %s\n' "$name" "$before" - - "${picture["without $name"]}"
                continue
            fi
            after=${peak["with $name"]}
            note=
            [ "$after" -le "$before" ] || note="  worse"
            printf '%-20s %8d %8d %+8d   %s%s\n' "$name" "$before" "$after" \
                $((after - before)) "${picture["without $name"]}" "$note"
            [ "${picture["without $name"]}" = "${picture["with $name"]}" ] ||
                fail "$backend level $level $name: the patch changes the picture to ${picture["with $name"]}"
        done
        [ "$level" = s ] || continue
        for name in "${!limits[@]}"; do
            max=$((limits[$name] * builder))
            if [ "${peak["without $name"]}" -ge "$max" ]; then
                excess=1
            fi
            if [ -n "$applied" ] && [ "${peak["with $name"]}" -ge "$max" ]; then
                fail "$backend $name: ${peak["with $name"]} bytes with the patch, the limit is $max"
            fi
        done
        [ -n "$applied" ] || continue
        for name in "${lower[@]}"; do
            [ "${peak["with $name"]}" -lt "${peak["without $name"]}" ] ||
                fail "$backend $name: the patch does not lower the peak"
        done
    done
done

echo
if [ "$excess" -eq 1 ] && [ -z "$applied" ]; then
    fail "the excess is there, but no patch applies"
fi
if [ "$unexpected" -ne 0 ]; then
    echo "UNEXPECTED ($SECONDS s)"
    exit 5
fi
if [ "$excess" -eq 1 ]; then
    echo "OPEN: building a legend needs more stack than necessary; the patch lowers it, same pictures ($SECONDS s)"
    exit 1
fi
echo "FIXED: the library keeps the limits without the patch ($SECONDS s)"
