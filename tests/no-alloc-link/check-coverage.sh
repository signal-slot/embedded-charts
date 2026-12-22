#!/usr/bin/env bash
# Symbol-coverage check for the no-alloc-link guard (issue #50).
#
# LTO drops code that is never called, so the guard only covers paths whose
# symbols survive in the linked binaries. This script builds the guard for each
# target and fails unless every required embedded_charts module still has
# symbols in the union of the crate's binaries.
#
# Usage: check-coverage.sh [--list] [target...]
set -eu

# Required modules (paths below the embedded_charts crate root). Extend here.
REQUIRED_MODULES=(
    chart::pie
    chart::bar
    # chart::custom has no symbols of its own after LTO (zero-sized/inlined);
    # CustomChart is covered by custom_dashboard compiling and linking.
    dashboard
    animation
    render::aa
    chart::curve
    math::interpolation
    # memory (private: the window behind StreamingAnimator) has no symbols of
    # its own after LTO; animations.rs calls it through StreamingAnimator.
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
        else
            [ "$list" -eq 0 ] || echo "   MISSING: $m"
            missing="$missing $m"
        fi
    done
    rm -f "$syms"

    if [ -n "$missing" ]; then
        echo "FAIL $t: no symbols for module(s):$missing" >&2
        status=1
    else
        echo "ok   $t: all required modules present"
    fi
done
exit "$status"
