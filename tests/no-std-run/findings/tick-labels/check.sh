#!/usr/bin/env bash
# Prints tick values and labels on the host with all five maths backends and
# says whether the labels are still wrong. No emulator, no device.
#
#   check.sh [--patched] [--tick-steps] [--backend <name>]... [<library tree>]
#
# --patched     apply tick-labels.patch and scale-labels.patch to a scratch copy
# --tick-steps  apply tick-steps-rebased.patch to the scratch copy first
# <library tree> is another checkout of embedded-charts (default: the one that
# holds this directory). Without --backend all five maths backends run.
# The full output of each backend is in target/check/<backend>.txt.
#
# Environment: RUN_TIMEOUT (seconds for one run, default 60).
#
# Exit status:
#   0  every label is right
#   1  the known faults are there
#   2  wrong usage, or a tool is missing
#   3  build error, or a patch does not apply
#   4  a run timed out
#   5  unexpected result: only some of the known faults, a wrong label with the
#      patches applied, the wrong maths backend, or a step of this script failed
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

die() {
    echo "check.sh: $*" >&2
    exit 2
}

backends=()
tree=
patched=false
patches=()
steps=false
while [ $# -gt 0 ]; do
    case $1 in
        --patched) patched=true ;;
        --tick-steps) steps=true ;;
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
! "$steps" || patches+=(tick-steps-rebased)
! "$patched" || patches+=(tick-labels scale-labels)
limit=${RUN_TIMEOUT:-60}
[[ $limit =~ ^[1-9][0-9]*$ ]] || die "RUN_TIMEOUT is not a positive number"
command -v cargo >/dev/null || die "cargo not found"
command -v git >/dev/null || die "git not found"
own=$(cd "$here/../../../.." && pwd)
if [ -n "$tree" ]; then
    grep -qx 'name = "embedded-charts"' "$tree/Cargo.toml" 2>/dev/null ||
        die "$tree is not a checkout of embedded-charts"
    tree=$(cd "$tree" && pwd)
else
    tree=$own
fi
[[ $tree$here != *[\"\\]* ]] || die "paths must not hold a quote or a backslash"

out=$here/target/check
rm -rf "${here:?}/target/check"
mkdir -p "$out"

crate=$here
locked=(--locked)
if [ "${#patches[@]}" -gt 0 ] || [ "$tree" != "$own" ]; then
    library=$tree
    if [ "${#patches[@]}" -gt 0 ]; then
        library=$out/tree
        mkdir -p "$library/tests"
        # Not all of tests/: this directory is in it.
        (cd "$tree" && cp -r Cargo.toml src examples benches "$library" &&
            cp -r tests/*.rs tests/common "$library/tests")
        # A repository of its own, or `git apply` would look at the outer one.
        git -C "$library" init -q
        for patch in "${patches[@]}"; do
            git -C "$library" apply "$here/$patch.patch" || {
                echo "check.sh: $patch.patch does not apply" >&2
                exit 3
            }
            echo "Applied $patch.patch"
        done
    fi
    # The same program, with its path dependency pointing at that tree.
    crate=$out/crate
    locked=()
    mkdir -p "$crate"
    cp -r "$here"/{Cargo.toml,Cargo.lock,src} "$crate"
    manifest=$(<"$crate/Cargo.toml")
    old='path = "../../../.."'
    [[ $manifest == *"$old"* ]] || die "Cargo.toml lost the path of the library"
    printf '%s\n' "${manifest/"$old"/path = \"$library\"}" >"$crate/Cargo.toml"
fi
echo "Library tree: $tree"

unset CARGO_BUILD_TARGET

present=0
absent=0
for backend in "${backends[@]}"; do
    dir=$out/cargo-$backend
    if ! (cd "$crate" && cargo build --quiet "${locked[@]}" --no-default-features \
        --features "$backend" --target-dir "$dir") >"$out/build.log" 2>&1; then
        cat "$out/build.log"
        echo "check.sh: build error ($backend)" >&2
        exit 3
    fi
    status=0
    timeout "$limit" "$dir/debug/tick-labels" >"$out/$backend.txt" || status=$?
    if [ "$status" -eq 124 ]; then
        echo "check.sh: $backend timed out" >&2
        exit 4
    fi
    [ "$status" -eq 0 ] || {
        echo "check.sh: $backend failed with status $status" >&2
        exit 5
    }
    summary=$(grep '^SUMMARY ' "$out/$backend.txt")
    echo "== $backend"
    grep -e WRONG -e '^[A-Za-z]' "$out/$backend.txt" | grep -v '^SUMMARY'
    echo "$summary"
    [[ $summary == *"::${types[$backend]} "* ]] || {
        echo "check.sh: $backend did not run with ${types[$backend]}" >&2
        exit 5
    }
    for fault in format log-below-1 log-thousands scale; do
        [[ $summary =~ \ $fault=([0-9]+) ]] || exit 5
        if [ "${BASH_REMATCH[1]}" -gt 0 ]; then
            present=$((present + 1))
        else
            absent=$((absent + 1))
        fi
    done
done

if [ "$present" -eq 0 ]; then
    echo "check.sh: every label is right"
    exit 0
fi
if "$patched" || [ "$absent" -gt 0 ]; then
    echo "check.sh: UNEXPECTED: $present fault(s) present, $absent absent" >&2
    exit 5
fi
echo "check.sh: the known faults are there"
exit 1
