#!/usr/bin/env bash
# Symbol-coverage check for the no-alloc-link guard (issue #50).
#
# LTO drops code that is never called, so the guard only covers paths whose
# symbols survive in the linked binaries. This script builds the guard for each
# target and fails unless every required embedded_charts module and symbol name
# still occurs in the symbols of the union of the crate's binaries.
#
# Usage: check-coverage.sh [--list] [target...]
set -eu

# Required modules (paths below the embedded_charts crate root). Extend here.
# A module is found if its path occurs anywhere in a symbol, so `grid`,
# `legend` and `platform` are also satisfied by their submodules. Do not anchor
# the search to the start of the symbol: data::aggregation and math::f32ops
# appear only inside `<... as ...>` names and would be reported missing.
#
# Not listed, because a symbol search cannot require them on all four targets:
#   called, but inlined (no symbols): axes::style, chart::custom (zero-sized;
#       custom_dashboard compiling and linking covers CustomChart),
#       chart::heatmap (main.rs draws one), dashboard::simple, grid::style,
#       math::backends, style::line
#   may be inlined: legend::builder (no symbols once the methods are
#       #[inline(always)], as in the legend-stack patch; legends.rs calls every
#       builder). CustomLegend<, in REQUIRED_SYMBOLS, notices the loss of
#       legends.rs as a whole, but not the loss of only its builder calls.
#   inlined on thumbv7em only: memory (private; streaming.rs reaches it through
#       StreamingDataBuffer::memory_stats)
#   own code on thumbv6m and thumbv7em only: chart::traits (elsewhere the name
#       occurs only in the chart types' trait impls)
#   no own code, only generic arguments of other functions: time
#   built only for their own architecture: platform::arm, platform::riscv,
#       platform::esp32 (xtensa)
#   not called, or no code of its own: math::traits, style::fonts, the
#       functions in lib.rs
#
# This script checks the default backend only; see check-backends.sh.
REQUIRED_MODULES=(
    animation
    axes::builder
    axes::linear
    axes::range
    axes::scale
    axes::ticks
    axes::traits
    chart::axis_line
    chart::bar
    chart::boxplot
    chart::curve
    chart::error_bar
    chart::gauge
    chart::gauge_spans
    chart::line
    chart::pie
    chart::scatter
    chart::stacked
    dashboard::grid
    dashboard::layout
    data::aggregation
    data::bounds
    data::point
    data::ring_buffer
    data::series
    data::streaming
    error
    fluent
    grid
    grid::builder
    grid::traits
    grid::types
    interaction
    layout
    legend
    legend::position
    legend::style
    legend::symbol
    legend::traits
    legend::types
    math::f32ops
    math::interpolation
    platform
    render::aa
    render::base
    render::optimized
    style::colors
    style::gradient
    style::themes
)

# Required symbol names, for code whose module check cannot notice its removal:
# platform_render also has style::gradient code, and the names data::point and
# data::series occur inside other binaries' symbols. These names depend on the
# compiler keeping the functions separate, so a toolchain change can cause a
# false failure here although the calls are still there.
REQUIRED_SYMBOLS=(
    'embedded_charts::style::gradient::PatternFill<'   # fills.rs
    'embedded_charts::style::gradient::RadialGradient<' # fills.rs
    'embedded_charts::data::point::lerp'               # series_time.rs
    'embedded_charts::data::bounds::nice_axis'         # series_time.rs
    'embedded_charts::legend::types::CustomLegend<'    # legends.rs
)

# Required modules that have no symbol on one target, as "module target". The
# module stays required on every other target. Each entry needs its reason.
INLINED_ON=(
    # The calls are linked but all inlined: debug info shows inlined f32ops
    # calls in aggregation, axis_scales, fills and series_time, and no
    # out-of-line copy. Whether axis_scales keeps powf, once the last symbol
    # here, changed with unrelated library commits.
    'math::f32ops thumbv7em-none-eabihf'
)

DEFAULT_TARGETS="thumbv6m-none-eabi thumbv7em-none-eabihf thumbv8m.main-none-eabi riscv32imac-unknown-none-elf"

cd "$(dirname "$0")"

list=0
targets=""
for arg in "$@"; do
    case "$arg" in
        --list) list=1 ;;
        -h|--help) echo "usage: $0 [--list] [target...]"; exit 0 ;;
        -*) echo "unknown option: $arg" >&2; exit 2 ;;
        *) targets="$targets $arg" ;;
    esac
done
[ -n "$targets" ] || targets="$DEFAULT_TARGETS"

# Demangling symbol dumper: llvm-nm, rust-nm, then nm.
NM=""
for cand in llvm-nm rust-nm nm; do
    if command -v "$cand" >/dev/null 2>&1; then NM="$cand"; break; fi
done
if [ -z "$NM" ]; then
    # llvm-tools-preview ships llvm-nm inside the sysroot.
    sysroot=$(rustc --print sysroot 2>/dev/null || true)
    NM=$(find "$sysroot" -name llvm-nm -type f 2>/dev/null | head -n 1 || true)
fi
[ -n "$NM" ] || { echo "error: no llvm-nm, rust-nm or nm found" >&2; exit 2; }
echo "using symbol tool: $NM"

# Binary names: the package's main binary plus every src/bin/*.rs.
pkg=$(sed -n 's/^name *= *"\(.*\)"/\1/p' Cargo.toml | head -n 1)
bins="$pkg"
for f in src/bin/*.rs; do
    [ -e "$f" ] || continue
    bins="$bins $(basename "$f" .rs)"
done

status=0
for t in $targets; do
    echo "== $t: cargo build --release"
    cargo build --release --target "$t"

    syms=$(mktemp)
    n=0
    for b in $bins; do
        elf="target/$t/release/$b"
        [ -f "$elf" ] || { echo "   note: $elf not built, skipping"; continue; }
        "$NM" -C "$elf" >>"$syms" 2>/dev/null || true
        n=$((n + 1))
    done
    echo "   scanned $n binaries ($bins)"

    missing=""
    for m in "${REQUIRED_MODULES[@]}"; do
        # Matches embedded_charts::m:: including inside <... as ...> impl forms.
        if grep -F -q "embedded_charts::${m}::" "$syms"; then
            [ "$list" -eq 0 ] || echo "   found:   $m"
        elif [[ " ${INLINED_ON[*]} " == *" $m $t "* ]]; then
            [ "$list" -eq 0 ] || echo "   inlined: $m (not required on $t)"
        else
            [ "$list" -eq 0 ] || echo "   MISSING: $m"
            missing="$missing $m"
        fi
    done
    for sym in "${REQUIRED_SYMBOLS[@]}"; do
        if grep -F -q "$sym" "$syms"; then
            [ "$list" -eq 0 ] || echo "   found:   $sym"
        else
            [ "$list" -eq 0 ] || echo "   MISSING: $sym"
            missing="$missing $sym"
        fi
    done
    rm -f "$syms"

    if [ -n "$missing" ]; then
        echo "FAIL $t: no symbols for module(s) or name(s):$missing" >&2
        status=1
    else
        echo "ok   $t: all required modules and symbols present"
    fi
done
exit "$status"
