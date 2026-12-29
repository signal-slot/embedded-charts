#!/usr/bin/env bash
# Run the robustness property tests under default features, --all-features and
# each math backend. Honours PROPTEST_CASES from the environment.
set -euo pipefail

usage() {
    cat <<'USAGE'
Usage: scripts/robustness_matrix.sh [NAME]

Runs the tests/robustness_*.rs property tests (all of them, or only
`--test NAME` when NAME is given, e.g. robustness_smoke) under:
  1. default features
  2. --all-features
  3. each math backend: libm-math fixed-point integer-math cordic-math
     (--no-default-features with the chart feature set)

Environment: PROPTEST_CASES raises the number of cases per property.
USAGE
}

case "${1:-}" in
    -h|--help) usage; exit 0 ;;
esac

cd "$(dirname "$0")/.."

if [ "$#" -gt 1 ]; then usage >&2; exit 2; fi

if [ "$#" -eq 1 ]; then
    tests=("$1")
else
    tests=()
    for f in tests/robustness_*.rs; do
        [ -e "$f" ] || continue
        f=${f##*/}
        tests+=("${f%.rs}")
    done
fi
[ "${#tests[@]}" -gt 0 ] || { echo "no robustness tests found" >&2; exit 1; }

targets=()
for t in "${tests[@]}"; do targets+=(--test "$t"); done

# smooth-curves and anti-aliasing are left out: they need floating-point, which
# the non-float backends below must not enable.
FEATURES="basic-charts,advanced-charts,heatmap,box-plot,error-bars,interaction,animations"

echo "== default features"
cargo test "${targets[@]}"

echo "== --all-features"
cargo test --all-features "${targets[@]}"

for backend in libm-math fixed-point integer-math cordic-math; do
    echo "== backend: $backend"
    cargo test --no-default-features --features "$FEATURES,$backend" "${targets[@]}"
done
