#!/usr/bin/env bash
# Counts the unusable results of calculate_nice_range, or shows what a chart
# does with them, for all five maths backends. Runs on the host.
#
#   run.sh counts|effect [<patch>...]
#
# The committed tree (HEAD) is copied to a scratch directory, the patches are
# applied to the copy in order, and the probe is built there.
set -euo pipefail

here=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
root=$(git -C "$here" rev-parse --show-toplevel)
mode=${1:-}
[[ $mode == counts || $mode == effect ]] || { echo "usage: run.sh counts|effect [<patch>...]" >&2; exit 2; }
shift
patches=()
for p in "$@"; do patches+=("$(realpath -e "$p")"); done

scratch=$(mktemp -d "${TMPDIR:?set TMPDIR to a directory on disk}/nice-range.XXXXXX")
trap 'rm -rf "${scratch:?}"' EXIT
git -C "$root" archive HEAD | tar -x -C "$scratch"
for p in "${patches[@]}"; do (cd "$scratch" && git apply "$p"); done
probe=$scratch/tests/no-std-run/findings/nice-range-float/probe
mkdir -p "$probe"
cp -r "$here/probe/Cargo.toml" "$here/probe/Cargo.lock" "$here/probe/src" "$probe/"

for backend in floating-point libm-math fixed-point integer-math cordic-math; do
    echo "=== $backend"
    (cd "$probe" && CARGO_TARGET_DIR=$scratch/target cargo run --quiet --release --locked \
        --features "$backend" -- "$mode")
done
