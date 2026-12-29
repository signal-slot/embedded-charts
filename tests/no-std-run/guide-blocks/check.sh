#!/usr/bin/env bash
# Link every Rust block of README.md, docs/DISPLAYS.md, docs/MIGRATION.md and the
# crate documentation of src/lib.rs for thumbv6m-none-eabi: each in its own
# no_std crate, without std and without a global allocator.
#
#   check.sh [TREE]       check the files of TREE (default: this repository)
#   check.sh --patched    check a copy of HEAD with the patches of patches/
#
# TREE is only read. Scratch files go to a new directory under $TMPDIR, else
# under target/, which is removed at the end.
#
# Exit status: 0 if every block links, 1 if one does not or if blocks.list names
# a block that does not exist, 2 if the check could not run.
set -euo pipefail

target=thumbv6m-none-eabi
here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
root="$(cd "$here/../../.." && pwd)"

die() {
    echo "error: $*" >&2
    exit 2
}

[ $# -le 1 ] || die "usage: check.sh [TREE | --patched]"
for tool in cargo rustc python3; do
    command -v "$tool" >/dev/null || die "'$tool' not found"
done
[ -d "$(rustc --print target-libdir --target "$target")" ] ||
    die "run: rustup target add $target"

[ -n "${TMPDIR:-}" ] || mkdir -p "$root/target"
work="$(mktemp -d "${TMPDIR:-$root/target}/guide-blocks.XXXXXX")" || die "no scratch directory"
trap 'rm -rf "$work"' EXIT
work="$(cd "$work" && pwd -P)"

# cargo reads the configuration of every directory above the crate. Linker
# arguments there (such as -Tlink.x) would decide the result.
unset RUSTFLAGS CARGO_ENCODED_RUSTFLAGS CARGO_BUILD_RUSTFLAGS CARGO_BUILD_TARGET
unset CARGO_TARGET_THUMBV6M_NONE_EABI_RUSTFLAGS CARGO_TARGET_THUMBV6M_NONE_EABI_LINKER
dir="$work"
while dir="$(dirname "$dir")"; do
    for config in "$dir/.cargo/config.toml" "$dir/.cargo/config"; do
        if [ -f "$config" ] && grep -Eq 'rustflags|link-arg|linker' "$config"; then
            die "$config sets linker arguments; set TMPDIR to a directory outside $dir"
        fi
    done
    [ "$dir" != / ] || break
done

case "${1:-}" in
    --patched)
        tree="$work/tree"
        mkdir "$tree"
        git -C "$root" archive HEAD | tar -x -C "$tree" || die "cannot copy HEAD"
        for patch in "$here"/patches/*.patch; do
            patch -d "$tree" -p1 -s -f -F0 <"$patch" || die "$(basename "$patch") does not apply"
        done
        ;;
    -*) die "usage: check.sh [TREE | --patched]" ;;
    *) tree="$(cd "${1:-$root}" && pwd)" || die "no directory '$1'" ;;
esac

groups="$(python3 -I "$here/blocks.py" extract "$tree" "$here/blocks.list" "$work")" || exit 2

# One package per feature set, a few at a time.
export CARGO_TARGET_DIR
running=0
jobs="$(nproc)"
for group in $groups; do
    if [ "$running" -ge "$jobs" ]; then
        wait -n || true
        running=$((running - 1))
    fi
    CARGO_TARGET_DIR="$work/build-$group"
    (cd "$work/$group" && cargo build -q -j 2 --target "$target" --keep-going \
        --message-format json) >"$work/$group.json" 2>"$work/$group.err" &
    running=$((running + 1))
done
wait

status=0
python3 -I "$here/blocks.py" report "$work" || status=$?
if [ "$status" -ne 0 ]; then
    [ ! -f "$work/errors.txt" ] || { echo; cat "$work/errors.txt"; }
    [ "$status" -eq 1 ] || cat "$work"/*.err >&2
fi
exit "$status"
