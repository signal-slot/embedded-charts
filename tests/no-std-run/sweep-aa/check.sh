#!/usr/bin/env bash
# Draws the generated fills and anti-aliased marks and charts on the host and on
# two emulated processors and compares every line. Nothing is stored: all sides
# are built from this tree.
#
#   check.sh [<backend>...]      default: all five maths backends; the
#                                anti-aliased cases need floating-point
#   check.sh --self-test [<backend>]   proves that the check can fail (default:
#                                      integer-math, which is quick)
#
# Targets: thumbv6m-none-eabi on QEMU mps2-an385 (a Cortex-M3 that runs
# Cortex-M0 code) and riscv32imac-unknown-none-elf on QEMU's riscv32 virt.
#
# Environment:
#   SWEEP_SEED, SWEEP_CASES   other cases (default: seed 595, 40 per family)
#   QEMU_TIMEOUT              seconds for one emulator run (default 600)
#   QEMU_SYSTEM_ARM, QEMU_SYSTEM_RISCV32   the emulators to use
#
# Exit status: 0 all lines match; 1 a difference, missing case, panic, timeout
# or failed build; 2 wrong usage or an emulator is missing.
set -euo pipefail
export LC_ALL=C

here=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
all=(floating-point libm-math fixed-point integer-math cordic-math)
limit=${QEMU_TIMEOUT:-600}
out=$here/target/check
min_fills=100
min_marks=200
fill_families=(fill_linear fill_linear_blend fill_radial fill_radial_blend fill_pattern fill_palette)
mark_families=(aa_line aa_polyline aa_polyline_iter aa_circle aa_ring aa_sector aa_line_chart
    aa_smoothed_chart aa_animated_chart aa_pie_chart aa_donut_chart aa_scatter_chart)
declare -A types=(
    [floating-point]=FloatingPointBackend
    [libm-math]=LibmBackend
    [fixed-point]=FixedPointBackend
    [integer-math]=IntegerBackend
    [cordic-math]=CordicBackend
)

die() {
    echo "check.sh: $*" >&2
    exit 2
}

self_test=0
backends=()
for arg in "$@"; do
    case $arg in
        --self-test) self_test=1 ;;
        -h | --help)
            sed -n '2,/^set /{/^set /d;s/^# \{0,1\}//;p}' "${BASH_SOURCE[0]}"
            exit 0
            ;;
        *)
            [[ " ${all[*]} " == *" $arg "* ]] || die "unknown backend '$arg' (${all[*]})"
            [[ " ${backends[*]} " == *" $arg "* ]] || backends+=("$arg")
            ;;
    esac
done
if [ "${#backends[@]}" -eq 0 ]; then
    backends=("${all[@]}")
    # Without the slow anti-aliased cases.
    [ "$self_test" -eq 0 ] || backends=(integer-math)
fi
[[ $limit =~ ^[1-9][0-9]*$ ]] || die "QEMU_TIMEOUT is not a positive number"

# ---------------------------------------------------------------- emulators

arm=${QEMU_SYSTEM_ARM:-qemu-system-arm}
"$arm" -machine help 2>/dev/null | grep '^mps2-an385 ' >/dev/null ||
    die "$arm does not run or has no mps2-an385 machine (Debian/Ubuntu: qemu-system-arm)"

# qemu-system-riscv32 is looked for in the same way by every check: the
# variable, then PATH, then a copy unpacked under $CONNECTED_DEPS_DIR (target/
# without it). One counts only if it runs and has the virt machine.
qemu_works() { "$@" -machine help 2>/dev/null | grep '^virt ' >/dev/null; }

# use_unpacked <root>: QEMU_RISCV runs the program that was unpacked there.
use_unpacked() {
    local root=$1 libs
    [ -x "$root/usr/bin/qemu-system-riscv32" ] || return 1
    libs=$root/usr/lib/$(uname -m)-linux-gnu:$root/lib/$(uname -m)-linux-gnu
    QEMU_RISCV=(env "LD_LIBRARY_PATH=$libs${LD_LIBRARY_PATH:+:$LD_LIBRARY_PATH}"
        "$root/usr/bin/qemu-system-riscv32")
    qemu_works "${QEMU_RISCV[@]}"
}

find_riscv() {
    local deps=${CONNECTED_DEPS_DIR:-$here/target} root
    local name=QEMU_SYSTEM_RISCV32 other=QEMU_RISCV32
    [ -n "${!name:-}" ] || name=$other
    if [ -n "${!name:-}" ]; then
        QEMU_RISCV=("${!name}")
        qemu_works "${QEMU_RISCV[@]}" ||
            die "\$$name (${!name}) does not run or has no virt machine"
        return
    fi
    QEMU_RISCV=(qemu-system-riscv32)
    if qemu_works "${QEMU_RISCV[@]}"; then return; fi
    # qemu-riscv32 is where checks unpack it; the others are older places.
    for root in "$deps"/{qemu-riscv32/root,qemu-riscv/root,qemu-system-misc,qemu-system-misc/root}; do
        if use_unpacked "$root"; then return; fi
    done
    die "no usable qemu-system-riscv32. Install it (Debian/Ubuntu: qemu-system-riscv," \
        "before 26.04 qemu-system-misc) or set QEMU_SYSTEM_RISCV32; see README.md"
}
find_riscv

# -------------------------------------------------------------- one backend

now() { date +%s%3N; }
seconds() { printf '%d.%d s' $((($2 - $1) / 1000)) $((($2 - $1) % 1000 / 100)); }

# build <directory> <features> <target>...: the programs go to
# <directory>/<target>. All builds share one cargo directory and so the
# dependencies; cargo runs the targets of one build in parallel.
build() {
    local dir=$1 features=$2 t flags=()
    shift 2
    for t in "$@"; do
        flags+=(--target "$t")
        # Else an old program is copied when the new one gets another name.
        rm -f "$out/cargo/$t/release/sweep-aa"
    done
    (cd "$here" && cargo build --quiet --release --locked --no-default-features \
        --features "$features" --target-dir "$out/cargo" "${flags[@]}") || return 1
    for t in "$@"; do cp "$out/cargo/$t/release/sweep-aa" "$dir/$t" || return 1; done
}

# compare <label> <directory> <file of the emulator> <its exit status>:
# prints what is wrong; the status is 1 if anything is.
compare() {
    local label=$1 host=$2/host.txt got=$2/$3 rc=$4 bad=0
    case $rc in
        0) ;;
        124 | 137) echo "FAIL $label: timeout after $limit s" && bad=1 ;;
        *) echo "FAIL $label: the emulator ended with status $rc" && bad=1 ;;
    esac
    if grep '^PANIC' "$got" | sed "s/^/FAIL $label: /" | grep .; then bad=1; fi
    # Lines are matched by family and case number, so that a missing one
    # does not shift the others.
    awk -v label="$label" '
        FNR == 1 { file++ }
        { key = $1 ~ /^(BEGIN|END)$/ ? $1 : $1 " " $2 }
        file == 1 { want[key] = $0; order[++n] = key; next }
        key in seen || !(key in want) {
            if ($0 != "" && $1 != "PANIC") { print "DIFF " label ": unexpected line: " $0; bad = 1 }
            next
        }
        { seen[key] = $0 }
        END {
            for (i = 1; i <= n; i++) {
                key = order[i]
                if (!(key in seen)) { missing++; if (missing <= 5) print "DIFF " label ": missing: " key }
                else if (seen[key] != want[key]) {
                    print "DIFF " label ": host   " want[key]
                    print "DIFF " label ": target " seen[key]
                    bad = 1
                }
            }
            if (missing) print "DIFF " label ": " missing " of " n " lines missing"
            exit (bad || missing) ? 1 : 0
        }' "$host" "$got" || bad=1
    return "$bad"
}

# complete <backend> <host file>: the host used that backend and ran SWEEP_CASES
# cases of every family, and at least half of each family is ok and lights a
# pixel. The targets are compared with the host line by line, so this holds for
# them too.
complete() {
    local names="${fill_families[*]}"
    [ "$1" != floating-point ] || names+=" ${mark_families[*]}"
    awk -v label="$1" -v type="${types[$1]}" -v cases="${SWEEP_CASES:-40}" -v list="$names" '
        $1 == "BEGIN" { right = $NF ~ ("::" type "$"); next }
        $1 == "END" { next }
        { n[$1]++ }
        $3 == "ok" && $NF != "lit=0" { drawn[$1]++ }
        END {
            if (!right) { print "FAIL " label ": the host does not use " type; bad = 1 }
            count = split(list, names, " ")
            for (i = 1; i <= count; i++) {
                name = names[i]
                if (n[name] + 0 != cases + 0) {
                    print "FAIL " label ": " n[name] + 0 " of " cases + 0 " cases of " name; bad = 1
                } else if (2 * drawn[name] < n[name]) {
                    print "FAIL " label ": only " drawn[name] + 0 " of " n[name] " cases of " name " drew something"; bad = 1
                }
            }
            exit bad
        }' "$2"
}

# run <backend> <directory>: runs the built programs and prints a report;
# leaves the verdict in <directory>/verdict.
run() {
    local backend=$1 dir=$2 bad=0 arm_rc=0 riscv_rc=0 fills marks start end arm_pid
    start=$(now)
    if ! "$dir/$host" >"$dir/host.txt"; then
        echo "FAIL $backend: the host program failed" && bad=1
    fi
    # Counted from the lines; compare() makes sure that the targets have them all.
    fills=$(grep -c '^fill_' "$dir/host.txt" || true)
    marks=$(grep -c '^aa_' "$dir/host.txt" || true)
    if [ "$fills" -lt "$min_fills" ]; then
        echo "FAIL $backend: only $fills fill cases, fewer than $min_fills" && bad=1
    fi
    if [ "$backend" = floating-point ] && [ "$marks" -lt "$min_marks" ]; then
        echo "FAIL $backend: only $marks anti-aliased cases, fewer than $min_marks" && bad=1
    fi
    complete "$backend" "$dir/host.txt" || bad=1
    timeout -k 5 "$limit" "$arm" -machine mps2-an385 -nographic -monitor none -serial none \
        -semihosting-config enable=on,target=native -kernel "$dir/thumbv6m-none-eabi" \
        </dev/null >"$dir/arm.txt" 2>"$dir/arm.err" &
    arm_pid=$!
    timeout -k 5 "$limit" "${QEMU_RISCV[@]}" -M virt -bios none -nodefaults -display none \
        -monitor none -serial stdio -kernel "$dir/riscv32imac-unknown-none-elf" \
        </dev/null >"$dir/riscv.txt" 2>"$dir/riscv.err" || riscv_rc=$?
    wait "$arm_pid" || arm_rc=$?
    end=$(now)
    sed 's/^/qemu: /' "$dir/arm.err" "$dir/riscv.err"
    compare "$backend thumbv6m" "$dir" arm.txt "$arm_rc" || bad=1
    compare "$backend riscv32imac" "$dir" riscv.txt "$riscv_rc" || bad=1
    echo "$backend: $marks anti-aliased and $fills fill cases on each target, emulators $(seconds "$start" "$end")"
    if [ "$bad" -eq 0 ]; then echo PASS; else echo FAIL; fi >"$dir/verdict"
}

# --------------------------------------------------------------- self-test

# expect <fault> <pattern>: the verdict must be FAIL for each target, and for
# the reason that the fault gives.
expect() {
    local fault=$1 target report=$out/$1/report
    if [ "$(cat "$out/$1/verdict")" != FAIL ]; then
        echo "not ok $fault: the check passed" && return 1
    fi
    for target in thumbv6m riscv32imac; do
        if ! grep -m 1 -E "$target: $2" "$report" | sed "s/^/ok $fault: /" | grep .; then
            echo "not ok $fault: no line '$target: $2'"
            cat "$report"
            return 1
        fi
    done
}

mkdir -p "$out"
exec 9>"$out/lock"
flock -n 9 || die "another check runs in this tree"
begin=$(now)

host=$(rustc -vV | sed -n 's/^host: //p')
targets=(thumbv6m-none-eabi riscv32imac-unknown-none-elf)
# It would change the settings of the host program and the images alike.
unset CARGO_BUILD_TARGET

# prepare <name>: an empty $out/<name>
prepare() {
    mkdir -p "$out/$1"
    rm -f "${out:?}/${1:?}"/*
}

failed=0
if [ "$self_test" -eq 1 ]; then
    # One backend is enough: the faults are in the sweep, not in the maths.
    b=${backends[0]}
    prepare none
    build "$out/none" "$b" "$host" "${targets[@]}" || die "the sweep does not build"
    run "$b" "$out/none" >"$out/none/report" 2>&1 9>&- &
    for fault in checksum missing panic hang; do
        prepare "$fault"
        build "$out/$fault" "$b,fault-$fault" "${targets[@]}" || die "the fault does not build"
        cp "$out/none/$host" "$out/$fault/$host"
        # Nothing but the hanging image needs the time limit.
        (
            [ "$fault" != hang ] || limit=10
            run "$b" "$out/$fault"
        ) >"$out/$fault/report" 2>&1 9>&- &
    done
    wait
    # Without a fault the check must pass, or the rest proves nothing.
    if [ "$(cat "$out/none/verdict")" != PASS ]; then
        cat "$out/none/report"
        failed=1
    fi
    echo "no fault: $(cat "$out/none/verdict")"
    expect checksum 'target fill_linear 1 ok' || failed=1
    expect missing 'missing: fill_linear 1$' || failed=1
    expect panic 'PANIC .*deliberate fault' || failed=1
    expect hang 'timeout after' || failed=1
    # A family that is lost on both sides does not show in the comparison.
    grep -v '^fill_pattern ' "$out/none/host.txt" >"$out/none/lost.txt"
    lost=$(complete "$b" "$out/none/lost.txt") || true
    if [ "$lost" = "FAIL $b: 0 of ${SWEEP_CASES:-40} cases of fill_pattern" ]; then
        echo "ok lost: $lost"
    else
        echo "not ok lost: '$lost'" && failed=1
    fi
else
    for b in "${backends[@]}"; do
        prepare "$b"
        if build "$out/$b" "$b" "$host" "${targets[@]}" 2>"$out/$b/build.err"; then
            run "$b" "$out/$b" >"$out/$b/report" 2>&1 9>&- &
        else
            cat "$out/$b/build.err" >"$out/$b/report"
            echo "FAIL build error" >"$out/$b/verdict"
        fi
    done
    built=$(now)
    wait
    for b in "${backends[@]}"; do
        cat "$out/$b/report"
        verdict=$(cat "$out/$b/verdict" 2>/dev/null || echo "FAIL did not finish")
        echo "$b: $verdict"
        [ "$verdict" = PASS ] || failed=1
    done
    echo "Build $(seconds "$begin" "$built")"
fi
echo "Wall time $(seconds "$begin" "$(now)")"
exit "$failed"
