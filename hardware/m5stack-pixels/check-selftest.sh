#!/usr/bin/env bash
# Tests the compare command with synthetic traces made from the host picture,
# and check.sh with stand-ins for cargo and the boot script.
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
# shellcheck disable=SC2317,SC2329 # called by the EXIT trap
cleanup() {
    local pid
    for pid in $(jobs -p); do
        kill -KILL -- "-$pid" 2>/dev/null || true
    done
    rm -rf "$tmp"
}
trap cleanup EXIT
trap 'exit 129' HUP
trap 'exit 130' INT
trap 'exit 143' TERM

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

"$tool" synth "$tmp/dark.trace" --dark
expect "backlight off" 1 '^backlight off at the end \(GPIO32 low\): 1$' compare "$tmp/dark.trace"

# The largest address window a trace can set: 0x10000 columns and rows. Two
# pixels go into the label strip, which is not compared.
register() {
    printf "memory_region_ops_write cpu 0 mr 0x0 addr %s value %s size 4 name 'synthetic'\n" "$1" "$2"
}
dc_low() { register 0x3ff4400c 0x8000000; }
dc_high() { register 0x3ff44008 0x8000000; }
# send <word> <bytes>: one SPI2 transfer, first byte in the low end of the word.
send() {
    register 0x3ff64080 "$1"
    register 0x3ff64028 $(($2 * 8 - 1))
    register 0x3ff64000 0x40000
}
{
    cat "$tmp/equal.trace"
    for command in 0x2a 0x2b; do
        dc_low && send "$command" 1
        dc_high && send 0xffff0000 4
    done
    dc_low && send 0x2c 1
    dc_high && send 0 4
} >"$tmp/window.trace"
expect "largest window, write not finished" 2 'inside a memory write' compare "$tmp/window.trace"
# A no-operation command ends the write.
{ dc_low && send 0 1; } >>"$tmp/window.trace"
expect "largest window" 0 '^line: 0 differing pixels$' compare "$tmp/window.trace"

echo "not a trace" >"$tmp/unknown.trace"
expect "unknown trace" 2 'unknown trace' compare "$tmp/unknown.trace"
expect "no trace file" 2 'No such file' compare "$tmp/none.trace"
expect "wrong arguments" 2 '^usage: ' compare

# check.sh, copied into two scratch checkouts. The stand-in for cargo makes a
# "comparison tool" that names its checkout; STUB_TRIPLE acts like `build.target`
# in a cargo config, STUB_HANG like a long build.
mkdir "$tmp/bin"
cat >"$tmp/bin/cargo" <<'SH'
#!/usr/bin/env bash
dir=${CARGO_TARGET_DIR:-${CARGO_BUILD_TARGET_DIR:-target}}
json=
while [ $# -gt 0 ]; do
    case $1 in
    --target-dir) dir=$2 ;;
    --message-format=json*) json=1 ;;
    esac
    shift
done
if [ -n "${STUB_HANG:-}" ]; then
    sleep 60 &
    echo $! >"$STUB_PID"
    wait
fi
dir=$dir${STUB_TRIPLE:+/$STUB_TRIPLE}/release
mkdir -p "$dir"
printf '#!/bin/sh\necho "tool of %s"\n' "$PWD" >"$dir/m5stack-pixels"
chmod +x "$dir/m5stack-pixels"
[ -z "$json" ] || printf '{"executable":"%s/m5stack-pixels"}\n' "$(cd "$dir" && pwd)"
SH
chmod +x "$tmp/bin/cargo"
root=$(cd "$tmp" && pwd -P)
for c in a b; do
    mkdir -p "$root/$c/m5stack-pixels"
    cp "$here/check.sh" "$root/$c/m5stack-pixels/"
    echo 'exit 0' >"$root/$c/m5stack-boot-check.sh"
done
a=$root/a/m5stack-pixels
mkdir "$tmp/scratch"

# script <case> <exit code> <extended regex> [VARIABLE=VALUE...]: runs checkout
# a's check.sh from $root.
script() {
    local name=$1 want=$2 pattern=$3 got=0 out
    shift 3
    out=$(cd "$root" && env -u CARGO_TARGET_DIR -u CARGO_BUILD_TARGET_DIR -u PIXEL_TRACE \
        PATH="$tmp/bin:$PATH" TMPDIR="$tmp/scratch" "$@" bash "$a/check.sh" 2>&1) || got=$?
    if [ "$got" = "$want" ] && grep -qE -- "$pattern" <<<"$out"; then
        echo "ok: $name"
    else
        printf 'FAIL: %s: exit %s (want %s), want a line matching %s in:\n%s\n' \
            "$name" "$got" "$want" "$pattern" "$out" >&2
        failed=1
    fi
}

# While a boots, b builds its tool in the same target directory.
cat >"$root/a/m5stack-boot-check.sh" <<SH
PIXEL_TRACE= bash "$root/b/m5stack-pixels/check.sh" >/dev/null
SH
script "shared CARGO_TARGET_DIR" 0 "^tool of $a\$" CARGO_TARGET_DIR="$root/shared"
echo 'exit 0' >"$root/a/m5stack-boot-check.sh"

# A tool left in the crate's target directory must not stand in for the new one.
stale() {
    mkdir -p "$a/target/release"
    printf '#!/bin/sh\necho stale tool\n' >"$a/target/release/m5stack-pixels"
    chmod +x "$a/target/release/m5stack-pixels"
}
stale
script "CARGO_BUILD_TARGET_DIR" 0 "^tool of $a\$" CARGO_BUILD_TARGET_DIR="$root/other"
stale
script "build.target in a cargo config" 0 "^tool of $a\$" STUB_TRIPLE=some-triple

# The boot script gets the same directory, from the caller's relative one.
# shellcheck disable=SC2016 # for the stand-in to expand
echo 'echo "boot target $CARGO_TARGET_DIR"' >"$root/a/m5stack-boot-check.sh"
script "relative CARGO_TARGET_DIR" 0 "^boot target $root/rel/m5-pixels-[0-9]+\$" CARGO_TARGET_DIR=rel

# QEMU reads `%d` in the name as its process number, so it would write elsewhere
# and the old file would be compared.
echo old >"$tmp/old%d.trace"
echo 'exit 0' >"$root/a/m5stack-boot-check.sh"
script "PIXEL_TRACE with %" 2 "must not contain '%'" PIXEL_TRACE="$tmp/old%d.trace"

# Signals to check.sh alone: it ends at once, after the boot has cleaned up.
# The stand-in boot keeps a scratch directory and an "emulator".
cat >"$root/a/m5stack-boot-check.sh" <<'SH'
set -eu
dir=$(mktemp -d "$TMPDIR/boot.XXXXXX")
sleep 60 &
emulator=$!
trap 'kill "$emulator" 2>/dev/null || true; wait "$emulator" || true; rm -rf "$dir"' EXIT
trap 'exit 143' TERM
echo "$emulator" >"$STUB_PID"
wait "$emulator"
SH

# signal <case> <signal> <exit code> [VARIABLE=VALUE...]
signal() {
    local name=$1 sig=$2 want=$3 got=0 pid i bad=
    shift 3
    rm -f "$tmp/stub.pid"
    # Job control, so that SIGINT is not ignored in the background.
    set -m
    # bash cannot trap a signal that was ignored when it started, as under nohup
    # (a CI runner may be started so): check.sh gets the default actions.
    (cd "$root" && exec env --default-signal=HUP,INT,TERM -u CARGO_TARGET_DIR -u CARGO_BUILD_TARGET_DIR -u PIXEL_TRACE \
        PATH="$tmp/bin:$PATH" TMPDIR="$tmp/scratch" STUB_PID="$tmp/stub.pid" "$@" \
        bash "$a/check.sh" >/dev/null 2>&1) &
    pid=$!
    set +m
    for ((i = 0; i < 100; i++)); do
        [ ! -s "$tmp/stub.pid" ] || break
        sleep 0.1
    done
    kill -s "$sig" "$pid" 2>/dev/null || true
    for ((i = 0; i < 100; i++)); do
        kill -0 "$pid" 2>/dev/null || break
        sleep 0.1
    done
    if kill -0 "$pid" 2>/dev/null; then
        bad="still runs after 10 s"
        kill -KILL -- "-$pid"
    fi
    wait "$pid" || got=$?
    [ -n "$bad" ] || [ "$got" = "$want" ] || bad="exit $got, want $want"
    if [ ! -s "$tmp/stub.pid" ]; then
        bad="the stand-in did not start"
    elif kill -0 "$(cat "$tmp/stub.pid")" 2>/dev/null; then
        bad="${bad:-the emulator still runs}"
        kill "$(cat "$tmp/stub.pid")"
    fi
    [ -z "$(ls -A "$tmp/scratch")" ] || bad="${bad:-left behind: $(ls -A "$tmp/scratch")}"
    rm -rf "${tmp:?}/scratch"/*
    if [ -z "$bad" ]; then
        echo "ok: $name"
    else
        echo "FAIL: $name: $bad" >&2
        failed=1
    fi
}

signal "SIGHUP during the boot" HUP 129
signal "SIGINT during the boot" INT 130
signal "SIGTERM during the boot" TERM 143
signal "SIGTERM during the build" TERM 143 STUB_HANG=1

[ "$failed" = 0 ] || exit 1
echo "OK: all cases"
