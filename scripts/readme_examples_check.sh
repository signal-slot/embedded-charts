#!/usr/bin/env bash
# Compile every Rust example of README.md as a reader sees it.
#
# Usage: scripts/readme_examples_check.sh [README]
#
# Each ```rust block is copied without the lines that rustdoc hides (GitHub
# shows those, but `cargo test --doc` also compiles them, so doctests cannot
# tell whether the visible text is complete) and checked with `cargo check` as
# a binary of a scratch crate that depends on this checkout by path. A block
# without a main function gets an empty one.
#
# The scratch crate enables the default features and the opt-in features the
# README examples use: heatmap, interaction, color-support.
#
# Prints one line per block with the README line of its opening fence, and
# exits 1 if any block fails. Writes only below a temporary directory under
# $TMPDIR, which is removed on exit.
set -euo pipefail

case "${1:-}" in
    -h | --help)
        sed -n '2,18p' "${BASH_SOURCE[0]}" | sed 's/^# \{0,1\}//'
        exit 0
        ;;
esac
[ $# -le 1 ] || { echo "usage: $0 [README]" >&2; exit 2; }

repo_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
readme="${1:-$repo_root/README.md}"
[ -f "$readme" ] || { echo "error: $readme not found" >&2; exit 2; }
command -v cargo >/dev/null 2>&1 || { echo "error: 'cargo' not found on PATH" >&2; exit 2; }

work="$(mktemp -d "${TMPDIR:-/tmp}/readme-examples.XXXXXX")"
trap 'rm -rf "$work"' EXIT
mkdir -p "$work/src/bin"

# One file per block, named after the line of its opening fence. A block is
# Rust when its info string is "rust", alone or followed by attributes such as
# "rust,no_run". Hidden lines are "#" alone or "# " after optional indentation.
awk -v dir="$work/src/bin" '
    !open && /^[ \t]*```/ {
        open = 1
        indent = index($0, "`") - 1
        info = substr($0, indent + 4)
        rust = (info ~ /^rust([, \t]|$)/)
        if (rust) { file = sprintf("%s/line%05d.rs", dir, NR); printf "" > file }
        next
    }
    open && /^[ \t]*```[ \t]*$/ {
        if (rust) close(file)
        open = 0
        next
    }
    open && rust {
        if ($0 ~ /^[ \t]*#([ \t]|$)/) next
        print substr($0, indent + 1) > file
    }
' "$readme"

shopt -s nullglob
blocks=("$work"/src/bin/*.rs)
if [ ${#blocks[@]} -eq 0 ]; then
    echo "error: no rust blocks found in $readme" >&2
    exit 1
fi

for block in "${blocks[@]}"; do
    if ! grep -qE '^[[:space:]]*(pub[[:space:]]+)?fn[[:space:]]+main[[:space:]]*\(' "$block"; then
        printf '\nfn main() {}\n' >>"$block"
    fi
done

# The path goes into a TOML string.
toml_root="${repo_root//\\/\\\\}"
toml_root="${toml_root//\"/\\\"}"
cat >"$work/Cargo.toml" <<EOF
[package]
name = "readme-examples"
version = "0.0.0"
edition = "2021"
publish = false

[dependencies]
embedded-charts = { path = "$toml_root", features = ["heatmap", "interaction", "color-support"] }
embedded-graphics = "0.8"

[workspace]
EOF

# Build beside the scratch crate even if the caller sets a shared target dir.
export CARGO_TARGET_DIR="$work/target"

# A failure to resolve or build the dependencies is not a README failure.
printf 'fn main() {}\n' >"$work/src/main.rs"
if ! (cd "$work" && cargo check --quiet --bin readme-examples) >"$work/log" 2>&1; then
    cat "$work/log" >&2
    echo "error: the scratch crate does not build" >&2
    exit 2
fi

total=0
failed=0
for block in "${blocks[@]}"; do
    name="$(basename "$block" .rs)"
    line=$((10#${name#line}))
    total=$((total + 1))
    if (cd "$work" && cargo check --quiet --bin "$name") >"$work/log" 2>&1; then
        warnings="$(grep -c '^warning: unused' "$work/log" || true)"
        if [ "$warnings" -gt 0 ]; then
            echo "ok    README line $line ($warnings unused warnings)"
        else
            echo "ok    README line $line"
        fi
    else
        failed=$((failed + 1))
        msg="$(sed -E 's/\x1b\[[0-9;]*[A-Za-z]//g' "$work/log" | grep -m1 -E '^error' || true)"
        echo "FAIL  README line $line: ${msg:-unknown error}"
    fi
done

echo
echo "readme examples: $total blocks, $failed failed"
[ "$failed" -eq 0 ]
