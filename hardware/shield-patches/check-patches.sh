#!/usr/bin/env bash
# Apply the shield-guide patches to a copy of a committed tree and build the
# FRDM shield image before and after. Needs no board.
#
#   hardware/shield-patches/check-patches.sh [commit]      (default: HEAD)
#
#   1. On the commit, shield-guide.patch applies, or, where 30e420c has landed,
#      shield-guide-after-30e420c.patch.
#   2. The after-30e420c patch also applies to 30e420c itself, when the clone
#      has that commit.
#   3. Where hardware/session-patches/07-SHIELD.patch is at hand (in the commit,
#      or in the branch that adds it), it applies before and after ours.
#   4. The shield image builds with the same text, data and bss and the same
#      loadable bytes before and after.
#
# The working tree is only read. The copies are built under a new directory in
# $TMPDIR, else in target/, which is removed at the end. Needs git, cargo, the
# thumbv8m.main-none-eabi target and llvm-tools.
#
# Exit status: 0 if all is well, 1 if a check failed, 2 if it could not run.
set -euo pipefail

REVIEW=30e420c1d4e8e60a47d194fa39e08b4b05623886
SESSION=f8ea732
TARGET=thumbv8m.main-none-eabi

here=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
root=$(git -C "$here" rev-parse --show-toplevel)
rev=$(git -C "$root" rev-parse --verify --quiet "${1:-HEAD}^{commit}") || {
    echo "error: no commit '${1:-HEAD}'" >&2
    exit 2
}

# find_tool <name>: from PATH, else from the rustup llvm-tools directory
find_tool() {
    command -v "$1" && return 0
    local d
    for d in "$(rustc --print sysroot)"/lib/rustlib/*/bin; do
        if [ -x "$d/$1" ]; then
            echo "$d/$1"
            return 0
        fi
    done
    echo "error: $1 not found (rustup component add llvm-tools)" >&2
    exit 2
}
size_tool=$(find_tool llvm-size)
objcopy_tool=$(find_tool llvm-objcopy)

base=${TMPDIR:-$root/target}
mkdir -p "$base"
work=$(mktemp -d "$base/shield-patches.XXXXXX")
trap 'rm -rf "$work"' EXIT

bad=0
ok() { echo "ok    $*"; }
fail() {
    echo "FAIL  $*"
    bad=1
}

# export_tree <commit> <name>
export_tree() {
    mkdir "$work/$2"
    git -C "$root" archive "$1" | tar -x -C "$work/$2"
}

# apply <tree> <patch> [option]: the ceiling keeps git from taking the copy
# for a part of a repository around it.
apply() {
    (cd "$work/$1" && GIT_CEILING_DIRECTORIES=$work git apply "${@:3}" "$2") 2>>"$work/apply.log"
}

# image <tree> <label>: builds the shield image; leaves its sizes in
# <label>.size and its loadable bytes in <label>.bin
image() {
    local crate=$work/$1/hardware/frdm-mcxa153 elf
    elf=$work/$1.target/$TARGET/release/frdm-mcxa153-measure
    if ! (cd "$crate" && CARGO_TARGET_DIR=$work/$1.target cargo build --release --locked \
        --target "$TARGET" --features shield) >"$work/build.log" 2>&1; then
        cat "$work/build.log" >&2
        return 1
    fi
    "$size_tool" --format=berkeley "$elf" | awk 'NR==2 {print $1, $2, $3}' >"$work/$2.size"
    "$objcopy_tool" -O binary "$elf" "$work/$2.bin"
}

# check_build <tree> <patch>: build, apply, build again, compare. The same
# directory is used both times, because the path can change the size.
check_build() {
    image "$1" "$1.before" || {
        echo "error: the unpatched image does not build" >&2
        exit 2
    }
    apply "$1" "$2" || {
        fail "$1: ${2##*/} does not apply"
        return 0
    }
    ok "$1: ${2##*/} applies"
    image "$1" "$1.after" || {
        fail "$1: the patched image does not build"
        return 0
    }
    local before after
    before=$(cat "$work/$1.before.size")
    after=$(cat "$work/$1.after.size")
    if [ "$before" = "$after" ]; then
        ok "$1: shield image text data bss $after, as before"
    else
        fail "$1: shield image text data bss $before -> $after"
    fi
    if cmp -s "$work/$1.before.bin" "$work/$1.after.bin"; then
        ok "$1: loadable bytes are identical"
    else
        fail "$1: loadable bytes differ"
    fi
}

# other_order <commit> <patch> <session patch>: each applies after the other
other_order() {
    export_tree "$1" first
    export_tree "$1" second
    if apply first "$3" && apply first "$2"; then
        ok "session patch 07, then ${2##*/}"
    else
        fail "session patch 07, then ${2##*/}"
    fi
    if apply second "$2" && apply second "$3"; then
        ok "${2##*/}, then session patch 07"
    else
        fail "${2##*/}, then session patch 07"
    fi
    rm -rf "$work/first" "$work/second"
}

main_patch=$here/shield-guide.patch
review_patch=$here/shield-guide-after-30e420c.patch

echo "Shield patches on ${rev:0:12}"
export_tree "$rev" commit
patch=
if apply commit "$main_patch" --check; then
    patch=$main_patch
elif apply commit "$review_patch" --check; then
    patch=$review_patch
    echo "note  this commit has 30e420c"
elif apply commit "$main_patch" --reverse --check || apply commit "$review_patch" --reverse --check; then
    echo "note  a patch is already in this commit"
else
    fail "neither patch applies to the commit"
    tail -n 6 "$work/apply.log"
fi

if [ -n "$patch" ]; then
    session=$work/07-SHIELD.patch
    if [ -f "$work/commit/hardware/session-patches/07-SHIELD.patch" ]; then
        cp "$work/commit/hardware/session-patches/07-SHIELD.patch" "$session"
    elif ! git -C "$root" show "$SESSION:hardware/session-patches/07-SHIELD.patch" >"$session" 2>/dev/null; then
        rm "$session"
    fi
    if [ ! -f "$session" ]; then
        echo "SKIP  session patch 07 is neither in the commit nor in the clone"
    elif ! apply commit "$session" --check; then
        echo "note  session patch 07 does not apply to this commit by itself"
    else
        other_order "$rev" "$patch" "$session"
    fi
    check_build commit "$patch"
fi

if git -C "$root" cat-file -e "$REVIEW^{commit}" 2>/dev/null; then
    export_tree "$REVIEW" review
    check_build review "$review_patch"
else
    echo "SKIP  ${REVIEW:0:7} is not in this clone"
fi

if [ "$bad" = 0 ]; then echo "PASS ($SECONDS s)"; else echo "FAIL ($SECONDS s)"; fi
exit "$bad"
