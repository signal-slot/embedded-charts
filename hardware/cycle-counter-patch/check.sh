#!/usr/bin/env bash
# Checks cycle-counter.patch on a copy of the committed tree. Needs no board.
#
#   hardware/cycle-counter-patch/check.sh [patch-file]   (default: cycle-counter.patch)
#
#   1. The patch applies to HEAD.
#   2. The patched firmware is formatted, passes clippy and builds; its size
#      is within the limit of scripts/hardware_check.sh.
#   3. repro/ is formatted, and passes clippy with the patched counting code.
#   4. On QEMU mps2-an505, the unpatched counting code loses SysTick wraps
#      with PRIMASK set; the patched code loses none with PRIMASK set or clear.
#
# The working tree is only read. Copies and builds go to a new directory under
# $TMPDIR (under target/ if that is unset or in /tmp), removed at the end.
# Needs: qemu-system-arm, the Rust target thumbv8m.main-none-eabi, a size tool
# (else llvm-tools is added with rustup). QEMU_TIMEOUT: seconds per run, default 60.
#
# Exit status: 0 if all is well, 1 if a check failed, 2 if it could not run.
set -euo pipefail

target=thumbv8m.main-none-eabi
here=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
root=$(git -C "$here" rev-parse --show-toplevel)
patch=$(realpath -- "${1:-$here/cycle-counter.patch}")
qemu_timeout=${QEMU_TIMEOUT:-60}
# They would change the flags or the place of the builds.
unset RUSTFLAGS CARGO_ENCODED_RUSTFLAGS CARGO_TARGET_DIR CARGO_BUILD_TARGET FIRMWARE_MAIN_RS

cannot() {
    echo "check.sh: $*" >&2
    exit 2
}
bad=0
ok() { echo "ok    $*"; }
fail() {
    echo "FAIL  $*"
    bad=1
}

[ -f "$patch" ] || cannot "no file $patch"
command -v qemu-system-arm >/dev/null || cannot "qemu-system-arm not found"
# As scripts/hardware_check.sh: look for a size tool, else add llvm-tools.
find_size_tool() {
    local tool
    for tool in "$(command -v rust-size)" "$(rustc --print sysroot)"/lib/rustlib/*/bin/llvm-size \
        "$(command -v llvm-size)" "$(command -v arm-none-eabi-size)"; do
        if [ -x "$tool" ]; then
            echo "$tool"
            return
        fi
    done
}
size_tool=$(find_size_tool)
if [ -z "$size_tool" ]; then
    rustup component add llvm-tools >&2 || true
    size_tool=$(find_size_tool)
fi
[ -n "$size_tool" ] || cannot "no size tool (rustup component add llvm-tools)"

base=${TMPDIR:-/tmp}
case "$(realpath -m -- "$base")/" in
/tmp/* | /var/tmp/*) base=$root/target ;;
esac
mkdir -p "$base"
work=$(mktemp -d "$base/cycle-counter-patch.XXXXXX")
trap 'rm -rf "$work"' EXIT

echo "== $(basename "$patch") on $(git -C "$root" rev-parse --short=12 HEAD)"
for tree in before after; do
    mkdir "$work/$tree"
    git -C "$root" archive HEAD | tar -x -C "$work/$tree"
done
# The ceiling keeps git from taking the copy for a part of a repository around it.
apply() { (cd "$work/after" && GIT_CEILING_DIRECTORIES=$work git apply "$@" "$patch"); }
if ! apply 2>"$work/apply.log"; then
    if apply --reverse --check 2>/dev/null; then
        cannot "the change is already in this commit: delete hardware/cycle-counter-patch"
    fi
    cat "$work/apply.log"
    echo "FAIL  the patch does not apply"
    exit 1
fi
ok "the patch applies"

# ------------------------------------------- builds and runs, side by side
firmware() { # tree
    cd "$work/$1/hardware/frdm-mcxa153"
    cargo build -q --release --locked
    if [ "$1" = after ]; then
        cargo fmt --check
        cargo clippy -q --release --locked -- -D warnings
    fi
}
repro() { # tree
    export FIRMWARE_MAIN_RS=$work/$1/hardware/frdm-mcxa153/src/main.rs
    cd "$work/repro-$1"
    cargo build -q --release --locked
    if [ "$1" = after ]; then
        cargo fmt --check
        cargo clippy -q --release --locked -- -D warnings
    fi
    timeout "$qemu_timeout" qemu-system-arm -machine mps2-an505 -cpu cortex-m33 \
        -icount shift=6 -nographic -semihosting-config enable=on,target=native \
        -kernel "target/$target/release/cycle-counter-repro" </dev/null >"$work/$1.out"
}
declare -A jobs
for tree in before after; do
    mkdir "$work/repro-$tree"
    tar -C "$here/repro" --exclude=./target -c . | tar -x -C "$work/repro-$tree"
    firmware "$tree" >"$work/firmware-$tree.log" 2>&1 &
    jobs[firmware-$tree]=$!
    repro "$tree" >"$work/repro-$tree.log" 2>&1 &
    jobs[repro-$tree]=$!
done
for job in firmware-before firmware-after repro-before repro-after; do
    if wait "${jobs[$job]}"; then
        case $job in
        *-after) ok "$job: build, cargo fmt --check, clippy -D warnings" ;;
        *) ok "$job: build" ;;
        esac
    else
        fail "$job (exit status $?)"
        tail -n 30 "$work/$job.log"
        [ ! -f "$work/${job#repro-}.out" ] || tail -n 5 "$work/${job#repro-}.out"
    fi
done
[ "$bad" = 0 ] || exit 1

# --------------------------------------------------------------- image size
limits=$root/scripts/hardware_check.sh
limit=$(sed -n 's/^frdm_limit=\([0-9]*\)$/\1/p' "$limits")
limit_minor=$(sed -n 's/^frdm_limit_min_minor=\([0-9]*\)$/\1/p' "$limits")
[[ -n $limit && -n $limit_minor ]] || cannot "no limit found in $limits"
bytes() { # tree: text + data
    "$size_tool" --format=berkeley \
        "$work/$1/hardware/frdm-mcxa153/target/$target/release/frdm-mcxa153-measure" |
        awk 'NR == 2 { print $1 + $2 }'
}
before=$(bytes before)
after=$(bytes after)
sizes="firmware text + data: $before bytes before, $after after, limit $limit"
minor=$(rustc -V | sed -n 's/^rustc 1\.\([0-9]*\)\..*/\1/p')
if [ "${minor:-0}" -lt "$limit_minor" ]; then
    echo "SKIP  $sizes (applies from rustc 1.$limit_minor on)"
elif [ "$after" -gt 0 ] && [ "$after" -le "$limit" ]; then
    ok "$sizes"
else
    fail "$sizes"
fi

# --------------------------------------------------------------- lost wraps
# Checks one output and prints the lost wraps per loop length. `off`, the
# difference that is not a whole number of wraps, must stay small: otherwise
# the emulator's clock is not what repro/src/main.rs assumes.
judge() { # tree
    awk -v tree="$1" '
        { for (i = 2; i <= NF; i++) { split($i, kv, "="); f[kv[1]] = kv[2] + 0 } }
        $1 == "CLOCK" { systick = $2 == "systick" }
        $1 == "RUN" {
            runs++
            if (f["off"] < 0 || f["off"] > 1000) odd = 1
            split($3, kv, "=")
            key = f["primask"] " " kv[2]
            if (!(key in n)) { order[++keys] = key; min[key] = max[key] = f["lost"] }
            n[key]++
            if (f["lost"] < min[key]) min[key] = f["lost"]
            if (f["lost"] > max[key]) max[key] = f["lost"]
            if (f["lost"] != 0) lost = 1
        }
        $1 == "EDGE" { edges++; edge[f["primask"]] = f["bad"]; if (f["bad"]) lost = 1 }
        $1 == "DONE" { done = f["runs"] }
        END {
            for (i = 1; i <= keys; i++) {
                k = order[i]; split(k, p, " ")
                printf "      %-6s PRIMASK=%s  loop of %s wraps, %d phases: %s lost\n", tree, p[1], p[2], n[k],
                    min[k] == max[k] ? min[k] : min[k] ".." max[k]
            }
            printf "      %-6s wrong steps in 6400 stamps around a wrap: PRIMASK=1 %s, PRIMASK=0 %s\n", tree, edge[1], edge[0]
            if (!systick || odd || runs != 36 || done != 36 || keys != 6 || edges != 2) exit 1
            if (tree == "after") exit lost ? 1 : 0
            exit max["1 0.1"] >= 1 && min["1 1.0"] >= 1 && min["1 3.3"] >= 3 ? 0 : 1
        }' "$work/$1.out"
}
if judge before; then
    ok "the unpatched code loses wraps with PRIMASK set"
else
    fail "the unpatched code does not show the fault as expected"
    cat "$work/before.out"
fi
if judge after; then
    ok "the patched code loses no wrap"
else
    fail "the patched code loses wraps, or its output is not as expected"
    cat "$work/after.out"
fi

if [ "$bad" = 0 ]; then echo "PASS ($SECONDS s)"; else echo "FAIL ($SECONDS s)"; fi
exit "$bad"
