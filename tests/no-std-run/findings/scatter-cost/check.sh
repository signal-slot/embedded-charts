#!/usr/bin/env bash
# Checks scatter-cost.patch: applies it to a scratch copy of a committed tree,
# runs the scatter tests there with each maths backend (the files tests/*scatter*.rs
# and the unit tests of src/chart/scatter.rs), and runs
# tests/dashboard_panel_target_charts.rs, which the patch changes, with all
# features. It does not count instructions or stack.
#
#   check.sh [--target-dir <dir>] [<commit>]
#
# <commit> is the library to check (default: HEAD). The working tree is only
# read, apart from the patch next to this script. The copy goes to a new
# directory under $TMPDIR, else under target/, and is removed at the end;
# --target-dir keeps the build for the next run.
#
# Exit status:
#   0  the patch applies (or the library contains it already) and all tests pass
#   1  a test fails or a backend ran no test
#   2  wrong usage, or a tool is missing
#   3  the patch does not apply, or a build failed
set -Eeuo pipefail
export LC_ALL=C CARGO_TERM_COLOR=never
trap 'echo "check.sh: line $LINENO failed" >&2; exit 3' ERR

here=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
patch=$here/scatter-cost.patch
backends=(floating-point libm-math fixed-point integer-math cordic-math)

stop() {
    echo "check.sh: ${*:2}" >&2
    exit "$1"
}

commit='' target=''
while [ $# -gt 0 ]; do
    case $1 in
        --target-dir)
            [ $# -ge 2 ] || stop 2 "--target-dir needs a value"
            target=$2
            shift
            ;;
        -h | --help)
            sed -n '2,/^set /{/^set /d;s/^# \{0,1\}//;p}' "${BASH_SOURCE[0]}"
            exit 0
            ;;
        -*) stop 2 "unknown option '$1'" ;;
        *)
            [ -z "$commit" ] || stop 2 "only one commit"
            commit=$1
            ;;
    esac
    shift
done
for tool in cargo git tar; do
    command -v "$tool" >/dev/null || stop 2 "$tool not found"
done
[ -f "$patch" ] || stop 2 "$patch is missing"
root=$(git -C "$here" rev-parse --show-toplevel) || stop 2 "not in a git repository"
rev=$(git -C "$root" rev-parse --verify --quiet "${commit:-HEAD}^{commit}") ||
    stop 2 "no commit '${commit:-HEAD}'"
[ -z "$target" ] || { mkdir -p "$target" && target=$(cd "$target" && pwd); }

base=${TMPDIR:-$root/target}
mkdir -p "$base"
work=$(mktemp -d "$base/scatter-cost.XXXXXX")
# Absolute: a relative ceiling makes `git apply` skip every patch silently
work=$(cd "$work" && pwd)
trap 'rm -rf "${work:?}"' EXIT

# Settings from outside that would change what is built or where
unset CARGO_BUILD_TARGET CARGO_TARGET_DIR CARGO_BUILD_TARGET_DIR RUSTFLAGS \
    CARGO_ENCODED_RUSTFLAGS CARGO_BUILD_RUSTFLAGS "${!CARGO_PROFILE_@}"
export CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0 CARGO_INCREMENTAL=0
target=${target:-$work/target}

tree=$work/tree
mkdir "$tree"
git -C "$root" archive "$rev" | tar -x -C "$tree"
cd "$tree"
export GIT_CEILING_DIRECTORIES=$work
if git apply "$patch" 2>"$work/apply.log"; then
    echo "Library ${rev:0:12} with scatter-cost.patch"
elif git apply --reverse --check "$patch" 2>/dev/null; then
    echo "Library ${rev:0:12} contains scatter-cost.patch already"
else
    cat "$work/apply.log" >&2
    stop 3 "the patch does not apply to ${rev:0:12}"
fi

tests=()
for file in tests/*scatter*.rs; do
    name=${file#tests/}
    tests+=(--test "${name%.rs}")
done

bad=0
# run <label> <cargo test option>...: build, run, and count the passed tests
run() {
    local label=$1 log=$work/test.log passed
    shift
    if ! cargo test --locked --target-dir "$target" "$@" --no-run >"$log" 2>&1; then
        cat "$log" >&2
        stop 3 "build failed: $label"
    fi
    # The filter after `--` is given to `run` in FILTER
    if ! cargo test --locked --target-dir "$target" "$@" --no-fail-fast \
        -- ${FILTER:+"$FILTER"} >"$log" 2>&1; then
        cat "$log"
        echo "FAIL  $label"
        bad=1
        return
    fi
    passed=$(awk '/^test result:/ { sum += $4 } END { print sum + 0 }' "$log")
    if [ "$passed" -eq 0 ]; then
        echo "FAIL  $label: no test ran"
        bad=1
    else
        echo "ok    $label: $passed tests passed"
    fi
}

for backend in "${backends[@]}"; do
    features=(--no-default-features --features "basic-charts,scatter,$backend")
    run "$backend: tests/*scatter*.rs" "${features[@]}" "${tests[@]}"
    FILTER=chart::scatter:: run "$backend: unit tests of scatter.rs" "${features[@]}" --lib
done
run "all features: dashboard_panel_target_charts" --all-features \
    --test dashboard_panel_target_charts

if [ "$bad" = 0 ]; then echo "PASS ($SECONDS s)"; else echo "FAIL ($SECONDS s)"; fi
exit "$bad"
