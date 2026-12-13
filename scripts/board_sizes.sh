#!/bin/bash
# Link-time size report for the standalone board example crates.
#
# Usage: scripts/board_sizes.sh [--target TRIPLE] [CRATE_DIR...]
#
# Without CRATE_DIR arguments every examples/boards/*/ containing a Cargo.toml
# is used. Each crate is built with `cargo build --release --locked`, and the
# section sizes of the linked ELF are read with llvm-size. The numbers are
# link-time sizes only, NOT on-board measurements.
#
#   flash      = .text + .rodata
#   static RAM = .data + .bss
#
# .vector_table and .boot2 are reported separately and not included in flash.
# (.data also occupies flash as its load image; that is not added to flash.)

set -euo pipefail

repo_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
target_override=""
dirs=()

while [ $# -gt 0 ]; do
    case "$1" in
        --target)
            [ $# -ge 2 ] || { echo "error: --target needs a value" >&2; exit 2; }
            target_override="$2"
            shift 2
            ;;
        --target=*)
            target_override="${1#--target=}"
            shift
            ;;
        -h | --help)
            sed -n '2,15p' "${BASH_SOURCE[0]}" | sed 's/^# \{0,1\}//'
            exit 0
            ;;
        *)
            dirs+=("$1")
            shift
            ;;
    esac
done

if [ ${#dirs[@]} -eq 0 ]; then
    for d in "$repo_root"/examples/boards/*/; do
        [ -f "$d/Cargo.toml" ] && dirs+=("${d%/}")
    done
    if [ ${#dirs[@]} -eq 0 ]; then
        echo "error: no board crates found: pass crate directories as arguments, or add examples/boards/<board>/Cargo.toml" >&2
        exit 1
    fi
fi

for tool in cargo rustc jq; do
    command -v "$tool" >/dev/null 2>&1 || { echo "error: '$tool' not found on PATH" >&2; exit 1; }
done

# Find a size tool: rust-size, rustup llvm-size, llvm-size on PATH, arm-none-eabi-size.
size_tool=""
if command -v rust-size >/dev/null 2>&1; then
    size_tool="rust-size"
else
    for cand in "$(rustc --print sysroot)"/lib/rustlib/*/bin/llvm-size; do
        if [ -x "$cand" ]; then size_tool="$cand"; break; fi
    done
    if [ -z "$size_tool" ] && command -v llvm-size >/dev/null 2>&1; then
        size_tool="llvm-size"
    fi
    if [ -z "$size_tool" ] && command -v arm-none-eabi-size >/dev/null 2>&1; then
        size_tool="arm-none-eabi-size"
    fi
fi
if [ -z "$size_tool" ]; then
    echo "error: no size tool found. Install one of: cargo-binutils (rust-size), 'rustup component add llvm-tools', llvm-size, or arm-none-eabi-size" >&2
    exit 1
fi

# Value of a key in [profile.release] of a Cargo.toml (default if absent).
release_key() {
    local val
    val="$(awk -v key="$2" '
        /^\[/ { in_rel = ($0 ~ /^\[profile\.release\]/) ; next }
        in_rel && $1 == key { sub(/^[^=]*=[ \t]*/, ""); sub(/[ \t]*#.*/, ""); gsub(/"/, ""); print; exit }
    ' "$1")"
    echo "${val:-$3}"
}

# Sum of the named sections in `size -A` output.
sum_sections() {
    local out="$1"
    shift
    awk -v names=" $* " '
        { if (index(names, " " $1 " ")) sum += $2 }
        END { print sum + 0 }
    ' <<<"$out"
}

echo "| example | target | opt-level | lto | embedded-charts features | flash (.text+.rodata) bytes | static RAM (.data+.bss) bytes | excluded (.vector_table+.boot2) bytes |"
echo "|---|---|---|---|---|---:|---:|---:|"

for dir in "${dirs[@]}"; do
    [ -f "$dir/Cargo.toml" ] || { echo "error: $dir/Cargo.toml not found" >&2; exit 1; }
    dir="$(cd "$dir" && pwd)"
    manifest="$dir/Cargo.toml"

    target="$target_override"
    if [ -z "$target" ] && [ -f "$dir/.cargo/config.toml" ]; then
        target="$(awk '
            /^\[/ { in_b = ($0 ~ /^\[build\]/); next }
            in_b && $1 == "target" { gsub(/.*=[ \t]*"|".*/, ""); print; exit }
        ' "$dir/.cargo/config.toml")"
    fi
    [ -n "$target" ] || { echo "error: $dir: no target in .cargo/config.toml; use --target" >&2; exit 1; }

    meta="$(cd "$dir" && cargo metadata --no-deps --format-version 1)"
    bin="$(jq -r '.packages[0].targets[] | select(.kind | index("bin")) | .name' <<<"$meta" | head -n1)"
    [ -n "$bin" ] || { echo "error: $dir: no bin target" >&2; exit 1; }
    features="$(jq -r '.packages[0].dependencies[] | select(.name == "embedded-charts")
        | ((if .uses_default_features then ["default"] else [] end) + .features) | join(",")' <<<"$meta")"
    if [ -z "$features" ]; then
        features="none"
    fi
    name="$(basename "$dir")"
    opt="$(release_key "$manifest" opt-level 3)"
    lto="$(release_key "$manifest" lto false)"

    echo "building $name ($target)..." >&2
    (cd "$dir" && cargo build --release --locked --target "$target" >&2)

    target_dir="$(jq -r '.target_directory' <<<"$meta")"
    elf="$target_dir/$target/release/$bin"
    [ -f "$elf" ] || { echo "error: linked ELF not found: $elf" >&2; exit 1; }

    out="$("$size_tool" -A "$elf")"
    text="$(sum_sections "$out" .text .rodata)"
    ram="$(sum_sections "$out" .data .bss)"
    excl="$(sum_sections "$out" .vector_table .boot2)"
    echo "| $name | $target | $opt | $lto | $features | $text | $ram | $excl |"
done

echo
echo "Built with $(rustc -V). Link-time section sizes from the linked ELF, not on-board measurements."
