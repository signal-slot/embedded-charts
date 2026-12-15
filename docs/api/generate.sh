#!/bin/sh
# Regenerates docs/api/public-api-{default,all-features}.txt. See docs/api/README.md.
# Usage: PUBLIC_API_LIST=/path/to/public-api-list docs/api/generate.sh   (from the repository root)
set -eu
P="${PUBLIC_API_LIST:-${CONNECTED_DEPS_DIR:-}/public-api-list/target/release/public-api-list}"
T="$(mktemp -d)"
trap 'rm -rf "$T"' EXIT
export CARGO_TARGET_DIR="$T"
cargo +nightly rustdoc --lib -- -Z unstable-options --output-format json
"$P" "$T/doc/embedded_charts.json" > docs/api/public-api-default.txt
cargo +nightly rustdoc --lib --all-features -- -Z unstable-options --output-format json
"$P" "$T/doc/embedded_charts.json" > docs/api/public-api-all-features.txt
