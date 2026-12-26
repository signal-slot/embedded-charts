#!/usr/bin/env bash
# Draws pairs of scatter markers with collision detection on, on the host and as
# a thumbv6m-none-eabi image on QEMU mps2-an385 (a Cortex-M3 running Cortex-M0
# code), and compares the number of markers drawn with the documented rule.
#
#   check.sh [--patched] [--backend <name>]... [<library tree>]
#
# <library tree> is another checkout of embedded-charts (default: the one that
# holds this directory). --patched applies scatter-collision.patch to a scratch
# copy of the tree and checks the copy. Without --backend all five maths
# backends run.
#
# Environment: RUN_TIMEOUT (seconds for one run, default 20), QEMU_SYSTEM_ARM.
#
# Exit status:
#   0  every case is correct
#   1  the known fault is still there
#   2  wrong usage, or a tool is missing
#   3  build error
#   4  a run timed out
#   5  unexpected result: another wrong count, a panic, a lost line, the maths
#      backend is not as asked, the patch does not apply, or a failed step of
#      this script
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
cases=5

die() {
    echo "check.sh: $*" >&2
    exit 2
}

backends=()
tree=
patched=false
while [ $# -gt 0 ]; do
    case $1 in
        --patched) patched=true ;;
        --backend)
            if [ $# -lt 2 ] || [[ " ${all[*]} " != *" $2 "* ]]; then
                die "--backend needs one of: ${all[*]}"
            fi
            backends+=("$2")
            shift
            ;;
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
limit=${RUN_TIMEOUT:-20}
[[ $limit =~ ^[1-9][0-9]*$ ]] || die "RUN_TIMEOUT is not a positive number"
if [ -n "$tree" ]; then
    grep -qx 'name = "embedded-charts"' "$tree/Cargo.toml" 2>/dev/null ||
        die "$tree is not a checkout of embedded-charts"
    tree=$(cd "$tree" && pwd)
    [[ $tree != *[\"\\]* ]] || die "the tree path must not hold a quote or a backslash"
fi

command -v cargo >/dev/null || die "cargo not found"
command -v git >/dev/null || die "git not found"
arm=${QEMU_SYSTEM_ARM:-qemu-system-arm}
"$arm" -machine help 2>/dev/null | grep '^mps2-an385 ' >/dev/null ||
    die "$arm does not run or has no mps2-an385 machine (Debian/Ubuntu: qemu-system-arm)"
libdir=$(rustc --print target-libdir --target "$target" 2>/dev/null) || libdir=
if [ -z "$libdir" ] || [ ! -d "$libdir" ]; then
    die "the Rust target $target is missing (rustup target add $target)"
fi
host=$(rustc -vV | sed -n 's/^host: //p')

mkdir -p "$here/target"
exec 9>"$here/target/lock"
flock -n 9 || die "another check runs in this directory"
# No program or build product of an earlier run is used.
out=$here/target/check
rm -rf "${here:?}/target/check"
mkdir -p "$out/bin"

library=${tree:-$(cd "$here/../../../.." && pwd)}
echo "Library tree: $library"
if [ "$patched" = true ]; then
    mkdir "$out/tree"
    # Without the build directories: this one lies inside tests/.
    tar -C "$library" -c --exclude=target Cargo.toml Cargo.lock README.md src tests benches examples |
        tar -x -C "$out/tree"
    # The ceiling keeps git from taking the copy for a part of the repository
    # around it.
    if ! (cd "$out/tree" && GIT_CEILING_DIRECTORIES=$out git apply "$here/scatter-collision.patch"); then
        echo "check.sh: the patch does not apply to $library" >&2
        exit 5
    fi
    echo "Patched copy: $out/tree"
    tree=$out/tree
fi

crate=$here
locked=(--locked)
if [ -n "$tree" ]; then
    # The same program, with its path dependency pointing at the other tree,
    # whose own dependencies may differ from the lock file.
    crate=$out/crate
    locked=()
    mkdir -p "$crate"
    cp -r "$here"/{Cargo.toml,Cargo.lock,build.rs,memory.x,src} "$crate"
    manifest=$(<"$crate/Cargo.toml")
    old='path = "../../../.."'
    [[ $manifest == *"$old"* ]] || die "Cargo.toml lost the path of the library"
    printf '%s\n' "${manifest/"$old"/path = \"$tree\"}" >"$crate/Cargo.toml"
fi

# Settings from outside that would change what is built.
unset CARGO_BUILD_TARGET RUSTFLAGS CARGO_ENCODED_RUSTFLAGS CARGO_BUILD_RUSTFLAGS \
    CARGO_PROFILE_RELEASE_PANIC

build() {
    local backend=$1 triple=$2
    if ! (cd "$crate" && cargo build --release "${locked[@]}" --no-default-features \
        --features "$backend" --target "$triple" --target-dir "$out/cargo") >"$out/build.log" 2>&1; then
        cat "$out/build.log"
        echo "check.sh: build error ($backend, $triple)" >&2
        exit 3
    fi
    mv "$out/cargo/$triple/release/scatter-collision" "$out/bin/$backend-$triple"
}

for backend in "${backends[@]}"; do
    build "$backend" "$host"
    build "$backend" "$target"
done

wrong=0
timeouts=0
unexpected=0

for backend in "${backends[@]}"; do
    for side in "$host" "$target"; do
        label="$backend $side"
        rc=0
        if [ "$side" = "$host" ]; then
            output=$(timeout -k 5 "$limit" "$out/bin/$backend-$host" 2>&1 </dev/null) || rc=$?
        else
            output=$(timeout -k 5 "$limit" "$arm" -machine mps2-an385 -nographic -monitor none \
                -serial none -semihosting-config enable=on,target=native \
                -kernel "$out/bin/$backend-$target" 2>&1 </dev/null) || rc=$?
        fi
        mapfile -t lines <<<"$output"
        for line in "${lines[@]}"; do
            echo "$label: $line"
        done
        if [ "$rc" -eq 124 ] || [ "$rc" -eq 137 ]; then
            echo "$label: TIMEOUT after $limit s"
            timeouts=$((timeouts + 1))
            continue
        fi
        # The backend line, one line per case, then `done`.
        if [ "$rc" -ne 0 ] || [ "${#lines[@]}" -ne $((cases + 2)) ] ||
            [[ ${lines[0]} != backend=*"::${types[$backend]}" ]] ||
            [ "${lines[cases + 1]}" != "done $cases" ]; then
            echo "$label: UNEXPECTED exit status $rc or output"
            unexpected=$((unexpected + 1))
            continue
        fi
        for line in "${lines[@]:1:cases}"; do
            case $line in
                "case "*": OK "*) ;;
                # Only `integer-math` has the known fault.
                "case "*": WRONG "*)
                    if [ "$backend" = integer-math ]; then
                        wrong=$((wrong + 1))
                    else
                        unexpected=$((unexpected + 1))
                    fi
                    ;;
                *) unexpected=$((unexpected + 1)) ;;
            esac
        done
    done
done

echo "Summary: $wrong wrong, $unexpected unexpected, $timeouts timeouts"
if [ "$timeouts" -ne 0 ]; then exit 4; fi
if [ "$unexpected" -ne 0 ]; then exit 5; fi
if [ "$wrong" -ne 0 ]; then exit 1; fi
exit 0
