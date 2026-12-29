#!/bin/bash
# Check that the packaged library builds for WebAssembly.
#
# Usage: scripts/wasm_check.sh
#
# Packages the crate (uncommitted changes to packaged files included), unpacks
# it into a scratch directory and runs
#   cargo build --lib --target wasm32-unknown-unknown
# on the unpacked copy with default features, all features, and each math
# backend alone with basic-charts. This only shows that the library compiles:
# nothing is run, and it says nothing about microcontrollers.
#
# The target must already be installed; a missing target is a failure.
#
# The scratch directory, including its build output, is created under TMPDIR,
# or under the target directory if TMPDIR is unset, and removed on exit.

set -euo pipefail

repo_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$repo_root"

target="wasm32-unknown-unknown"
if [ "$#" -ne 0 ]; then echo "usage: $0" >&2; exit 2; fi

libdir="$(rustc --print target-libdir --target "$target")"
if ! compgen -G "$libdir/libcore-*.rlib" >/dev/null; then
    echo "error: target $target is not installed; install it with:" >&2
    echo "    rustup target add $target" >&2
    exit 1
fi

scratch_base="${TMPDIR:-${CARGO_TARGET_DIR:-$repo_root/target}}"
mkdir -p "$scratch_base"
scratch="$(mktemp -d "$scratch_base/wasm-check.XXXXXX")"
trap 'rm -rf "$scratch"' EXIT

cargo package --quiet --no-verify --allow-dirty --target-dir "$scratch/target"
mkdir "$scratch/unpacked"
tar -xzf "$scratch"/target/package/*.crate -C "$scratch/unpacked" --strip-components=1
# Keep cargo from attaching the copy to a workspace in a parent directory.
printf '\n[workspace]\n' >>"$scratch/unpacked/Cargo.toml"

total=0
failed=()

run_build() { # name, cargo feature arguments...
    local name="$1" log="$scratch/log.txt" errs
    shift
    total=$((total + 1))
    if cargo build --color never --lib --target "$target" \
        --manifest-path "$scratch/unpacked/Cargo.toml" \
        --target-dir "$scratch/target" "$@" >"$log" 2>&1; then
        echo "ok    $name"
    else
        echo "FAIL  $name"
        failed+=("$name")
        errs="$(grep -m3 -A5 -E '^error' "$log" || true)"
        [ -n "$errs" ] || errs="$(tail -n 10 "$log")"
        printf '%s\n' "$errs" | sed 's/^/    /' >&2
    fi
}

run_build "default features"
run_build "all features" --all-features
for backend in floating-point libm-math fixed-point integer-math cordic-math; do
    run_build "$backend,basic-charts" --no-default-features --features "$backend,basic-charts"
done

echo
if [ "${#failed[@]}" -ne 0 ]; then
    echo "FAIL: ${#failed[@]} of $total configurations do not build for $target:" >&2
    printf '    %s\n' "${failed[@]}" >&2
    exit 1
fi
echo "OK: $total configurations build for $target"
