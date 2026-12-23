#!/usr/bin/env bash
# Tests the compare command with synthetic traces made from the host picture.
# Needs cargo only: no esp toolchain, no QEMU, no board.
#
#   hardware/m5stack-pixels/check-selftest.sh
#
# Exit codes: 0 all cases behaved as expected; 1 one did not; 2 cargo is
# missing or the crate does not build.
set -euo pipefail

here=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
command -v cargo >/dev/null || { echo "missing tool: cargo (https://rustup.rs)" >&2; exit 2; }
(cd "$here" && cargo build --release --locked --quiet) || exit 2
target_dir=${CARGO_TARGET_DIR:-target}
case $target_dir in /*) ;; *) target_dir=$here/$target_dir ;; esac
tool=$target_dir/release/m5stack-pixels

tmp=$(mktemp -d "${TMPDIR:-$target_dir}/m5-pixels-selftest.XXXXXX")
trap 'rm -rf "$tmp"' EXIT

failed=0

# expect <case> <exit code> <extended regex> <arguments of the tool>...
expect() {
    local name=$1 want=$2 pattern=$3 got=0 out
    shift 3
    out=$("$tool" "$@" 2>&1) || got=$?
    if [ "$got" = "$want" ] && grep -qE -- "$pattern" <<<"$out"; then
        echo "ok: $name"
    else
        printf 'FAIL: %s: exit %s (want %s), want a line matching %s in:\n%s\n' \
            "$name" "$got" "$want" "$pattern" "$out" >&2
        failed=1
    fi
}

"$tool" synth "$tmp/equal.trace"
for chart in line bar pie; do
    expect "equal picture, $chart" 0 "^$chart: 0 differing pixels\$" compare "$tmp/equal.trace"
done

"$tool" synth "$tmp/changed.trace" --change 20,30
expect "one changed pixel" 1 '^line: 1 differing pixels, first at x=20 y=30 ' compare "$tmp/changed.trace"
expect "one changed pixel, other chart" 1 '^bar: 0 differing pixels$' compare "$tmp/changed.trace"

"$tool" synth "$tmp/missing.trace" --omit pie
expect "missing chart" 1 '^pie: missing ' compare "$tmp/missing.trace"

# Cut inside a line, as when the writer is killed.
size=$(wc -c <"$tmp/equal.trace")
head -c $((size / 2 + 7)) "$tmp/equal.trace" >"$tmp/cut.trace"
expect "trace cut inside a line" 2 'cut or unknown trace' compare "$tmp/cut.trace"
# Cut between two lines: the last serial answer is incomplete.
head -n -3 "$tmp/equal.trace" >"$tmp/cut-lines.trace"
expect "trace cut between lines" 2 'cut trace' compare "$tmp/cut-lines.trace"

"$tool" synth "$tmp/outside.trace" --outside
expect "pixel outside the panel" 1 '^pixels outside the panel: 1$' compare "$tmp/outside.trace"

echo "not a trace" >"$tmp/unknown.trace"
expect "unknown trace" 2 'unknown trace' compare "$tmp/unknown.trace"
expect "no trace file" 2 'No such file' compare "$tmp/none.trace"
expect "wrong arguments" 2 '^usage: ' compare

[ "$failed" = 0 ] || exit 1
echo "OK: all cases"
