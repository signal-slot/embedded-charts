#!/usr/bin/env bash
# Counts the Cortex-M instructions that one frame of each chart type takes,
# without a board: builds tests/instr-count for thumbv8m.main-none-eabi
# (Cortex-M33 without FPU, release, opt-level "s", LTO) and runs it on QEMU
# mps2-an505 with `-icount shift=0`, where SysTick ticks once per 50
# instructions. These are emulated instruction counts, not time on a board.
#
# Usage: scripts/instr_count.sh [--check] [--backend <name>] [--target <triple>]
#                               [--calibration-expect <instructions>]
#
#   --check        also fail if a scene needs more instructions than its limit
#                  in tests/instr-count/limits.txt, or if a scene has no limit
#                  or a limit no scene; floating-point backend and the default
#                  target only
#   --backend <name>  math backend of the library: floating-point (default),
#                  fixed-point, integer-math, cordic-math or libm-math
#   --target <triple>
#                  thumbv8m.main-none-eabi (default), or thumbv6m-none-eabi:
#                  ARMv6-M code, run on the Cortex-M3 model of mps2-an385,
#                  where SysTick ticks once per 40 instructions
#   --calibration-expect <instructions>
#                  replace the known length of the calibration loop (2000000),
#                  to check that a wrong count makes the run fail
#   -h, --help     show this text
#
# Needs: cargo, the target and qemu-system-arm with the mps2-an505 (or, for
# thumbv6m, mps2-an385) machine ($QEMU_SYSTEM_ARM, else from PATH). Nothing is
# installed.
# Build output goes to tests/instr-count/target.
#
# Every scene is built and run as an image of its own.
#
# Exit status: 0 a row for every scene; 1 a build or run failed, the
# calibration was off, a count was unstable or too long for SysTick, a draw
# returned an error, or --check failed; 2 bad usage or a missing tool.
#
# See tests/instr-count/README.md.
set -euo pipefail

# Each scene is an image of its own: the cargo feature of the same name.
SCENES=(gauge gauge3extra scatter32 stackedbar3x6 stackedline3x16 curve16
    heatmap8x4 boxplot5 errorbars8 legend3 lineaxesgridlegend dashboard2x2)

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
CRATE="$ROOT/tests/instr-count"
LIMITS="$CRATE/limits.txt"

log() { echo "$*" >&2; }
die() { log "error: $1"; exit "${2:-1}"; }

backend="floating-point"
TARGET=thumbv8m.main-none-eabi
expect=""
check=0
while [ $# -gt 0 ]; do
    case "$1" in
        --check) check=1; shift ;;
        --backend)
            [ $# -ge 2 ] || die "--backend needs a value" 2
            backend="$2"; shift 2 ;;
        --backend=*) backend="${1#--backend=}"; shift ;;
        --target)
            [ $# -ge 2 ] || die "--target needs a value" 2
            TARGET="$2"; shift 2 ;;
        --target=*) TARGET="${1#--target=}"; shift ;;
        --calibration-expect)
            [ $# -ge 2 ] || die "--calibration-expect needs a value" 2
            expect="$2"; shift 2 ;;
        --calibration-expect=*) expect="${1#--calibration-expect=}"; shift ;;
        -h|--help) sed -n '2,/^set -euo/p' "${BASH_SOURCE[0]}" | sed '$d; s/^# \{0,1\}//'; exit 0 ;;
        *) die "unknown argument: $1 (see --help)" 2 ;;
    esac
done
case "$backend" in
    floating-point|fixed-point|integer-math|cordic-math|libm-math) ;;
    *) die "unknown backend '$backend' (floating-point, fixed-point, integer-math, cordic-math, libm-math)" 2 ;;
esac
case "$TARGET" in
    thumbv8m.main-none-eabi) MACHINE=mps2-an505 CPU=cortex-m33 ;;
    thumbv6m-none-eabi) MACHINE=mps2-an385 CPU=cortex-m3 ;;
    *) die "unknown target '$TARGET' (thumbv8m.main-none-eabi, thumbv6m-none-eabi)" 2 ;;
esac
if [ "$check" -eq 1 ] && [ "$TARGET" != thumbv8m.main-none-eabi ]; then
    die "--check cannot be used with --target $TARGET: the limits were measured for ARMv8-M (thumbv8m.main-none-eabi) only" 2
fi
if [ "$check" -eq 1 ] && [ "$backend" != floating-point ]; then
    die "--check cannot be used with --backend $backend: the limits apply to the floating-point backend only" 2
fi
if [ -n "$expect" ] && ! [[ "$expect" =~ ^[0-9]{1,9}$ ]]; then
    die "expected a number of instructions, got '$expect'" 2
fi

# Read before the build, so that a broken file fails at once.
declare -A limits=()
if [ "$check" -eq 1 ]; then
    [[ -f "$LIMITS" && -r "$LIMITS" ]] || die "cannot read $LIMITS"
    number=0
    while IFS= read -r line || [ -n "$line" ]; do
        number=$((number + 1))
        read -r name limit rest <<<"${line%%#*}" || true
        [ -n "$name" ] || continue
        [[ "$name" =~ ^[a-z0-9_]+$ && "$limit" =~ ^[1-9][0-9]{0,8}$ && -z "$rest" ]] ||
            die "$LIMITS:$number: expected a scene name and a limit, got '$line'"
        [ -z "${limits[$name]:-}" ] || die "$LIMITS:$number: second limit for $name"
        limits[$name]="$limit"
    done <"$LIMITS"
fi

command -v cargo >/dev/null || die "cargo not found" 2
QEMU="${QEMU_SYSTEM_ARM:-qemu-system-arm}"
command -v "$QEMU" >/dev/null ||
    die "$QEMU not found: install QEMU (Debian/Ubuntu: qemu-system-arm) or set QEMU_SYSTEM_ARM" 2
# Captured first: `grep -q` on a pipe would end the writer with SIGPIPE.
machines="$("$QEMU" -machine help 2>/dev/null)" || die "$QEMU does not run" 2
grep -q "^$MACHINE " <<<"$machines" || die "$QEMU has no $MACHINE machine (QEMU >= 6 has it)" 2
# Asked from the crate directory, where cargo will build.
libdir="$(cd "$CRATE" && rustc --print target-libdir --target "$TARGET")" || die "rustc does not run" 2
compgen -G "$libdir/libcore-*.rlib" >/dev/null ||
    die "the $TARGET target is not installed: rustup target add $TARGET" 2

log "Building tests/instr-count (release, $TARGET, $backend)..."
# The calibration override is read at compile time; never take it from the
# caller's environment.
unset INSTR_COUNT_CALIBRATION_EXPECT
if [ -n "$expect" ]; then
    export INSTR_COUNT_CALIBRATION_EXPECT="$expect"
fi
ELF="$CRATE/target/$TARGET/release/instr-count"
for scene in "${SCENES[@]}"; do
    # Built from inside the crate, where its .cargo/config.toml is found.
    (cd "$CRATE" && cargo build --release --locked --quiet --target "$TARGET" \
        --target-dir "$CRATE/target" --no-default-features --features "$backend,$scene" >&2)
    cp "$ELF" "$ELF-$scene"
done

version="$("$QEMU" --version)"
log "Running on ${version%%$'\n'*}, machine $MACHINE..."
rows=()
for scene in "${SCENES[@]}"; do
    status=0
    OUT="$(timeout 300 "$QEMU" -machine "$MACHINE" -cpu "$CPU" -nographic \
        -monitor none -serial none -icount shift=0 \
        -semihosting-config enable=on,target=native -kernel "$ELF-$scene" 2>&1)" || status=$?
    if [ "$status" -ne 0 ] || ! grep -q '^DONE$' <<<"$OUT"; then
        log "$OUT"
        die "the $scene firmware did not finish (qemu exit status $status)"
    fi
    calibration="$(grep -m1 '^calibration: ok=true ' <<<"$OUT")" || die "$scene: no calibration result"
    row="$(grep -m1 -E "^$scene ok=(true|false) instr=[0-9]+ " <<<"$OUT")" || die "$scene: no result row"
    rows+=("$row")
done

describe() {
    case "$1" in
        gauge) echo "semicircle, default zones, radius 28" ;;
        gauge3extra) echo "the same gauge with 3 extra zones" ;;
        scatter32) echo "scatter chart, 32 points" ;;
        stackedbar3x6) echo "stacked bars, 3 layers x 6" ;;
        stackedline3x16) echo "stacked lines, 3 layers x 16" ;;
        curve16) echo "curve chart, 16 points" ;;
        heatmap8x4) echo "heatmap, 8x4" ;;
        boxplot5) echo "box plot, 5 categories" ;;
        errorbars8) echo "error bars, 8 points, bars only" ;;
        legend3) echo "StandardLegend, 3 entries" ;;
        lineaxesgridlegend) echo "line chart + axes + grid + legend" ;;
        dashboard2x2) echo "2x2 dashboard: line, scatter, gauge, heatmap" ;;
        *) echo "$1" ;;
    esac
}

echo "Cortex-M instructions for one draw into a 128x64 BinaryColor target that only"
echo "counts calls (emulated, QEMU $MACHINE -icount shift=0, $TARGET,"
echo "math backend $backend, opt-level \"s\", LTO; calibration ${calibration#calibration: })"
echo
echo "| Scene | Instructions | Fill calls | draw_iter pixels |"
echo "|---|---:|---:|---:|"
failed=0
for row in "${rows[@]}"; do
    read -r name ok instr fills pixels <<<"$row"
    echo "| $name: $(describe "$name") | ${instr#instr=} | ${fills#fills=} | ${pixels#pixels=} |"
    [ "$ok" = "ok=true" ] || { log "error: $name: the scene could not be built or drawn"; failed=1; }
done
if [ "$check" -eq 1 ]; then
    # What is left in `limits` after the scenes are taken out has no scene.
    for row in "${rows[@]}"; do
        read -r name _ instr _ <<<"$row"
        instr="${instr#instr=}"
        limit="${limits[$name]:-}"
        unset "limits[$name]"
        if [ -z "$limit" ]; then
            log "error: $name: no limit in $LIMITS ($instr instructions measured)"
            failed=1
        elif [ "$instr" -gt "$limit" ]; then
            log "error: $name: $instr instructions, over its limit of $limit"
            failed=1
        fi
    done
    for name in "${!limits[@]}"; do
        log "error: $name: a limit in $LIMITS, but no such scene"
        failed=1
    done
    [ "$failed" -ne 0 ] || log "All scenes are within their limits."
fi
exit "$failed"
