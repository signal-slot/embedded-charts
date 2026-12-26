#!/usr/bin/env bash
# Links the no-alloc-link guard with every maths backend other than the default.
#
# The default build (what ci.yml links) uses floating-point. This script builds
# with --no-default-features and one other backend at a time, after checking
# with `cargo tree -e features` that floating-point really is off. aa_smooth
# needs floating-point and is left out of these builds.
#
# Usage: check-backends.sh [backend|target]...
# Without arguments: every backend on every target.
#
# Each backend has its own target directory, target/backends/<backend>, so they
# build in parallel; the targets of one backend build one after another. JOBS
# sets how many backends run at once (default: as cores and free memory allow).
# The backend and target lists are split into words on purpose.
# shellcheck disable=SC2086
set -eu

ALL_BACKENDS="libm-math fixed-point integer-math cordic-math"
ALL_TARGETS="thumbv6m-none-eabi thumbv7em-none-eabihf thumbv8m.main-none-eabi riscv32imac-unknown-none-elf"
USAGE="usage: $0 [backend|target]...
  backends: $ALL_BACKENDS
  targets:  $ALL_TARGETS"

cd "$(dirname "$0")"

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

# Fails unless embedded-charts has the backend on and floating-point off.
check_features() {
    local backend=$1 target=$2 tree
    tree=$(cargo tree --no-default-features --features "$backend" --target "$target" \
        -e features -i embedded-charts) || return 1
    if ! grep -F -q "embedded-charts feature \"$backend\"" <<<"$tree"; then
        echo "error: embedded-charts feature \"$backend\" is not enabled"
        return 1
    fi
    if grep -F -q 'embedded-charts feature "floating-point"' <<<"$tree"; then
        echo "$tree"
        echo "error: embedded-charts feature \"floating-point\" is enabled (feature tree above)"
        return 1
    fi
}

# Checks and links one backend on every target; fails if any of them fails.
run_backend() {
    local backend=$1 dir="target/backends/$1" t log status=0
    mkdir -p "$dir"
    for t in $targets; do
        log="$dir/$t.log"
        if check_features "$backend" "$t" >"$log" 2>&1 &&
            cargo build --release --no-default-features --features "$backend" \
                --target "$t" --target-dir "$dir" --jobs "$cargo_jobs" >>"$log" 2>&1; then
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
