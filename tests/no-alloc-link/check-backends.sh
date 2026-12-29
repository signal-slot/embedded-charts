#!/usr/bin/env bash
# Links the no-alloc-link guard with every maths backend other than the default.
#
# The default build (what ci.yml links) uses floating-point. This script builds
# with --no-default-features and one other backend at a time, after checking
# with `cargo tree -e features` that floating-point really is off. aa_smooth
# needs floating-point and is left out of these builds.
#
# A build only counts if every binary in REQUIRED_BINS was built anew and has a
# `main` symbol: without the linker script an image links but is empty. The
# lists below are written out, so that something that disappears is noticed;
# the script also fails if the crate has a binary, a backend feature or a target
# that they lack. check-backends-selftest.sh shows that these faults fail.
#
# Usage: check-backends.sh [backend|target]...
# Without arguments: every backend on every target.
#
# Each backend has its own target directory, target/backends/<backend>, so they
# build in parallel; the targets of one backend build one after another. JOBS
# sets how many backends run at once (default: as cores and free memory allow).
# Lists and names (none with spaces) are split into words on purpose.
# shellcheck disable=SC2086,SC2013
set -eu

ALL_BACKENDS="libm-math fixed-point integer-math cordic-math"
ALL_TARGETS="thumbv6m-none-eabi thumbv7em-none-eabihf thumbv8m.main-none-eabi riscv32imac-unknown-none-elf"
USAGE="usage: $0 [backend|target]...
  backends: $ALL_BACKENDS
  targets:  $ALL_TARGETS"

# CDPATH can send the cd below to another checkout. Either RUSTFLAGS variable
# replaces the linker arguments in .cargo/config.toml.
unset CDPATH RUSTFLAGS CARGO_ENCODED_RUSTFLAGS
cd "$(dirname "$0")"

# The guard's binaries that build with every backend: all but aa_smooth.
REQUIRED_BINS="no-alloc-link aggregation animations axes_grid axis_scales color_theme
    custom_dashboard fills fluent_errors legends pie_bar platform_render prelude
    ring_buffer series_time streaming"
NM=$(command -v llvm-nm || command -v rust-nm || command -v nm) ||
    { echo "error: no llvm-nm, rust-nm or nm found" >&2; exit 2; }

# Succeeds if the first argument is one of the others.
listed() {
    local want=$1 item
    shift
    for item in "$@"; do
        [ "$item" != "$want" ] || return 0
    done
    return 1
}

# Fails if the lists above lack a source file of src/bin, a backend feature of
# Cargo.toml or a target of .cargo/config.toml, which would then go unchecked.
check_lists() {
    local f name status=0
    for f in src/bin/*.rs src/bin/*/main.rs; do
        [ -e "$f" ] || continue
        name=${f#src/bin/}
        name=${name%/main.rs}
        name=${name%.rs}
        if [ "$name" != aa_smooth ] && ! listed "$name" $REQUIRED_BINS; then
            echo "error: $f is not in REQUIRED_BINS"
            status=1
        fi
    done
    for name in $(sed -n '/^\[features\]/,/^\[dependencies\]/s/^\([A-Za-z0-9_-]*\) *=.*/\1/p' Cargo.toml); do
        if ! listed "$name" default floating-point $ALL_BACKENDS; then
            echo "error: feature $name of Cargo.toml is not in ALL_BACKENDS"
            status=1
        fi
    done
    for name in $(sed -n 's/^\[target\."\{0,1\}\([^]"]*\)"\{0,1\}\]$/\1/p' .cargo/config.toml); do
        if ! listed "$name" $ALL_TARGETS; then
            echo "error: target $name of .cargo/config.toml is not in ALL_TARGETS"
            status=1
        fi
    done
    return "$status"
}
check_lists >&2 || exit 1

backends=""
targets=""
for arg in "$@"; do
    case "$arg" in
        -h|--help) echo "$USAGE"; exit 0 ;;
        libm-math|fixed-point|integer-math|cordic-math) backends="$backends $arg" ;;
        thumbv*|riscv*) targets="$targets $arg" ;;
        *) echo "unknown argument: $arg" >&2; echo "$USAGE" >&2; exit 2 ;;
    esac
done
[ -n "$backends" ] || backends="$ALL_BACKENDS"
[ -n "$targets" ] || targets="$ALL_TARGETS"

# Backends at once: at most one per core and one per 1.5 GiB of free memory.
cores=$(nproc 2>/dev/null || echo 1)
jobs=${JOBS:-}
if [ -z "$jobs" ]; then
    jobs=$cores
    free_kb=$(awk '/^MemAvailable:/ { print $2 }' /proc/meminfo 2>/dev/null || true)
    if [ -n "$free_kb" ] && [ $((free_kb / 1572864)) -lt "$jobs" ]; then
        jobs=$((free_kb / 1572864))
    fi
fi
case "$jobs" in ''|*[!0-9]*) echo "JOBS must be a number: $jobs" >&2; exit 2 ;; esac
[ "$jobs" -ge 1 ] || jobs=1
count=$(echo $backends | wc -w)
[ "$jobs" -le "$count" ] || jobs=$count
# Share the cores between the cargo processes that run at once.
cargo_jobs=$((cores / jobs))
[ "$cargo_jobs" -ge 1 ] || cargo_jobs=1

# Fails unless embedded-charts has the backend on and every other one off.
check_features() {
    local backend=$1 target=$2 tree other
    tree=$(cargo tree --no-default-features --features "$backend" --target "$target" \
        -e features -i embedded-charts) || return 1
    if ! grep -F -q "embedded-charts feature \"$backend\"" <<<"$tree"; then
        echo "error: embedded-charts feature \"$backend\" is not enabled"
        return 1
    fi
    for other in floating-point $ALL_BACKENDS; do
        [ "$other" != "$backend" ] || continue
        if grep -F -q "embedded-charts feature \"$other\"" <<<"$tree"; then
            echo "$tree"
            echo "error: embedded-charts feature \"$other\" is enabled (feature tree above)"
            return 1
        fi
    done
}

# Fails unless every required binary is in the directory and has a main symbol,
# and no other binary is there (one declared outside src/bin would be).
check_images() {
    local b f status=0
    for f in "$1"/*; do
        if [ -f "$f" ] && [ -x "$f" ] && ! listed "${f##*/}" $REQUIRED_BINS; then
            echo "error: $f was built but is not in REQUIRED_BINS"
            status=1
        fi
    done
    for b in $REQUIRED_BINS; do
        if [ ! -f "$1/$b" ]; then
            echo "error: $1/$b was not built"
            status=1
        elif ! "$NM" "$1/$b" | grep ' T main$' >/dev/null; then
            echo "error: $1/$b has no 'T main' symbol; was the linker script applied?"
            status=1
        fi
    done
    return "$status"
}

# Checks and links one backend on every target; fails if any of them fails.
run_backend() {
    local backend=$1 dir="target/backends/$1" t f log status=0
    mkdir -p "$dir"
    # Two checks at once would overwrite each other's programs and logs.
    exec 9>"$dir/lock"
    flock 9
    for t in $targets; do
        log="$dir/$t.log"
        # So that a binary left by an earlier run cannot pass for this one.
        for f in "$dir/$t/release"/*; do
            if [ -f "$f" ] && [ -x "$f" ]; then rm -f "$f"; fi
        done
        if check_features "$backend" "$t" >"$log" 2>&1 &&
            cargo build --release --no-default-features --features "$backend" \
                --target "$t" --target-dir "$dir" --jobs "$cargo_jobs" >>"$log" 2>&1 &&
            check_images "$dir/$t/release" >>"$log" 2>&1; then
            echo "ok   $backend $t"
        else
            echo "FAIL $backend $t (log: $PWD/$log)"
            # One write, so that parallel backends do not interleave.
            printf '%s\n' "--- $backend $t ---
$(tail -n 40 "$log")
--- end of $backend $t ---" >&2
            status=1
        fi
    done
    return "$status"
}

echo "backends:$(printf ' %s' $backends); targets:$(printf ' %s' $targets); $jobs backend(s) at once"
pids=()
names=()
running=0
failed=""
next=0
for b in $backends; do
    if [ "$running" -ge "$jobs" ]; then
        wait "${pids[$next]}" || failed="$failed ${names[$next]}"
        next=$((next + 1))
        running=$((running - 1))
    fi
    run_backend "$b" &
    pids+=($!)
    names+=("$b")
    running=$((running + 1))
done
while [ "$next" -lt "${#pids[@]}" ]; do
    wait "${pids[$next]}" || failed="$failed ${names[$next]}"
    next=$((next + 1))
done

if [ -n "$failed" ]; then
    echo "FAILED backend(s):$failed" >&2
    exit 1
fi
echo "all requested backends link without floating-point and without a global allocator"
