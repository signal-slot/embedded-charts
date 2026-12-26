#!/usr/bin/env bash
# Boots hardware/m5stack-core-basic in an emulated ESP32, lets it draw line, bar
# and pie (`std`) and compares the pixels it sends to its panel with the host
# picture of the same commit (see README.md). No board is used: a pass is not an
# on-board result.
#
#   hardware/m5stack-pixels/check.sh [ELF]
#
# The boot is done by hardware/m5stack-boot-check.sh: ELF, the tools it needs and
# its environment variables are described there.
#
# Exit codes: 0 no differing pixel; 1 a difference, a missing chart, a trace that
# cannot be read, or the firmware or a tool of this repository does not build or
# start; 2 a tool is missing or the arguments are wrong.
#
# Environment (optional):
#   PIXEL_TRACE  keep the trace (about 45 MB) in this file. Without it the trace
#                is written below TMPDIR (or, without TMPDIR, the cargo target
#                directory) and removed at the end.
set -euo pipefail

here=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)

if [ $# -gt 1 ] || [[ ${1:-} == -* ]]; then
    printf 'usage: %s [ELF]\n' "${0##*/}" >&2
    exit 2
fi
command -v cargo >/dev/null || { echo "missing tool: cargo (https://rustup.rs)" >&2; exit 2; }

# The tool is built first, with the normal host toolchain: whatever in the
# environment selects another one is dropped, as in the boot script.
(cd "$here" && env -u RUSTUP_TOOLCHAIN -u RUSTC -u CARGO -u CARGO_BUILD_TARGET \
    cargo build --release --locked --quiet) || {
    echo "FAIL: the comparison tool (hardware/m5stack-pixels) does not build" >&2
    exit 1
}
target_dir=${CARGO_TARGET_DIR:-target}
case $target_dir in /*) ;; *) target_dir=$here/$target_dir ;; esac
tool=$target_dir/release/m5stack-pixels

tmp=
trap 'if [ -n "$tmp" ]; then rm -rf "$tmp"; fi' EXIT
trap 'exit 130' INT
trap 'exit 143' TERM

trace=${PIXEL_TRACE:-}
if [ -z "$trace" ]; then
    scratch=${TMPDIR:-$target_dir}
    mkdir -p "$scratch"
    tmp=$(mktemp -d "$scratch/m5-pixel-check.XXXXXX")
    trace=$tmp/qemu.trace
fi

# The boot script's exit codes mean the same here.
PIXEL_TRACE=$trace bash "$here/../m5stack-boot-check.sh" "$@" || exit $?

rc=0
"$tool" compare "$trace" || rc=$?
if [ "$rc" != 0 ]; then
    echo "FAIL: the panel pixels do not match the host picture, or cannot be read from the trace" >&2
    exit 1
fi
echo "OK: line, bar and pie on the emulated panel match the host picture (emulator, not a board)"
