#!/usr/bin/env bash
# Draws axes and their grids through the public API with each maths backend and
# counts the grid lines that are missing. Host only; see README.md.
#
#   check.sh [--patch] [--tick-steps] [--backend <name>]... [<library tree>]
#
# --patch       apply grid-ticks.patch first
# --tick-steps  apply ../tick-steps/tick-steps.patch first; its hunk for
#               LogTickGenerator, which no grid uses, may be rejected
# <library tree> is another checkout of embedded-charts (default: the one that
# holds this directory). Without --backend all five maths backends run.
#
# Patches go into a copy of the tree under target/; the tree is not changed.
#
# Environment: RUN_TIMEOUT (seconds for one run, default 60).
#
# Exit status:
#   0  every grid has a line for every tick
#   1  lines are missing, as described in README.md
#   2  wrong usage, a tool is missing or a patch does not apply
#   3  build error
#   4  a run timed out
#   5  unexpected result, or a step of this script failed
set -Eeuo pipefail
export LC_ALL=C
trap 'echo "check.sh: line $LINENO failed" >&2; exit 5' ERR

here=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
all=(floating-point libm-math fixed-point integer-math cordic-math)

die() {
    echo "check.sh: $*" >&2
    exit 2
}

backends=()
tree=
patch=0
tick_steps=0
while [ $# -gt 0 ]; do
    case $1 in
        --patch) patch=1 ;;
        --tick-steps) tick_steps=1 ;;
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
limit=${RUN_TIMEOUT:-60}
[[ $limit =~ ^[1-9][0-9]*$ ]] || die "RUN_TIMEOUT is not a positive number"
tree=${tree:-$here/../../../..}
grep -qx 'name = "embedded-charts"' "$tree/Cargo.toml" 2>/dev/null ||
    die "$tree is not a checkout of embedded-charts"
tree=$(cd "$tree" && pwd)
[[ $tree != *[\"\\\#]* ]] || die "the tree path must not hold a quote, a backslash or #"
for tool in cargo git tar timeout; do
    command -v "$tool" >/dev/null || die "$tool not found"
done

target=${CARGO_TARGET_DIR:-$here/target}
mkdir -p "$target"
target=$(cd "$target" && pwd)

# The library and the example as they are built: copies in a directory of this
# run, so that neither the tree nor this directory changes.
work=$(mktemp -d "$target/work.XXXXXX")
trap 'rm -rf "$work"' EXIT
mkdir "$work/tree" "$work/example"
tar -C "$tree" --exclude=target --exclude=.git -cf - . | tar -C "$work/tree" -xf -
cp -r "$here/Cargo.toml" "$here/src" "$work/example/"
[ ! -f "$here/Cargo.lock" ] || cp "$here/Cargo.lock" "$work/example/"
sed -i "s#path = \"../../../..\"#path = \"$work/tree\"#" "$work/example/Cargo.toml"
grep -qF "path = \"$work/tree\"" "$work/example/Cargo.toml"

# git must not take the copy for a part of a surrounding repository
apply() {
    (cd "$work/tree" && GIT_CEILING_DIRECTORIES="$work" git apply "$@")
}

if [ "$tick_steps" = 1 ]; then
    steps=$here/../tick-steps/tick-steps.patch
    [ -f "$steps" ] || die "$steps not found"
    apply --reject "$steps" >"$work/apply.log" 2>&1 || true
    rejects=$(cd "$work/tree" && find src -name '*.rej')
    if [ -n "$rejects" ]; then
        # Only the hunk that starts in LogTickGenerator may be left out
        if [ "$rejects" != src/axes/ticks.rs.rej ] ||
            [ "$(grep -c '^@@' "$work/tree/$rejects")" != 1 ] ||
            ! grep -q '^@@.*LogTickGenerator' "$work/tree/$rejects"; then
            cat "$work/apply.log" >&2
            die "tick-steps.patch does not apply"
        fi
        echo "tick-steps.patch: the LogTickGenerator hunk was rejected"
    fi
    grep -q 'fn next_multiple' "$work/tree/src/axes/ticks.rs" || die "tick-steps.patch does not apply"
fi
if [ "$patch" = 1 ]; then
    apply "$here/grid-ticks.patch" || die "grid-ticks.patch does not apply"
fi

status=0
# The worst result wins: 5, then 4, then 1
note() {
    if [ "$1" -gt "$status" ]; then status=$1; fi
}

for backend in "${backends[@]}"; do
    echo "== $backend"
    # A new copy has a new path, so cargo cannot reuse an old program
    cargo build --release --quiet --manifest-path "$work/example/Cargo.toml" \
        --features "$backend" --target-dir "$target/$backend" || {
        echo "check.sh: build failed" >&2
        exit 3
    }
    code=0
    timeout "$limit" "$target/$backend/release/grid-ticks" || code=$?
    case $code in
        0 | 1) note "$code" ;;
        124) note 4 ;;
        *) note 5 ;;
    esac
done
echo "check.sh: exit $status"
exit "$status"
