#!/usr/bin/env bash
# Draws vertical axes on the host with all five maths backends and says whether
# labels run over the axis line and into the plot area. No emulator, no device.
#
#   check.sh [--patched] [--tick-labels] [--label-colour] [--backend <name>]...
#            [<library tree>]
#
# --patched       apply wide-labels.patch to a scratch copy
# --tick-labels   apply the three patches of ../tick-labels to that copy first
# --label-colour  apply ../patch-order's axis-label-colour patch first;
#                 --patched then uses wide-labels.on-label-colour.patch
# <library tree> is another checkout of embedded-charts (default: the one that
# holds this directory). Without --backend all five maths backends run.
# The full output of each backend is in target/check/<backend>.txt. Two runs in
# one checkout disturb each other.
#
# In every mode the settings of README.md must keep labels clear of the tick
# marks as well. Without those settings labels may touch tick marks, patched or
# not; the output shows it, the exit status does not.
#
# Environment: RUN_TIMEOUT (seconds for one run, default 60).
#
# Exit status:
#   0  no label is on the axis line or in the plot area
#   1  the known fault is there
#   2  wrong usage, or a tool is missing
#   3  build error, or a patch does not apply
#   4  a run timed out
#   5  unexpected result: an overlap with the patch applied, a label moved that
#      did not overlap, a setting of README.md that does not work, backends that
#      differ, the wrong maths backend, or a step of this script failed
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
labels=false
colour=false
while [ $# -gt 0 ]; do
    case $1 in
        --patched) patched=true ;;
        --tick-labels) labels=true ;;
        --label-colour) colour=true ;;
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
own_patch=wide-labels.patch
if "$labels"; then
    patches+=(../tick-labels/{tick-steps-rebased,tick-labels,scale-labels}.patch)
fi
if "$colour"; then
    patches+=(../patch-order/axis-label-colour.on-axes-branch.patch)
    own_patch=wide-labels.on-label-colour.patch
fi
! "$patched" || patches+=("$own_patch")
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
            git -C "$library" apply "$here/$patch" || {
                echo "check.sh: $patch does not apply" >&2
                exit 3
            }
            echo "Applied $patch"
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

faults=0
for backend in "${backends[@]}"; do
    dir=$out/cargo-$backend
    if ! (cd "$crate" && cargo build --quiet "${locked[@]}" --no-default-features \
        --features "$backend" --target-dir "$dir") >"$out/build.log" 2>&1; then
        cat "$out/build.log"
        echo "check.sh: build error ($backend)" >&2
        exit 3
    fi
    status=0
    timeout "$limit" "$dir/debug/wide-labels" >"$out/$backend.txt" || status=$?
    if [ "$status" -eq 124 ]; then
        echo "check.sh: $backend timed out" >&2
        exit 4
    fi
    [ "$status" -eq 0 ] || {
        echo "check.sh: $backend failed with status $status" >&2
        exit 5
    }
    grep -qE "^backend=.*::${types[$backend]}\$" "$out/$backend.txt" || {
        echo "check.sh: $backend did not run with ${types[$backend]}" >&2
        exit 5
    }
    summary=$(grep '^SUMMARY ' "$out/$backend.txt")
    echo "$backend: $summary"
    [[ $summary =~ ^SUMMARY\ overlaps=([0-9]+)\ moved=0\ settings=0$ ]] || {
        echo "check.sh: UNEXPECTED: a label moved or a setting does not work" >&2
        exit 5
    }
    faults=$((faults + BASH_REMATCH[1]))
    tail -n +2 "$out/$backend.txt" >"$out/$backend.body"
    cmp "$out/${backends[0]}.body" "$out/$backend.body" >&2 || {
        echo "check.sh: UNEXPECTED: $backend differs from ${backends[0]}" >&2
        exit 5
    }
done

if [ "$faults" -eq 0 ]; then
    echo "check.sh: no label is on the axis line or in the plot area"
    exit 0
fi
grep AXIS "$out/${backends[0]}.txt" | tail -n 8
if "$patched"; then
    echo "check.sh: UNEXPECTED: labels overlap with the patch applied" >&2
    exit 5
fi
echo "check.sh: labels run over the axis line and into the plot area"
exit 1
