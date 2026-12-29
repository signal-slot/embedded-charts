#!/usr/bin/env bash
# Shows that logarithmic scales lose the ticks of their upper decades, and that
# log-ticks.patch repairs it.
#
#   check.sh [--backend <name>]... [--keep <dir>] [<library tree>]
#
# <library tree> is a checkout of embedded-charts (default: the one that holds
# this directory). It is only read. Two copies are made under $TMPDIR, one of
# them with the patch. For each of the five maths backends (or those given) and
# for both copies this script
#
#   - runs the patch's regression test, tests/axis_log_ticks.rs;
#   - runs the program in src/ on the host, which lists the powers without a tick;
#   - runs the same program as thumbv6m-none-eabi code on QEMU mps2-an385, a
#     Cortex-M3 running Cortex-M0 code. Its output must be that of the host.
#
# Ranges whose ticks have always fitted must have the same bits in both copies.
# With the patch, bases near 1 and infinite limits must return rising ticks.
#
#   --keep <dir>  leave the outputs and logs in this new directory
#
# Environment: TMPDIR (required), RUN_TIMEOUT (seconds for one program, default
# 60), QEMU_SYSTEM_ARM.
#
# Exit status:
#   0  the patch repairs the fault, or is already in the library tree, which is
#      then right
#   2  wrong usage, or a tool is missing
#   3  build error
#   4  a program timed out
#   5  unexpected result: the patch does not apply, a test passes without it or
#      fails with it, a tick is missing or has changed, the target differs from
#      the host, or a step of this script failed
set -Eeuo pipefail
export LC_ALL=C
trap 'echo "check.sh: line $LINENO failed" >&2; exit 5' ERR

here=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
all=(floating-point libm-math fixed-point integer-math cordic-math)
declare -A providers=(
    [floating-point]=FloatingPointBackend
    [libm-math]=LibmBackend
    [fixed-point]=FixedPointBackend
    [integer-math]=IntegerBackend
    [cordic-math]=CordicBackend
)
target=thumbv6m-none-eabi
ranges=108
# The tests that must fail without the patch, those that must pass without it,
# and the number of all tests. The last one depends on the backend.
failing=(every_decade_has_a_tick more_than_16_powers_are_thinned_evenly
    the_powers_of_a_base_below_one_rise_too a_power_at_a_limit_is_kept
    bases_near_one_and_infinite_limits_return)
passing=(ticks_that_fit_do_not_change a_range_with_one_power_keeps_16_ticks)
tests=8

die() {
    echo "check.sh: $*" >&2
    exit 2
}

keep=
tree=
backends=()
while [ $# -gt 0 ]; do
    case $1 in
        --backend)
            if [ $# -lt 2 ] || [[ " ${all[*]} " != *" $2 "* ]]; then
                die "--backend needs one of: ${all[*]}"
            fi
            [[ " ${backends[*]} " = *" $2 "* ]] || backends+=("$2")
            shift
            ;;
        --keep)
            if [ $# -lt 2 ] || [ -e "$2" ]; then die "--keep needs a new directory"; fi
            keep=$2
            shift
            ;;
        -h | --help)
            sed -n '2,/^set /{/^set /d;s/^# \{0,1\}//;p}' "${BASH_SOURCE[0]}"
            exit 0
            ;;
        -*) die "unknown option '$1'" ;;
        *)
            [ -z "$tree" ] || die "only one library tree"
            tree=$1
            ;;
    esac
    shift
done
[ "${#backends[@]}" -gt 0 ] || backends=("${all[@]}")
[ -d "${TMPDIR:-}" ] || die "TMPDIR is not a directory; the copies and builds go there"
limit=${RUN_TIMEOUT:-60}
[[ $limit =~ ^[1-9][0-9]*$ ]] || die "RUN_TIMEOUT is not a positive number"
tree=${tree:-$here/../../../..}
grep -qx 'name = "embedded-charts"' "$tree/Cargo.toml" 2>/dev/null ||
    die "$tree is not a checkout of embedded-charts"
tree=$(cd "$tree" && pwd)
for tool in cargo git; do command -v "$tool" >/dev/null || die "$tool not found"; done
arm=${QEMU_SYSTEM_ARM:-qemu-system-arm}
"$arm" -machine help 2>/dev/null | grep '^mps2-an385 ' >/dev/null ||
    die "$arm does not run or has no mps2-an385 machine (Debian/Ubuntu: qemu-system-arm)"
libdir=$(rustc --print target-libdir --target "$target" 2>/dev/null) || libdir=
if [ -z "$libdir" ] || [ ! -d "$libdir" ]; then
    die "the Rust target $target is missing (rustup target add $target)"
fi
if [ -n "$keep" ]; then
    mkdir -p "$keep"
    keep=$(cd "$keep" && pwd)
fi

work=$(mktemp -d "$TMPDIR/log-ticks.XXXXXX")
trap 'rm -rf "$work"' EXIT
out=$work/out
mkdir "$out"
# Settings from outside that would change what is built.
unset CARGO_BUILD_TARGET RUSTFLAGS CARGO_ENCODED_RUSTFLAGS CARGO_BUILD_RUSTFLAGS CARGO_TARGET_DIR
export CARGO_TERM_COLOR=never CARGO_INCREMENTAL=0 CARGO_PROFILE_DEV_DEBUG=0

# The two copies. The ceiling keeps git from taking them for a part of a
# repository around them.
for copy in main patched; do
    mkdir -p "$work/$copy/lib" "$work/$copy/program/tests"
    (cd "$tree" && tar -c Cargo.toml README.md src tests/*.rs benches examples) |
        tar -x -C "$work/$copy/lib"
    cp -r "$here"/{Cargo.lock,build.rs,memory.x,src} "$work/$copy/program"
    sed 's|path = "../../../.."|path = "../lib"|' "$here/Cargo.toml" >"$work/$copy/program/Cargo.toml"
    grep -q 'path = "../lib"' "$work/$copy/program/Cargo.toml"
done
state=open
cd "$work/patched/lib"
if ! GIT_CEILING_DIRECTORIES=$work git apply "$here/log-ticks.patch" 2>"$out/apply.log"; then
    if ! GIT_CEILING_DIRECTORIES=$work git apply --check --reverse "$here/log-ticks.patch" 2>/dev/null; then
        cat "$out/apply.log" >&2
        echo "check.sh: log-ticks.patch does not apply to $tree" >&2
        exit 5
    fi
    state=landed
    echo "log-ticks.patch is already in the library tree"
fi
if [ ! -f tests/axis_log_ticks.rs ]; then
    echo "check.sh: the patch does not hold tests/axis_log_ticks.rs" >&2
    exit 5
fi
# It runs as a test of the program, so that the library is built with the one
# maths backend and without the dev-dependencies.
for copy in main patched; do
    cp tests/axis_log_ticks.rs "$work/$copy/program/tests"
done
cd "$work"

# run <name> <command>...: output to out/<name>, exit status to out/<name>.rc
run() {
    local name=$1 rc=0
    shift
    timeout -k 5 "$limit" "$@" >"$out/$name" 2>&1 </dev/null || rc=$?
    echo "$rc" >"$out/$name.rc"
}

# One maths backend: builds and runs everything.
backend() {
    local b=$1 copy name options
    options=(--locked --no-default-features --features "$b")
    for copy in main patched; do
        name=$copy-$b
        cd "$work/$copy/program"
        cargo build "${options[@]}" --target-dir "$work/host-$b" || return 3
        run "$name.host" "$work/host-$b/debug/log-ticks"
        cargo build --release "${options[@]}" --target "$target" --target-dir "$work/target-$b" || return 3
        run "$name.target" "$arm" -machine mps2-an385 -nographic -monitor none -serial none \
            -semihosting-config enable=on,target=native \
            -kernel "$work/target-$b/$target/release/log-ticks"
        cargo test "${options[@]}" --target-dir "$work/host-$b" --no-run --test axis_log_ticks || return 3
        run "$name.test" cargo test "${options[@]}" --target-dir "$work/host-$b" --test axis_log_ticks
    done
}

# The dependencies take most of the time: built once, host and target side by
# side, then copied for every backend.
seed() {
    cd "$work/main/program"
    cargo build --locked --no-default-features --features "${backends[0]}" "$@"
}
declare -A pids
seed --target-dir "$work/seed-host" >"$out/build-host.log" 2>&1 &
pids[host]=$!
seed --release --target-dir "$work/seed-target" --target "$target" >"$out/build-target.log" 2>&1 &
pids[target]=$!
for s in host target; do
    if ! wait "${pids[$s]}"; then
        tail -n 40 "$out/build-$s.log" >&2
        echo "check.sh: build error ($s)" >&2
        exit 3
    fi
done
for b in "${backends[@]}"; do
    for s in host target; do cp -a "$work/seed-$s" "$work/$s-$b"; done
done

# One process per backend, five at most.
export CARGO_BUILD_JOBS=1
for b in "${backends[@]}"; do
    # Not under the ERR trap, whose message would hide the build log.
    (trap - ERR EXIT; set +e; backend "$b"; exit $?) >"$out/build-$b.log" 2>&1 &
    pids[$b]=$!
done
broken=0
for b in "${backends[@]}"; do
    if ! wait "${pids[$b]}"; then
        tail -n 40 "$out/build-$b.log" >&2
        echo "check.sh: build error ($b)" >&2
        broken=1
    fi
done
if [ -n "$keep" ]; then
    cp "$out"/* "$keep"
fi
[ "$broken" = 0 ] || exit 3

unexpected=0
bad() {
    echo "UNEXPECTED $*"
    unexpected=$((unexpected + 1))
}
timeouts=0
for rc in "$out"/*.rc; do
    case $(<"$rc") in
        124 | 137)
            echo "TIMEOUT $(basename "$rc" .rc) after $limit s"
            timeouts=$((timeouts + 1))
            ;;
    esac
done
[ "$timeouts" = 0 ] || exit 4

# program <name>: a program ran to its end, with the maths backend asked for
program() {
    local file=$out/$1 b=$2
    if [ "$(<"$file.rc")" != 0 ] ||
        ! grep -q "^backend=.*::${providers[$b]}\$" "$file" ||
        [ "$(grep -c '^base .*: [0-9]* ticks, ' "$file")" != "$ranges" ] ||
        [ "$(grep -c '^kept 3000 ranges, ' "$file")" != 1 ] ||
        [ "$(grep -c '^odd 56 ranges, [0-9]* wrong$' "$file")" != 1 ] ||
        [ "$(tail -n 1 "$file")" != "done $ranges" ]; then
        bad "$1: exit status $(<"$file.rc") or a lost line: $(tail -n 2 "$file")"
    fi
}

for b in "${backends[@]}"; do
    for copy in main patched; do
        name=$copy-$b
        program "$name.host" "$b"
        program "$name.target" "$b"
        sides="host = target"
        cmp -s "$out/$name.host" "$out/$name.target" || {
            sides="HOST AND TARGET DIFFER"
            bad "$name: the target differs from the host"
            diff "$out/$name.host" "$out/$name.target" || true
        }
        if grep '^base .*UNEXPECTED' "$out/$name.host"; then bad "$name: these ticks"; fi
        missing=$(grep -c '^base .*MISSING' "$out/$name.host" || true)
        passed=$(grep -c '^test .* \.\.\. ok$' "$out/$name.test" || true)
        printf '%-8s %-15s %3d of %d ranges lack a power, %s; test: %d pass, %d fail\n' \
            "$copy" "$b" "$missing" "$ranges" "$sides" "$passed" "$((tests - passed))"
        if [ "$copy" = main ] && [ "$state" = open ]; then
            [ "$missing" -gt 0 ] || bad "$name: no tick is missing without the patch"
            for t in "${failing[@]}"; do
                grep -qx "test $t \.\.\. FAILED" "$out/$name.test" || bad "$name: $t does not fail"
            done
            for t in "${passing[@]}"; do
                grep -qx "test $t \.\.\. ok" "$out/$name.test" || bad "$name: $t does not pass"
            done
        else
            [ "$missing" = 0 ] || bad "$name: a power has no tick"
            grep -qx 'odd 56 ranges, 0 wrong' "$out/$name.host" ||
                bad "$name: $(grep '^odd' "$out/$name.host"), with a base near 1 or an infinite limit"
            if [ "$(<"$out/$name.test.rc")" != 0 ] || [ "$passed" != "$tests" ]; then
                bad "$name: the regression test fails: $(tail -n 3 "$out/$name.test")"
            fi
        fi
    done
    if [ "$(grep '^kept' "$out/main-$b.host")" != "$(grep '^kept' "$out/patched-$b.host")" ]; then
        bad "$b: ticks that fitted have changed"
    fi
    # A line that was right is the same with the patch
    if grep '^base .*OK' "$out/main-$b.host" | grep -vxFf "$out/patched-$b.host"; then
        bad "$b: these ranges were right and have changed"
    fi
done

if [ "$unexpected" != 0 ]; then
    echo "Result: $unexpected unexpected"
    exit 5
fi
if [ "$state" = landed ]; then
    echo "Result: the patch is in the library tree, and no power lacks its tick"
else
    echo "Result: the fault is there, and the patch repairs it; ticks that fitted keep their bits"
fi
