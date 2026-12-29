#!/usr/bin/env bash
# Replay the landing order of the library patches, apply the four patches here
# on top, and prove that they change no result.
#
#   check.sh [--keep] [--apply-only] [commit] [name=ref]...
#
# `commit` and `name=ref` go to ../patch-order-late/check.sh, which replays the
# order: the commit to start from (default: HEAD), and another ref for a branch.
#
# Without --apply-only it runs, for each of the five maths backends:
#   - the unit tests of the library, which the patches add to;
#   - the seeded cases of probe/ in the tree without and with the patches, on the
#     host (20 times the cases, with overflow checks) and as thumbv6m code on
#     QEMU's mps2-an385. All lines must be equal.
#
# The working tree is only read. Everything is built in $TMPDIR, else in target/,
# and removed at the end; --keep leaves the two trees. $QEMU_SYSTEM_ARM replaces
# the qemu-system-arm of PATH.
#
# Exit status: 0 the patches apply and all tests pass; 1 a patch is damaged or
# does not apply (it is named), a step of the order does not apply, a test failed
# or a result differs; 2 a branch or a file of the order is missing; 3 wrong
# usage or a missing tool.
set -euo pipefail
export LC_ALL=C

here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
place=tests/no-std-run/findings/late-cost
backends=(floating-point libm-math fixed-point integer-math cordic-math)
target=thumbv6m-none-eabi
factor=20

# Patch and SHA-256: damage in an added line would still apply. After an
# intended edit, put in the new sum.
patches=(
    "median.patch|9047bb92a89ef5bf2ee376f70a5fb7442cb799f4ea51bbe57c4fca20fd0b16a3"
    "ticks.patch|d8048bda152afea7986d6efa84b5de293e9dcacc11a16fd662b6749db5406001"
    "solid-grid.patch|da12738d33a6a73f265b6e5993c1943a10f2f5496b363ede4dfb10c489a50ed5"
    "joints.patch|d4fc72ad43aef88754b788a423bd26e2f0b3909b9dee28d60ad9a65b33de1c2a"
)
# The unit tests that the patches add
tests=(
    data::aggregation::tests::median_is_the_middle_of_the_sorted_values
    axes::ticks::tests::multiples_are_those_of_a_division_per_tick
    grid::types::tests::inside_clips_as_embedded_graphics_does
    grid::types::tests::inside_does_not_overflow_at_the_limits_of_i32
    chart::joint::tests::the_pixels_are_those_of_a_triangle
    chart::joint::tests::corners_do_not_depend_on_the_length_of_the_numbers
    chart::joint::tests::pixels_come_in_the_order_of_the_rows
    chart::joint::tests::an_empty_target_gets_no_pixel
)

stop() {
    echo "error: $*" >&2
    exit 3
}
fail() {
    echo "FAIL  $*"
    exit 1
}

keep=no
tested=yes
order_arguments=()
for arg in "$@"; do
    case "$arg" in
    --keep) keep=yes ;;
    --apply-only) tested=no ;;
    -*) stop "unknown option '$arg'" ;;
    *) order_arguments+=("$arg") ;;
    esac
done

damaged=0
for entry in "${patches[@]}"; do
    IFS='|' read -r patch sum <<<"$entry"
    if [ ! -f "$here/$patch" ]; then
        echo "FAIL  $patch is missing"
        damaged=1
    elif [ "$(sha256sum <"$here/$patch")" != "$sum  -" ]; then
        echo "FAIL  $patch is not the text that was stored (SHA-256)"
        damaged=1
    fi
done
[ "$damaged" = 0 ] || exit 1

qemu="${QEMU_SYSTEM_ARM:-qemu-system-arm}"
if [ "$tested" = yes ]; then
    command -v "$qemu" >/dev/null || stop "$qemu is missing"
    { rustc --print target-libdir --target "$target" | xargs test -d; } ||
        stop "the Rust target $target is missing: rustup target add $target"
fi

parent="${TMPDIR:-$(git -C "$here" rev-parse --show-toplevel)/target}"
mkdir -p "$parent"
work="$(mktemp -d "$parent/late-cost.XXXXXX")"
clean() {
    local job
    for job in $(jobs -p); do kill "$job" 2>/dev/null || true; done
    if [ "$keep" = yes ] && [ -d "$work/after" ]; then
        rm -rf "$work/target" "$work/lines"
        echo "kept: $work/before and $work/after"
    else
        rm -rf "$work"
    fi
}
trap clean EXIT

status=0
TMPDIR="$work" "$here/../patch-order-late/check.sh" --apply-only --keep \
    "${order_arguments[@]}" >"$work/order.log" 2>&1 || status=$?
if [ "$status" != 0 ]; then
    grep -v '^ok ' "$work/order.log" || true
    echo "FAIL  the order of ../patch-order-late does not replay (its status: $status)"
    [ "$status" = 2 ] || exit 1
    exit 2
fi
before="$(sed -n 's/^kept: //p' "$work/order.log")"
[ -d "$before/.git" ] || fail "../patch-order-late/check.sh named no tree"
mv "$before" "$work/before"
grep '^note' "$work/order.log" || true
echo "ok    the order replays: $(grep '^tree ' "$work/order.log")"

git clone --quiet --shared "$work/before" "$work/after" 2>/dev/null
for entry in "${patches[@]}"; do
    patch="${entry%%|*}"
    git -C "$work/after" apply --index "$here/$patch" 2>"$work/apply.log" || {
        cat "$work/apply.log"
        fail "$patch does not apply after the last step"
    }
    echo "ok    $patch applies"
done
for tree in before after; do
    rm -rf "${work:?}/$tree/$place/probe"
    mkdir -p "$work/$tree/$place"
    cp -r "$here/probe" "$work/$tree/$place/"
    rm -rf "$work/$tree/$place/probe/target"
done

if [ "$tested" = no ]; then
    echo "applied, NOT TESTED (--apply-only)"
    exit 0
fi

export CARGO_TERM_COLOR=never CARGO_INCREMENTAL=0 CARGO_PROFILE_DEV_DEBUG=0
unset CARGO_BUILD_TARGET
(cd "$work/after" && cargo fmt --check) || fail "cargo fmt --check"
echo "ok    cargo fmt --check"

lines="$work/lines"
mkdir -p "$lines"

unit_tests() {
    local backend log test
    for backend in "${backends[@]}"; do
        log="$work/unit.log"
        (cd "$work/after" && CARGO_TARGET_DIR="$work/target/unit" cargo test --lib \
            --no-default-features --features "$backend,basic-charts,scatter") >"$log" 2>&1 || {
            grep -E '^(error|test .* FAILED$)|panicked at' "$log" || tail -n 40 "$log"
            fail "$backend: the unit tests"
        }
        for test in "${tests[@]}"; do
            grep -qxF "test $test ... ok" "$log" || fail "$backend: $test did not run"
        done
        echo "ok    $backend: unit tests, $(sed -n 's/^test result: ok\. \([0-9]* passed\).*/\1/p' "$log")"
    done
}

# build <tree> <backend> <cargo option>...
build() {
    local tree="$1" backend="$2"
    shift 2
    (cd "$work/$tree/$place/probe" && CARGO_TARGET_DIR="$work/target/$tree" cargo build \
        --quiet --release --locked --bin equal --no-default-features --features "$backend" "$@") ||
        fail "$backend: the probe does not build in the tree $tree the patches"
}

# probe <tree>: the lines of every backend, on the host and on the emulator
probe() {
    local tree="$1" backend equal status
    for backend in "${backends[@]}"; do
        CARGO_PROFILE_RELEASE_OVERFLOW_CHECKS=true build "$tree" "$backend"
        equal="$work/target/$tree/release/equal"
        for cases in "$factor host" "1 host1"; do
            timeout 600 "$equal" "${cases% *}" >"$lines/$backend-$tree-${cases#* }" ||
                fail "$backend: the host program does not finish, $tree the patches"
        done
        build "$tree" "$backend" --target "$target"
        status=0
        timeout 120 "$qemu" -M mps2-an385 -nographic -monitor none -serial none \
            -semihosting-config enable=on,target=native \
            -kernel "$work/target/$tree/$target/release/equal" \
            </dev/null >"$lines/$backend-$tree-emulator" 2>&1 || status=$?
        [ "$status" = 0 ] ||
            fail "$backend, $tree the patches: the emulated image ends with status $status"
    done
}

# Three independent chains, each with its own build directory
(unit_tests) &
chains=("$!")
for tree in before after; do
    (probe "$tree") &
    chains+=("$!")
done
bad=0
for chain in "${chains[@]}"; do wait "$chain" || bad=1; done
[ "$bad" = 0 ] || exit 1

# same <what> <file> <file>: equal and complete
same() {
    local count
    diff "$2" "$3" >"$work/diff" || {
        head -n 10 "$work/diff"
        fail "$1"
    }
    count="$(wc -l <"$2")"
    { [ "$count" -gt 180 ] && [ "$(tail -n 1 "$2")" = DONE ]; } || fail "$1: only $count lines"
}
for backend in "${backends[@]}"; do
    for where in host emulator; do
        same "$backend, $where: the results differ without (<) and with (>) the patches" \
            "$lines/$backend-before-$where" "$lines/$backend-after-$where"
    done
    # The sign of a computed NaN differs between processors, also without the
    # patches: it is counted apart.
    for where in host1 emulator; do
        sed 's/ signs=.*//' "$lines/$backend-after-$where" >"$lines/$where"
    done
    same "$backend: the results differ between the host (<) and the emulator (>)" \
        "$lines/host1" "$lines/emulator"
    echo "ok    $backend: $(($(wc -l <"$lines/$backend-after-host") - 1)) groups of 50 cases equal on the host, $(($(wc -l <"$lines/emulator") - 1)) on the emulator"
done
echo "PASS ($SECONDS s)"
