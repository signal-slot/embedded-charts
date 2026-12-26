#!/usr/bin/env bash
# Draws thin pie and donut slices (fault A) and thin gauge zones (fault C) on
# the host and as a thumbv6m-none-eabi image on QEMU mps2-an385 (an emulated
# Cortex-M3 running Cortex-M0 code, not a board).
#
#   check.sh [--backend <name>]... [--patch] [<library tree>]
#
# <library tree> is another checkout of embedded-charts (default: the one that
# holds this directory). --patch copies the tree to $TMPDIR, applies the patch
# files of this directory there and checks the copy; the tree is not changed.
# Without --backend all five maths backends run.
#
# Environment: RUN_TIMEOUT (seconds for one run, default 60), QEMU_SYSTEM_ARM.
#
# Exit status:
#   0  every case is correct
#   1  a known fault is still there
#   2  wrong usage, or a tool is missing
#   3  build error
#   4  a run timed out
#   5  unexpected result: a panic, a lost case, the host and the image differ,
#      a gauge zone is not drawn, another maths backend than asked, a patch
#      does not apply, or a step of this script failed
set -Eeuo pipefail
export LC_ALL=C
trap 'echo "check.sh: line $LINENO failed" >&2; exit 5' ERR

here=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
all=(floating-point libm-math fixed-point integer-math cordic-math)
declare -A types=(
    [floating-point]=FloatingPointBackend
    [libm-math]=LibmBackend
    [fixed-point]=FixedPointBackend
    [integer-math]=IntegerBackend
    [cordic-math]=CordicBackend
)
target=thumbv6m-none-eabi
cases=12

die() {
    echo "check.sh: $*" >&2
    exit 2
}

backends=()
tree=
patch=false
while [ $# -gt 0 ]; do
    case $1 in
        --backend)
            if [ $# -lt 2 ] || [[ " ${all[*]} " != *" $2 "* ]]; then
                die "--backend needs one of: ${all[*]}"
            fi
            backends+=("$2")
            shift
            ;;
        --patch) patch=true ;;
        -h | --help)
            sed -n '2,/^set /{/^set /d;s/^# \{0,1\}//;p}' "${BASH_SOURCE[0]}"
            exit 0
            ;;
        -*) die "unknown option '$1'" ;;
        *)
            [ -z "$tree" ] || die "only one library tree"
            tree=$1
            ;;
    esac
    shift
done
[ "${#backends[@]}" -gt 0 ] || backends=("${all[@]}")
limit=${RUN_TIMEOUT:-60}
[[ $limit =~ ^[1-9][0-9]*$ ]] || die "RUN_TIMEOUT is not a positive number"
[ -n "$tree" ] || tree=$here/../../../..
grep -qx 'name = "embedded-charts"' "$tree/Cargo.toml" 2>/dev/null ||
    die "$tree is not a checkout of embedded-charts"
tree=$(cd "$tree" && pwd)

command -v cargo >/dev/null || die "cargo not found"
command -v git >/dev/null || die "git not found"
arm=${QEMU_SYSTEM_ARM:-qemu-system-arm}
"$arm" -machine help 2>/dev/null | grep '^mps2-an385 ' >/dev/null ||
    die "$arm does not run or has no mps2-an385 machine (Debian/Ubuntu: qemu-system-arm)"
host=$(rustc -vV | sed -n 's/^host: //p')

mkdir -p "$here/target"
exec 9>"$here/target/lock"
flock -n 9 || die "another check runs in this directory"
# No program or build product of an earlier run is used.
out=$here/target/check
rm -rf "${here:?}/target/check"
mkdir -p "$out/bin"
scratch=$(mktemp -d "${TMPDIR:-$here/target}/thin-slices.XXXXXX")
trap 'rm -rf "${scratch:?}"' EXIT

echo "Library tree: $tree"
library=$tree
if [ "$patch" = true ]; then
    library=$scratch/tree
    mkdir -p "$library"
    tar -C "$tree" --exclude=./.git --exclude=target -cf - . | tar -C "$library" -xf -
    # A repository of its own, so that git apply does not look further up.
    git -C "$library" init -q
    pie=pie.patch
    if grep -q 'fn close_wheel' "$library/src/chart/pie.rs"; then
        pie="pie-after-close-wheel.patch"
    fi
    for file in "$pie" gauge.patch; do
        if git -C "$library" apply "$here/$file" 2>"$out/apply.log"; then
            echo "Applied: $file"
        elif git -C "$library" apply --check --reverse --include='src/*' "$here/$file" 2>/dev/null; then
            echo "Already in the tree: $file"
        else
            cat "$out/apply.log" >&2
            echo "check.sh: $file does not apply" >&2
            exit 5
        fi
    done
fi

# The same program, with its path dependency pointing at the library to check,
# whose own dependencies may differ from the lock file.
crate=$here
locked=(--locked)
if [ "$library" != "$(cd "$here/../../../.." && pwd)" ]; then
    [[ $library != *[\"\\]* ]] || die "the tree path must not hold a quote or a backslash"
    crate=$scratch/crate
    locked=()
    mkdir -p "$crate"
    cp -r "$here"/{Cargo.toml,Cargo.lock,build.rs,memory.x,src} "$crate"
    manifest=$(<"$crate/Cargo.toml")
    old='path = "../../../.."'
    [[ $manifest == *"$old"* ]] || die "Cargo.toml lost the path of the library"
    printf '%s\n' "${manifest/"$old"/path = \"$library\"}" >"$crate/Cargo.toml"
fi

# Settings from outside that would change what is built.
unset CARGO_BUILD_TARGET RUSTFLAGS CARGO_ENCODED_RUSTFLAGS CARGO_BUILD_RUSTFLAGS

for backend in "${backends[@]}"; do
    for triple in "$host" "$target"; do
        if ! (cd "$crate" && cargo build --release "${locked[@]}" --no-default-features \
            --features "$backend" --target "$triple" --target-dir "$out/cargo") \
            >"$out/build.log" 2>&1; then
            cat "$out/build.log"
            echo "check.sh: build error ($backend, $triple)" >&2
            exit 3
        fi
        mv "$out/cargo/$triple/release/thin-slices" "$out/bin/$backend-$triple"
    done
done

wrong=0
timeouts=0
unexpected=0
summary=()

for backend in "${backends[@]}"; do
    host_text=
    for side in "$host" "$target"; do
        rc=0
        if [ "$side" = "$host" ]; then
            text=$(timeout -k 5 "$limit" "$out/bin/$backend-$side" 2>&1 </dev/null) || rc=$?
        else
            text=$(timeout -k 5 "$limit" "$arm" -machine mps2-an385 -nographic -monitor none \
                -serial none -semihosting-config enable=on,target=native \
                -kernel "$out/bin/$backend-$side" 2>&1 </dev/null) || rc=$?
        fi
        while IFS= read -r l; do
            echo "$backend $side: $l"
        done <<<"$text"
        if [ "$rc" -eq 124 ] || [ "$rc" -eq 137 ]; then
            echo "$backend $side: TIMEOUT after $limit s"
            timeouts=$((timeouts + 1))
            continue
        fi
        count=$(grep -Ec '^case .*: far_side=[0-9]+ red=[0-9]+ (OK|WRONG)$' <<<"$text") || true
        if [ "$rc" -ne 0 ] || [ "$count" -ne "$cases" ] || [ "${text##*$'\n'}" != end ] ||
            [[ ${text%%$'\n'*} != backend=*"::${types[$backend]}" ]]; then
            echo "$backend $side: UNEXPECTED exit status $rc, $count of $cases complete cases"
            unexpected=$((unexpected + 1))
        fi
        if [ "$side" = "$host" ]; then
            host_text=$text
        elif [ "$text" != "$host_text" ]; then
            echo "$backend: UNEXPECTED the image and the host differ"
            unexpected=$((unexpected + 1))
        fi
        a=$(grep -Ec '^case (pie|donut) .* WRONG$' <<<"$text") || true
        c=$(grep -Ec '^case gauge .* WRONG$' <<<"$text") || true
        wrong=$((wrong + a + c))
        [ "$side" != "$host" ] || summary+=("$backend: fault A in $a pie cases, fault C in $c gauge cases")
    done
done

printf 'Host, %s\n' "${summary[@]}"
echo "Summary: $wrong wrong (host and image together), $unexpected unexpected, $timeouts timeouts"
if [ "$timeouts" -ne 0 ]; then exit 4; fi
if [ "$unexpected" -ne 0 ]; then exit 5; fi
if [ "$wrong" -ne 0 ]; then exit 1; fi
exit 0
