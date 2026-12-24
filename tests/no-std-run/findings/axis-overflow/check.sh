#!/usr/bin/env bash
# Runs the 11 LinearAxis calls that overflow i32 on the host and as a
# thumbv6m-none-eabi image on QEMU mps2-an385 (a Cortex-M3 running Cortex-M0
# code), in a release build without overflow checks and in one with them.
#
#   check.sh [--backend <name>]... [<library tree>]
#
# <library tree> is another checkout of embedded-charts (default: the one that
# holds this directory). Without --backend all five maths backends run.
#
# Environment: RUN_TIMEOUT (seconds for one call, default 20), QEMU_SYSTEM_ARM.
#
# Exit status:
#   0  every call is correct
#   1  a known fault is still there
#   2  wrong usage, or a tool is missing
#   3  build error
#   4  a call timed out
#   5  unexpected result: another wrong result or panic, the overflow checks or
#      the maths backend are not as asked, or a step of this script failed
set -Eeuo pipefail
export LC_ALL=C
trap 'echo "check.sh: line $LINENO failed" >&2; exit 5' ERR

here=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
all=(floating-point libm-math fixed-point integer-math cordic-math)
declare -A types=(
    [floating-point]=FloatingPointBackend
    [libm-math]=LibmBackend
    [fixed-point]=FixedPointBackend
    [integer-math]=IntegerBackend
    [cordic-math]=CordicBackend
)
target=thumbv6m-none-eabi
calls=11
probes=(0 12)

die() {
    echo "check.sh: $*" >&2
    exit 2
}

backends=()
tree=
while [ $# -gt 0 ]; do
    case $1 in
        --backend)
            if [ $# -lt 2 ] || [[ " ${all[*]} " != *" $2 "* ]]; then
                die "--backend needs one of: ${all[*]}"
            fi
            backends+=("$2")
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
limit=${RUN_TIMEOUT:-20}
[[ $limit =~ ^[1-9][0-9]*$ ]] || die "RUN_TIMEOUT is not a positive number"
if [ -n "$tree" ]; then
    grep -qx 'name = "embedded-charts"' "$tree/Cargo.toml" 2>/dev/null ||
        die "$tree is not a checkout of embedded-charts"
    tree=$(cd "$tree" && pwd)
    [[ $tree != *[\"\\]* ]] || die "the tree path must not hold a quote or a backslash"
fi

command -v cargo >/dev/null || die "cargo not found"
arm=${QEMU_SYSTEM_ARM:-qemu-system-arm}
"$arm" -machine help 2>/dev/null | grep '^mps2-an385 ' >/dev/null ||
    die "$arm does not run or has no mps2-an385 machine (Debian/Ubuntu: qemu-system-arm)"
host=$(rustc -vV | sed -n 's/^host: //p')

mkdir -p "$here/target"
exec 9>"$here/target/lock"
flock -n 9 || die "another check runs in this directory"
# No program or build product of an earlier run is used.
out=$here/target/check
rm -rf "${here:?}/target/check"
mkdir -p "$out/bin"

crate=$here
locked=(--locked)
if [ -n "$tree" ]; then
    # The same program, with its path dependency pointing at the other tree,
    # whose own dependencies may differ from the lock file.
    crate=$out/crate
    locked=()
    mkdir -p "$crate"
    cp -r "$here"/{Cargo.toml,Cargo.lock,build.rs,memory.x,src} "$crate"
    manifest=$(<"$crate/Cargo.toml")
    old='path = "../../../.."'
    [[ $manifest == *"$old"* ]] || die "Cargo.toml lost the path of the library"
    printf '%s\n' "${manifest/"$old"/path = \"$tree\"}" >"$crate/Cargo.toml"
fi
echo "Library tree: ${tree:-$(cd "$here/../../../.." && pwd)}"

# Settings from outside that would change what is built.
unset CARGO_BUILD_TARGET RUSTFLAGS CARGO_ENCODED_RUSTFLAGS CARGO_BUILD_RUSTFLAGS \
    CARGO_PROFILE_RELEASE_PANIC CARGO_PROFILE_RELEASE_DEBUG_ASSERTIONS

# build <mode> <backend> <target>: leaves the program in $out/bin and proves from
# cargo's log that the library was compiled with or without overflow checks.
build() {
    local mode=$1 backend=$2 triple=$3 checks=false dir line
    [ "$mode" = normal ] || checks=true
    dir=$out/cargo-$mode
    if ! (cd "$crate" && CARGO_PROFILE_RELEASE_OVERFLOW_CHECKS=$checks CARGO_TERM_COLOR=never \
        cargo build -v --release "${locked[@]}" --no-default-features --features "$backend" \
        --target "$triple" --target-dir "$dir") >"$out/build.log" 2>&1; then
        # shellcheck disable=SC2016 # a backquote in cargo's log, not a substitution
        grep -v -e '^ *Running `' -e 'process didn.t exit successfully' "$out/build.log" || true
        echo "check.sh: build error ($mode, $backend, $triple)" >&2
        exit 3
    fi
    # shellcheck disable=SC2016 # a backquote in cargo's log, not a substitution
    line=$(grep -e 'Running `.*--crate-name embedded_charts ' "$out/build.log") || {
        echo "check.sh: cargo did not compile the library ($mode, $backend, $triple)" >&2
        exit 5
    }
    if { [ "$checks" = true ] && [[ $line != *"overflow-checks=on"* ]]; } ||
        { [ "$checks" = false ] && [[ $line == *"overflow-checks=on"* ]]; }; then
        echo "check.sh: overflow checks of the library are not $checks: $line" >&2
        exit 5
    fi
    mv "$dir/$triple/release/axis-overflow" "$out/bin/$mode-$backend-$triple"
}

for mode in normal checked; do
    for backend in "${backends[@]}"; do
        build "$mode" "$backend" "$host"
        build "$mode" "$backend" "$target"
    done
done

wrong=0
timeouts=0
unexpected=0

# run <mode> <backend> <side> <number>: sets `text` to the line of the program.
run() {
    local mode=$1 backend=$2 side=$3 n=$4 rc=0 output
    if [ "$side" = host ]; then
        output=$(timeout -k 5 "$limit" "$out/bin/$mode-$backend-$host" "$n" 2>&1 </dev/null) || rc=$?
    else
        output=$(timeout -k 5 "$limit" "$arm" -machine mps2-an385 -nographic -monitor none \
            -serial none -semihosting-config "enable=on,target=native,arg=axis-overflow,arg=$n" \
            -kernel "$out/bin/$mode-$backend-$target" 2>&1 </dev/null) || rc=$?
    fi
    text=${output#*$'\n'}
    if [ "$rc" -eq 124 ] || [ "$rc" -eq 137 ]; then
        text="TIMEOUT after $limit s (number $n)"
        timeouts=$((timeouts + 1))
    elif [ "$rc" -ne 0 ] || [[ ${output%%$'\n'*} != backend=*"::${types[$backend]}" ]] ||
        [[ $text == *$'\n'* ]]; then
        text="UNEXPECTED number $n, exit status $rc: ${output//$'\n'/ | }"
        unexpected=$((unexpected + 1))
    fi
}

for mode in normal checked; do
    for backend in "${backends[@]}"; do
        for side in host "$target"; do
            label="$mode $backend $side"
            # The deliberate overflows must panic exactly when the checks are on.
            for n in "${probes[@]}"; do
                run "$mode" "$backend" "$side" "$n"
                echo "$label: $text"
                want="probe $n no panic: *"
                [ "$mode" = normal ] || want="probe $n panicked at *overflow*"
                # shellcheck disable=SC2053 # a pattern on purpose
                if [[ $text != $want && $text != TIMEOUT* && $text != UNEXPECTED* ]]; then
                    echo "$label: UNEXPECTED the overflow checks are not as asked"
                    unexpected=$((unexpected + 1))
                fi
            done
            for ((n = 1; n <= calls; n++)); do
                run "$mode" "$backend" "$side" "$n"
                echo "$label: $text"
                printf -v id '%02d' "$n"
                case $text in
                    "call $id OK "*) ;;
                    "call $id WRONG "*) wrong=$((wrong + 1)) ;;
                    TIMEOUT* | "UNEXPECTED number "*) ;;
                    *) unexpected=$((unexpected + 1)) ;;
                esac
            done
        done
    done
done

echo "Summary: $wrong wrong, $unexpected unexpected, $timeouts timeouts"
if [ "$timeouts" -ne 0 ]; then exit 4; fi
if [ "$unexpected" -ne 0 ]; then exit 5; fi
if [ "$wrong" -ne 0 ]; then exit 1; fi
exit 0
