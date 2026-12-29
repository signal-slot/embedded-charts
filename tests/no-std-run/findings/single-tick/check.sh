#!/usr/bin/env bash
# Shows that linear axes get one tick or lose their first or last tick, and that
# the two patches repair it. Says how many of 280 000 random axes change.
#
#   check.sh [--host-only] [--backend <name>]... [--keep <dir>] [<library tree>]
#
# <library tree> is a checkout of embedded-charts (default: the one that holds
# this directory). It is only read. Four copies are made under $TMPDIR:
#
#   main  the library tree
#   one   main and 1-two-ticks.patch
#   base  one, needs/tick-steps.patch, needs/large-range.patch and
#         ../library-patches/04-nice-range-cuts-data.patch
#   both  base and 2-exact-ticks.patch
#
# Each is built with all five maths backends (or those given). main and one run
# the test of the first patch, base and both the test of the second. "one" and
# "both" are also built for thumbv6m-none-eabi and run on QEMU mps2-an385, a
# Cortex-M3 running Cortex-M0 code: its pictures must be those of the host.
#
#   --host-only   no QEMU
#   --keep <dir>  leave ticks, pictures and logs in this new directory
#
# Environment: TMPDIR (required), RUN_TIMEOUT (seconds for one program, default
# 120), QEMU_SYSTEM_ARM.
#
# Exit status:
#   0  both patches are already in the library tree, and it is right
#   1  the known faults are there, and the patches repair them
#   2  wrong usage, or a tool is missing
#   3  build error
#   4  a program timed out
#   5  unexpected result: a test passes without its patch or fails with it, an
#      axis that was right changes, a picture differs between target and host, a
#      patch does not apply, or a step of this script failed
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
trees=(main one base both)
target=thumbv6m-none-eabi

die() {
    echo "check.sh: $*" >&2
    exit 2
}

images=yes
keep=
tree=
backends=()
while [ $# -gt 0 ]; do
    case $1 in
        --host-only) images=no ;;
        --backend)
            if [ $# -lt 2 ] || [[ " ${all[*]} " != *" $2 "* ]]; then
                die "--backend needs one of: ${all[*]}"
            fi
            backends+=("$2")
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
limit=${RUN_TIMEOUT:-120}
[[ $limit =~ ^[1-9][0-9]*$ ]] || die "RUN_TIMEOUT is not a positive number"
tree=${tree:-$here/../../../..}
grep -qx 'name = "embedded-charts"' "$tree/Cargo.toml" 2>/dev/null ||
    die "$tree is not a checkout of embedded-charts"
tree=$(cd "$tree" && pwd)
for tool in cargo git; do command -v "$tool" >/dev/null || die "$tool not found"; done
arm=${QEMU_SYSTEM_ARM:-qemu-system-arm}
if [ "$images" = yes ]; then
    "$arm" -machine help 2>/dev/null | grep '^mps2-an385 ' >/dev/null ||
        die "$arm does not run or has no mps2-an385 machine (or use --host-only)"
fi
[ -z "$keep" ] || mkdir -p "$keep"

work=$(mktemp -d "$TMPDIR/single-tick.XXXXXX")
trap 'rm -rf "$work"' EXIT
out=$work/out
mkdir "$out"
# Settings from outside that would change what is built.
unset CARGO_BUILD_TARGET RUSTFLAGS CARGO_ENCODED_RUSTFLAGS CARGO_BUILD_RUSTFLAGS CARGO_TARGET_DIR
export CARGO_TERM_COLOR=never CARGO_INCREMENTAL=0

# apply <tree> <patch> <function>: returns 1 if the tree already has the patch,
# which is known by a function that it adds. The ceiling keeps git from taking the
# copy for a part of a repository around it.
apply() {
    local name=${2##*/}
    if grep -rq "^ *fn $3(" "$work/$1/lib/src/axes"; then
        echo "$name is already in the tree"
        return 1
    fi
    if ! (cd "$work/$1/lib" && GIT_CEILING_DIRECTORIES=$work git apply "$2") 2>"$out/apply.log"; then
        cat "$out/apply.log" >&2
        echo "check.sh: $name does not apply" >&2
        exit 5
    fi
}

# copy <from> <to>
copy() {
    mkdir "$work/$2"
    cp -r "$work/$1/lib" "$work/$1/program" "$work/$2"
}

mkdir -p "$work/main/lib" "$work/main/program"
(cd "$tree" && tar -c Cargo.toml README.md src tests/*.rs benches examples) |
    tar -x -C "$work/main/lib"
cp -r "$here"/{Cargo.lock,build.rs,memory.x,src} "$work/main/program"
sed 's|path = "../../../.."|path = "../lib"|' "$here/Cargo.toml" >"$work/main/program/Cargo.toml"
grep -q 'path = "../lib"' "$work/main/program/Cargo.toml"

first=open
second=open
copy main one
apply one "$here/1-two-ticks.patch" has_two || first=landed
copy one base
apply base "$here/needs/tick-steps.patch" steps_per_unit || true
apply base "$here/needs/large-range.patch" nice_large_step || true
apply base "$here/../library-patches/04-nice-range-cuts-data.patch" decade_scale || true
copy base both
apply both "$here/2-exact-ticks.patch" without_noise || second=landed
# The tests run as tests of the program, so that they use the library that is
# built for it anyway.
for t in "${trees[@]}"; do
    mkdir "$work/$t/program/tests"
    cp "$work/both/lib/tests"/axis_{two,exact}_ticks.rs "$work/$t/program/tests"
done

# run <name> <command>...: output to out/<name>, exit status to out/<name>.rc
run() {
    local name=$1 rc=0
    shift
    timeout -k 5 "$limit" "$@" >"$out/$name" 2>&1 </dev/null || rc=$?
    echo "$rc" >"$out/$name.rc"
}

# One maths backend: builds and runs everything. The trees are built one after
# the other in the same target directory, which shares the dependencies.
backend() {
    local b=$1 t name dir=$work/host-$1 test
    for t in "${trees[@]}"; do
        name=$t-$b
        test=axis_exact_ticks
        case $t in main | one) test=axis_two_ticks ;; esac
        cd "$work/$t/program"
        cargo build --release --locked --no-default-features --features "$b" --target-dir "$dir" || return 3
        cp "$dir/release/single-tick" "$out/$name"
        run "$name.survey" "$out/$name" survey
        run "$name.host" "$out/$name" pictures
        if [ "$images" = yes ] && [[ $t = one || $t = both ]]; then
            cargo build --release --locked --no-default-features --features "$b" --target "$target" \
                --target-dir "$work/image-$b" || return 3
            cp "$work/image-$b/$target/release/single-tick" "$out/$name.elf"
            run "$name.target" "$arm" -machine mps2-an385 -nographic -monitor none -serial none \
                -semihosting-config enable=on,target=native -kernel "$out/$name.elf"
        fi
        cargo test --release --locked --no-run --no-default-features --features "$b" --test "$test" \
            --target-dir "$dir" || return 3
        run "$name.test" cargo test --release --locked --no-default-features --features "$b" \
            --test "$test" --target-dir "$dir"
    done
}

# The dependencies take most of the time: built once, host and target side by
# side, then copied for every backend.
seed() {
    cd "$work/main/program"
    cargo build --release --locked --no-default-features --features "${backends[0]}" "${@:2}" \
        --target-dir "$work/$1" >"$out/build-$1.log" 2>&1
}
declare -A pids
seeds=(host)
seed host &
pids[host]=$!
if [ "$images" = yes ]; then
    seeds+=(image)
    seed image --target "$target" &
    pids[image]=$!
fi
for s in "${seeds[@]}"; do
    if ! wait "${pids[$s]}"; then
        tail -n 40 "$out/build-$s.log" >&2
        echo "check.sh: build error ($s)" >&2
        exit 3
    fi
done
for b in "${backends[@]}"; do
    for s in "${seeds[@]}"; do cp -a "$work/$s" "$work/$s-$b"; done
done

# One process per backend, five at most.
export CARGO_BUILD_JOBS=1
for b in "${backends[@]}"; do
    # Not under the ERR trap, whose message would hide the build log.
    (trap - ERR; set +e; backend "$b"; exit $?) >"$out/build-$b.log" 2>&1 &
    pids[$b]=$!
done
for b in "${backends[@]}"; do
    if ! wait "${pids[$b]}"; then
        tail -n 40 "$out/build-$b.log" >&2
        echo "check.sh: build error ($b)" >&2
        exit 3
    fi
done
[ -z "$keep" ] || cp "$out"/*.{survey,host,test} "$keep"

unexpected=0
timeouts=0
bad() {
    echo "UNEXPECTED $*"
    unexpected=$((unexpected + 1))
}
for rc in "$out"/*.rc; do
    name=$(basename "$rc" .rc)
    case $(<"$rc") in
        0) ;;
        124 | 137)
            echo "TIMEOUT $name after $limit s"
            timeouts=$((timeouts + 1))
            ;;
        *) [[ $name = *.test ]] || bad "$name: exit status $(<"$rc"): $(tail -n 2 "$out/$name")" ;;
    esac
done
[ "$timeouts" = 0 ] || exit 4

# tested <tree> <backend> <pass|fail>
tested() {
    local result
    result=$(sed -n 's/^test result: [A-Za-z]*\. \([0-9]* passed; [0-9]* failed\).*/\1/p' "$out/$1-$2.test")
    printf '%-5s %-15s %s\n' "$1" "$2" "tests: ${result:-no result}"
    case $3.$(<"$out/$1-$2.test.rc").$result in
        pass.0.[1-9]*"; 0 failed" | fail.101.*"; "[1-9]*) ;;
        *) bad "$1 $2: this test result" ;;
    esac
}

# compare <before> <after> <backend>: on how many axes of the survey the ticks change
compare() {
    paste -d '|' "$out/$1-$3.survey" "$out/$2-$3.survey" |
        awk -F '|' -v name="$3" -v first="$([ "$1" = main ] && echo 1 || echo 0)" '
            {
                split($1, head, " "); kind = head[1]
                if (!(kind in total)) order[++kinds] = kind
                total[kind]++
                was = split($2, unused, " "); is = split($4, unused, " ")
                if (is < 2) few[kind]++
                if ($2 == $4) next
                changed[kind]++
                if (was >= 2) right[kind]++
                if (is > most[kind]) most[kind] = is
                if (is < was) fewer[kind]++
            }
            END {
                for (i = 1; i <= kinds; i++) {
                    k = order[i]
                    printf "  %-15s %-10s %7d %7.2f %% %9d %9d %9d\n", name, k, \
                        changed[k], 100 * changed[k] / total[k], right[k], most[k], few[k]
                    # The first patch must not touch an axis with two ticks, the
                    # second no axis of the ordinary kinds. A tick may only go
                    # where i32 made one at its largest value.
                    ordinary = (k == "symmetric" || k == "from-zero" || k == "anywhere")
                    if (first ? right[k] || most[k] > 5 : ordinary && changed[k]) wrong = 1
                    if ((ordinary || !first) && few[k]) wrong = 1
                    if (k != "i32" && fewer[k] || total[k] != 40000) wrong = 1
                }
                exit wrong || kinds != 7
            }' || bad "$1 to $2, $3: these axes"
}

# head_line <title>
head_line() {
    printf '%s\n  %-15s %-10s %7s %9s %9s %9s %9s\n' "$1" backend axes changed share "had two" "most now" "still <2"
}

for b in "${backends[@]}"; do
    tested main "$b" "$([ $first = landed ] && echo pass || echo fail)"
    tested one "$b" pass
    tested base "$b" "$([ $second = landed ] && echo pass || echo fail)"
    tested both "$b" pass
    for t in "${trees[@]}"; do
        grep -q "^backend .*::${providers[$b]}\$" "$out/$t-$b.host" || bad "$t $b: another maths backend"
        [ "$(grep -c '^picture .* drawn=true ' "$out/$t-$b.host")" = 10 ] || bad "$t $b: a picture is missing"
        [ -f "$out/$t-$b.elf" ] || continue
        if cmp -s "$out/$t-$b.host" "$out/$t-$b.target"; then
            printf '%-5s %-15s %s\n' "$t" "$b" "10 pictures: QEMU mps2-an385 = host"
        else
            bad "$t $b: the emulated image draws other pictures than the host"
            diff "$out/$t-$b.host" "$out/$t-$b.target" || true
        fi
    done
done
if [ $first = open ]; then
    head_line "Axes whose ticks 1-two-ticks.patch changes, of 40 000 each (main to one):"
    for b in "${backends[@]}"; do compare main one "$b"; done
fi
if [ $second = open ]; then
    head_line "Axes whose ticks 2-exact-ticks.patch changes, of 40 000 each (base to both):"
    for b in "${backends[@]}"; do compare base both "$b"; done
fi

if [ "$unexpected" != 0 ]; then exit 5; fi
if [ $first$second = landedlanded ]; then
    echo "Result: both patches are in the library tree, and it is right"
    exit 0
fi
echo "Result: the faults are there, and the patches repair them"
exit 1
