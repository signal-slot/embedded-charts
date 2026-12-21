#!/bin/bash
# Check that no chart/rendering/memory feature uses the `alloc` crate.
#
# Usage: scripts/no_alloc_check.sh [--full]
#
# Builds a scratch sysroot that is a copy of the thumbv6m-none-eabi sysroot
# with liballoc-* (rlib and rmeta) removed, then runs
#   cargo check --lib --target thumbv6m-none-eabi --no-default-features
# against it for each feature. Any `extern crate alloc` or alloc use then
# fails to compile. Default: each feature with floating-point and with
# integer-math, plus all non-std features together. --full runs every feature
# with every math backend.
#
# Self-test: `alloc,line` MUST fail under the scratch sysroot; the script
# asserts that, proving the check detects alloc.
#
# The sysroot is passed only via the target-scoped rustflags variable, so host
# builds (build scripts, proc-macros) use the normal toolchain. The scratch
# build uses a CARGO_TARGET_DIR that is already set in the environment as is;
# otherwise it uses target/no-alloc-check, so the normal build cache is
# untouched.

set -euo pipefail

repo_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$repo_root"

target="thumbv6m-none-eabi"
full=0
case "${1:-}" in
    "") ;;
    --full) full=1 ;;
    *) echo "usage: $0 [--full]" >&2; exit 2 ;;
esac

charts=(line bar pie donut scatter gauge custom heatmap box-plot error-bars interaction stacked-bars stacked-lines stacked-charts)
extras=(animations color-support anti-aliasing smooth-curves static-only minimal-memory)
backends_all=(floating-point libm-math fixed-point integer-math cordic-math)
backends_short=(floating-point integer-math)
if [ "$full" = 1 ]; then backends=("${backends_all[@]}"); else backends=("${backends_short[@]}"); fi

rustup target add "$target" >/dev/null

sysroot="$(rustc --print sysroot)"
host="$(rustc -vV | sed -n 's/^host: //p')"
[ -d "$sysroot/lib/rustlib/$target/lib" ] || { echo "error: $target not installed" >&2; exit 1; }

scratch_base="${TMPDIR:-$repo_root/target}"
mkdir -p "$scratch_base"
scratch="$(mktemp -d "$scratch_base/no-alloc-sysroot.XXXXXX")"
trap 'rm -rf "$scratch"' EXIT

# Scratch sysroot: link the host toolchain parts, copy the target without alloc.
mkdir -p "$scratch/lib/rustlib"
for f in "$sysroot"/lib/*; do
    [ "$(basename "$f")" = rustlib ] || ln -s "$f" "$scratch/lib/"
done
[ -e "$sysroot/bin" ] && ln -s "$sysroot/bin" "$scratch/bin"
for f in "$sysroot"/lib/rustlib/*; do
    name="$(basename "$f")"
    [ "$name" = "$target" ] || ln -s "$f" "$scratch/lib/rustlib/$name"
done
cp -r "$sysroot/lib/rustlib/$target" "$scratch/lib/rustlib/$target"
rm -f "$scratch"/lib/rustlib/"$target"/lib/liballoc-*
if ls "$scratch"/lib/rustlib/"$target"/lib/liballoc-* >/dev/null 2>&1; then
    echo "error: liballoc still present in scratch sysroot" >&2
    exit 1
fi
echo "scratch sysroot: $scratch (host $host, target $target, liballoc removed)"

: "${CARGO_TARGET_DIR:=$repo_root/target/no-alloc-check}"
export CARGO_TARGET_DIR
export CARGO_TARGET_THUMBV6M_NONE_EABI_RUSTFLAGS="--sysroot $scratch"

rows=()
unexpected=0

run_check() { # features, expect (pass|fail)
    local feats="$1" expect="$2" log result plain errs
    log="$scratch/log.txt"
    if cargo check --lib --target "$target" --no-default-features --features "$feats" >"$log" 2>&1; then
        result=pass
    else
        result=fail
    fi
    if [ "$result" = "$expect" ]; then
        rows+=("ok       $expect  $feats")
    else
        rows+=("UNEXPECTED $result (expected $expect)  $feats")
        unexpected=$((unexpected + 1))
        # Strip ANSI colour codes (CARGO_TERM_COLOR=always) before matching.
        plain="$(sed -E 's/\x1b\[[0-9;]*[A-Za-z]//g' "$log")"
        errs="$(printf '%s\n' "$plain" | grep -m3 -E '^error' || true)"
        [ -n "$errs" ] || errs="$(printf '%s\n' "$plain" | tail -n 10)"
        printf '%s\n' "$errs" | sed 's/^/    /' >&2
    fi
}

# Self-test first: alloc must be detected.
echo "== self-test: alloc,line must fail =="
run_check "alloc,line" fail
# The failure must be the missing alloc crate, not some other error.
if ! grep -q "can't find crate for .alloc." "$scratch/log.txt"; then
    echo "error: self-test failed, but not because alloc is missing" >&2
    unexpected=$((unexpected + 1))
fi

echo "== feature checks =="
for f in "${charts[@]}" "${extras[@]}"; do
    for b in "${backends[@]}"; do
        run_check "$f,$b" pass
    done
done

all="$(IFS=,; echo "${charts[*]},${extras[*]},${backends_all[*]}")"
run_check "$all" pass

echo
echo "result    expect  features"
printf '%s\n' "${rows[@]}"
echo
if [ "$unexpected" -ne 0 ]; then
    echo "FAIL: $unexpected unexpected result(s)" >&2
    exit 1
fi
echo "OK: ${#rows[@]} checks as expected (alloc detected, no feature uses alloc)"
