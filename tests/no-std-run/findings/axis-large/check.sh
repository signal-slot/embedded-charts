#!/usr/bin/env bash
# Runs tests/axis_large_ranges.rs on the host with each maths backend alone,
# without and with the patch, in a scratch copy under $TMPDIR. No emulator, no
# device.
#
#   check.sh [--tick-labels <patch>] [--backend <name>]... [<library tree>]
#
# --tick-labels  apply that tick-labels.patch to the scratch copy first
# <library tree> is another checkout of embedded-charts (default: the one that
# holds this directory). It is only read. Without --backend all five maths
# backends run. A tree that already holds tick-labels gets
# 2-after-tick-labels.patch, any other gets 2-main.patch.
#
# Environment: TMPDIR (must be set), RUN_TIMEOUT (seconds for one test run,
# default 300).
#
# Exit status:
#   0  the test passes without the patch: the fault is gone
#   1  the known fault is there, and the patch cures it
#   2  wrong usage, or a tool is missing
#   3  build error, or the tick-labels patch does not apply
#   4  a test run timed out
#   5  unexpected result: the patch does not apply or does not cure the fault,
#      only some backends have the fault, or a step of this script failed
set -Eeuo pipefail
export LC_ALL=C
trap 'echo "check.sh: line $LINENO failed" >&2; exit 5' ERR

here=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
all=(floating-point libm-math fixed-point integer-math cordic-math)
new_test=tests/axis_large_ranges.rs

die() {
    echo "check.sh: $*" >&2
    exit 2
}

backends=()
tree=
tick_labels=
while [ $# -gt 0 ]; do
    case $1 in
        --tick-labels)
            if [ $# -lt 2 ] || [ ! -f "$2" ]; then
                die "--tick-labels needs a patch file"
            fi
            tick_labels=$(cd "$(dirname "$2")" && pwd)/$(basename "$2")
            shift
            ;;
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
limit=${RUN_TIMEOUT:-300}
[[ $limit =~ ^[1-9][0-9]*$ ]] || die "RUN_TIMEOUT is not a positive number"
tree=${tree:-$here/../../../..}
grep -qx 'name = "embedded-charts"' "$tree/Cargo.toml" 2>/dev/null ||
    die "$tree is not a checkout of embedded-charts"
tree=$(cd "$tree" && pwd)
[ -n "${TMPDIR:-}" ] || die "TMPDIR is not set"
for tool in cargo git tar timeout; do
    command -v "$tool" >/dev/null || die "$tool not found"
done

# Settings from outside that would change what is built.
unset CARGO_BUILD_TARGET CARGO_TARGET_DIR CARGO_BUILD_TARGET_DIR RUSTFLAGS \
    CARGO_ENCODED_RUSTFLAGS CARGO_BUILD_RUSTFLAGS

scratch=$(mktemp -d "$TMPDIR/axis-large.XXXXXX")
trap 'rm -rf "${scratch:?}"' EXIT
copy=$scratch/tree
mkdir "$copy"
# Not all of tests/: this directory is in it, with its build trees.
(cd "$tree" && tar -cf - Cargo.toml src examples benches tests/*.rs tests/common) |
    tar -C "$copy" -xf -
[ ! -f "$tree/Cargo.lock" ] || cp "$tree/Cargo.lock" "$copy"

# apply <git apply arguments>...: in the scratch copy. The ceiling keeps git
# from taking a repository above TMPDIR for the copy's own, in which case it
# would silently skip the patch.
apply() {
    (cd "$copy" && GIT_CEILING_DIRECTORIES=$scratch git apply "$@")
}

if [ -n "$tick_labels" ]; then
    apply "$tick_labels" || {
        echo "check.sh: $tick_labels does not apply" >&2
        exit 3
    }
    echo "Applied $tick_labels"
fi
if grep -q 'fn fraction_label' "$copy/src/axes/traits.rs"; then
    second=2-after-tick-labels.patch
else
    second=2-main.patch
fi

# The new test comes with the patch; the unpatched run needs it too.
if [ ! -f "$copy/$new_test" ]; then
    apply --include="$new_test" "$here/1-common.patch" || exit 5
fi
[ -f "$copy/$new_test" ]
tests=$(grep -cx '#\[test\]' "$copy/$new_test")

# run <label> <backend>: sets `passed` and `failed`.
run() {
    local log=$scratch/test.log status=0
    local cargo=(cargo test --no-default-features --features "$2"
        --test axis_large_ranges --target-dir "$scratch/target")
    if ! (cd "$copy" && "${cargo[@]}" --no-run) >"$log" 2>&1; then
        cat "$log" >&2
        echo "check.sh: build error ($1, $2)" >&2
        exit 3
    fi
    (cd "$copy" && timeout "$limit" "${cargo[@]}") >"$log" 2>&1 || status=$?
    if [ "$status" -eq 124 ]; then
        echo "check.sh: $1, $2 timed out" >&2
        exit 4
    fi
    local result
    result=$(grep '^test result: ' "$log") || {
        cat "$log" >&2
        echo "check.sh: no test result ($1, $2)" >&2
        exit 5
    }
    [[ $result =~ \ ([0-9]+)\ passed\;\ ([0-9]+)\ failed ]]
    passed=${BASH_REMATCH[1]}
    failed=${BASH_REMATCH[2]}
    [ $((passed + failed)) -eq "$tests" ] || {
        echo "check.sh: $1, $2 ran $((passed + failed)) of $tests tests" >&2
        exit 5
    }
    echo "$1 $2: $passed passed, $failed failed"
    grep -E '^test .* FAILED$' "$log" | sed 's/^/    /' || true
}

present=0
for backend in "${backends[@]}"; do
    run unpatched "$backend"
    [ "$failed" -eq 0 ] || present=$((present + 1))
done
if [ "$present" -eq 0 ]; then
    echo "check.sh: the fault is gone; the patch was not applied"
    exit 0
fi

for patch in 1-common.patch "$second"; do
    exclude=()
    # The test file is there already.
    [ "$patch" != 1-common.patch ] || exclude=(--exclude="$new_test")
    apply "${exclude[@]}" "$here/$patch" || {
        echo "check.sh: $patch does not apply" >&2
        exit 5
    }
    echo "Applied $patch"
done

bad=0
for backend in "${backends[@]}"; do
    run patched "$backend"
    [ "$failed" -eq 0 ] || bad=$((bad + 1))
done
if [ "$bad" -gt 0 ]; then
    echo "check.sh: the patch does not cure the fault with $bad backend(s)" >&2
    exit 5
fi
if [ "$present" -ne "${#backends[@]}" ]; then
    echo "check.sh: UNEXPECTED: only $present of ${#backends[@]} backends have the fault" >&2
    exit 5
fi
echo "Known fault: large axes are wrong; the patch cures it (${backends[*]})."
exit 1
