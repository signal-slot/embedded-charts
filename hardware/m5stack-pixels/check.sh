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
# start; 2 a tool is missing or the arguments are wrong. 129, 130 or 143 if
# stopped by SIGHUP, SIGINT or SIGTERM.
#
# Environment (optional):
#   PIXEL_TRACE  keep the trace (about 120 MB) in this file. Without it the trace
#                is written below TMPDIR (or, without TMPDIR, the cargo target
#                directory) and removed at the end. A name with `%` is refused:
#                QEMU would write to another file.
#   CARGO_TARGET_DIR, CARGO_BUILD_TARGET_DIR
#                relative to the caller; each checkout gets its own
#                subdirectory there, which the boot script uses too.
set -euo pipefail

here=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd -P)

if [ $# -gt 1 ] || [[ ${1:-} == -* ]]; then
    printf 'usage: %s [ELF]\n' "${0##*/}" >&2
    exit 2
fi
command -v cargo >/dev/null || { echo "missing tool: cargo (https://rustup.rs)" >&2; exit 2; }

trace=${PIXEL_TRACE:-}
if [[ $trace == *%* ]]; then
    echo "${0##*/}: PIXEL_TRACE must not contain '%'" >&2
    exit 2
fi

# In a shared target directory, another checkout can replace the comparison tool
# while the firmware boots. So each checkout gets its own directory there.
target_dir=${CARGO_TARGET_DIR:-${CARGO_BUILD_TARGET_DIR:-}}
if [ -n "$target_dir" ]; then
    command -v cksum >/dev/null || { echo "missing tool: cksum (GNU coreutils)" >&2; exit 2; }
    case $target_dir in /*) ;; *) target_dir=$PWD/$target_dir ;; esac
    checkout=$(printf %s "$here" | cksum)
    target_dir=$target_dir/m5-pixels-${checkout%% *}
    export CARGO_TARGET_DIR=$target_dir
else
    target_dir=$here/target
fi

tmp=
trap 'if [ -n "$tmp" ]; then rm -rf "$tmp"; fi' EXIT

# stop <exit code>: ends what `run` started, waits until it has cleaned up, and
# exits.
stop() {
    trap '' HUP INT TERM
    local pid
    for pid in $(jobs -p); do
        kill -TERM -- "-$pid" 2>/dev/null || true
    done
    wait
    exit "$1"
}
trap 'stop 129' HUP
trap 'stop 130' INT
trap 'stop 143' TERM

# run <command>...: in the background, so that a signal interrupts `wait`, and in
# a process group of its own, so that `stop` reaches its children too.
run() {
    local rc=0
    set -m
    "$@" </dev/null &
    set +m
    wait "$!" || rc=$?
    return "$rc"
}

scratch=${TMPDIR:-$target_dir}
mkdir -p "$scratch"
tmp=$(mktemp -d "$scratch/m5-pixel-check.XXXXXX")
trace=${trace:-$tmp/qemu.trace}

# The tool is built first, with the normal host toolchain: whatever in the
# environment selects another one is dropped, as in the boot script.
build_tool() {
    cd "$here" && exec env -u RUSTUP_TOOLCHAIN -u RUSTC -u CARGO -u CARGO_BUILD_TARGET \
        cargo build --release --locked --quiet --target-dir "$target_dir" \
        --message-format=json-render-diagnostics
}
run build_tool >"$tmp/build.json" || {
    echo "FAIL: the comparison tool (hardware/m5stack-pixels) does not build" >&2
    exit 1
}
# Cargo names the program it built: a `build.target` in a cargo config moves it.
tool=$(sed -n 's/.*"executable":"\([^"]*\)".*/\1/p' "$tmp/build.json")
[ -f "$tool" ] || {
    echo "FAIL: cargo did not name exactly one existing comparison tool" >&2
    exit 1
}

# The boot script's exit codes mean the same here.
PIXEL_TRACE=$trace run bash "$here/../m5stack-boot-check.sh" "$@" || exit $?

rc=0
run "$tool" compare "$trace" || rc=$?
if [ "$rc" != 0 ]; then
    echo "FAIL: the panel pixels do not match the host picture, or cannot be read from the trace" >&2
    exit 1
fi
echo "OK: line, bar and pie on the emulated panel match the host picture (emulator, not a board)"
