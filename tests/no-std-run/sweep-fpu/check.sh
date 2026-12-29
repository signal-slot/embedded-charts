#!/usr/bin/env bash
# Draws the generated charts of ../sweep-charts on the host and, with a hardware
# FPU, on an emulated Cortex-M4 and compares every line. Nothing is stored: both
# sides are built from this tree.
#
#   check.sh [<backend>...]      default: all five maths backends
#   check.sh --self-test         proves that the check can fail
#
# Target: thumbv7em-none-eabihf on QEMU mps2-an386 (Cortex-M4 with FPU).
#
# Environment:
#   SWEEP_SEED, SWEEP_CASES   other cases (default: seed 595, 40 per chart type)
#   QEMU_TIMEOUT              seconds for one emulator run (default 120)
#   QEMU_SYSTEM_ARM           the emulator to use
#   LLVM_OBJDUMP              the disassembler (default: the toolchain's)
#
# Exit status: 0 all lines match; 1 a difference, missing case, panic, timeout,
# failed build or an image without FPU code; 2 wrong usage or a tool is missing.
set -euo pipefail
export LC_ALL=C

here=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
all=(floating-point libm-math fixed-point integer-math cordic-math)
limit=${QEMU_TIMEOUT:-120}
out=$here/target/check
min_cases=200
families=(line smoothed_line curve bar stacked_bars stacked_lines pie donut scatter gauge
    heatmap box_plot error_bars)
declare -A types=(
    [floating-point]=FloatingPointBackend
    [libm-math]=LibmBackend
    [fixed-point]=FixedPointBackend
    [integer-math]=IntegerBackend
    [cordic-math]=CordicBackend
)
target=thumbv7em-none-eabihf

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
[ "${#backends[@]}" -gt 0 ] || backends=("${all[@]}")
[[ $limit =~ ^[1-9][0-9]*$ ]] || die "QEMU_TIMEOUT is not a positive number"

# ------------------------------------------------------------------- tools

arm=${QEMU_SYSTEM_ARM:-qemu-system-arm}
"$arm" -machine help 2>/dev/null | grep '^mps2-an386 ' >/dev/null ||
    die "$arm does not run or has no mps2-an386 machine (Debian/Ubuntu: qemu-system-arm)"

host=$(rustc -vV | sed -n 's/^host: //p')
objdump=${LLVM_OBJDUMP:-$(rustc --print sysroot)/lib/rustlib/$host/bin/llvm-objdump}
"$objdump" --version >/dev/null 2>&1 ||
    die "no llvm-objdump; run 'rustup component add llvm-tools' or set LLVM_OBJDUMP"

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
        rm -f "$out/cargo/$t/release/sweep-fpu"
    done
    (cd "$here" && cargo build --quiet --release --locked --no-default-features \
        --features "$features" --target-dir "$out/cargo" "${flags[@]}") || return 1
    for t in "$@"; do cp "$out/cargo/$t/release/sweep-fpu" "$dir/$t" || return 1; done
}

# fpu <label> <directory>: the image must hold single-precision FPU
# instructions, and its reset handler must switch the FPU on (CPACR, at
# 0xE000ED88) with none of them in the code that runs before that.
fpu() {
    local label=$1 dir=$2 count early
    "$objdump" -d "$dir/$target" >"$dir/disassembly.txt" || return 1
    # The reset handler with its constants (also named __stext), and __pre_init,
    # which it calls first.
    awk '/^[0-9a-f]+ <(Reset|__stext|__pre_init|DefaultPreInit)>:$/ { on = 1 } /^$/ { on = 0 } on' \
        "$dir/disassembly.txt" >"$dir/reset.txt"
    count=$(grep -cE $'\t''v(add|sub|mul|div|sqrt|cvt|cmpe?|n?ml[as]|fn?m[as]|neg|abs)(\.[a-z0-9]+)+'$'\t' \
        "$dir/disassembly.txt") || true
    early=$(grep -cE $'\t''v[a-z]' "$dir/reset.txt") || true
    echo "$label: $count FPU instructions in the image"
    if [ "$count" -eq 0 ]; then
        echo "FAIL $label: the image has no FPU instructions" && return 1
    fi
    if [ "$early" -ne 0 ] || ! grep -q '#0xf00000' "$dir/reset.txt" ||
        ! grep -q '\.word.*0xe000ed88' "$dir/reset.txt"; then
        echo "FAIL $label: the reset handler does not switch the FPU on first" && return 1
    fi
}

# compare <label> <directory> <file of the emulator> <its exit status>:
# prints what is wrong; the status is 1 if anything is.
compare() {
    local label=$1 host_txt=$2/host.txt got=$2/$3 rc=$4 bad=0
    case $rc in
        0) ;;
        124 | 137) echo "FAIL $label: timeout after $limit s" && bad=1 ;;
        *) echo "FAIL $label: the emulator ended with status $rc" && bad=1 ;;
    esac
    if grep '^PANIC' "$got" | sed "s/^/FAIL $label: /" | grep .; then bad=1; fi
    # Lines are matched by chart type and case number, so that a missing one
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
        }' "$host_txt" "$got" || bad=1
    return "$bad"
}

# complete <backend> <host file>: the host used that backend, ran every case of
# every family, and at least half of each family drew something. The targets are
# compared with the host line by line, so this holds for them too.
complete() {
    awk -v label="$1" -v type="${types[$1]}" -v cases="${SWEEP_CASES:-40}" -v list="${families[*]}" '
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
                    print "FAIL " label ": " n[name] + 0 " of " cases " cases of " name; bad = 1
                } else if (2 * drawn[name] < cases) {
                    print "FAIL " label ": only " drawn[name] + 0 " of " cases " cases of " name " drew something"; bad = 1
                }
            }
            exit bad
        }' "$2"
}

# run <backend> <directory>: runs the built programs and prints a report;
# leaves the verdict in <directory>/verdict.
run() {
    local backend=$1 dir=$2 bad=0 arm_rc=0 cases start end
    fpu "$backend thumbv7em" "$dir" || bad=1
    start=$(now)
    if ! "$dir/$host" >"$dir/host.txt"; then
        echo "FAIL $backend: the host program failed" && bad=1
    fi
    cases=$(sed -n 's/^END cases=//p' "$dir/host.txt")
    if [ "${cases:-0}" -lt "$min_cases" ]; then
        echo "FAIL $backend: the host ran ${cases:-0} cases, fewer than $min_cases" && bad=1
    fi
    complete "$backend" "$dir/host.txt" || bad=1
    timeout -k 5 "$limit" "$arm" -machine mps2-an386 -nographic -monitor none -serial none \
        -semihosting-config enable=on,target=native -kernel "$dir/$target" \
        </dev/null >"$dir/arm.txt" 2>"$dir/arm.err" || arm_rc=$?
    end=$(now)
    sed 's/^/qemu: /' "$dir/arm.err"
    compare "$backend thumbv7em" "$dir" arm.txt "$arm_rc" || bad=1
    echo "$backend: ${cases:-0} cases, host and emulator $(seconds "$start" "$end")"
    if [ "$bad" -eq 0 ]; then echo PASS; else echo FAIL; fi >"$dir/verdict"
}

# --------------------------------------------------------------- self-test

# expect <fault> <pattern>: the verdict must be FAIL, and for the reason that
# the fault gives.
expect() {
    local fault=$1 report=$out/$1/report
    if [ "$(cat "$out/$1/verdict")" != FAIL ]; then
        echo "not ok $fault: the check passed" && return 1
    fi
    if ! grep -E "thumbv7em: $2" "$report" | sed "s/^/ok $fault: /" | head -n 1 | grep .; then
        echo "not ok $fault: no line 'thumbv7em: $2'"
        cat "$report"
        return 1
    fi
}

mkdir -p "$out"
exec 9>"$out/lock"
flock -n 9 || die "another check runs in this tree"
begin=$(now)

# It would change the settings of the host program and the image alike.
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
    build "$out/none" "$b" "$host" "$target" || die "the sweep does not build"
    run "$b" "$out/none" >"$out/none/report" 2>&1 9>&- &
    for fault in checksum missing panic hang; do
        prepare "$fault"
        build "$out/$fault" "$b,fault-$fault" "$target" || die "the fault does not build"
        cp "$out/none/$host" "$out/$fault/$host"
        # Only the hanging image gets the short limit: a busy machine can need
        # more for a run that should reach its end.
        (
            [ "$fault" != hang ] || [ -n "${QEMU_TIMEOUT:-}" ] || limit=10
            run "$b" "$out/$fault"
        ) >"$out/$fault/report" 2>&1 9>&- &
    done
    wait
    # A lost chart type: the images of the run without a fault, and a host
    # program that leaves out every pie case.
    prepare lost
    cp "$out/none/$target" "$out/lost/$target"
    # shellcheck disable=SC2016 # $0 is for the written script
    printf '#!/bin/sh\n"${0%%/*}/../none/%s" | grep -v "^pie "\n' "$host" >"$out/lost/$host"
    chmod +x "$out/lost/$host"
    run "$b" "$out/lost" >"$out/lost/report" 2>&1 9>&-
    # Without a fault the check must pass, or the rest proves nothing.
    echo "no fault: $(cat "$out/none/verdict")"
    [ "$(cat "$out/none/verdict")" = PASS ] || { cat "$out/none/report" && failed=1; }
    expect checksum 'target line 1 ok' || failed=1
    expect missing 'missing: line 1$' || failed=1
    expect panic 'PANIC .*deliberate fault' || failed=1
    expect hang 'timeout after' || failed=1
    # The targets now have extra lines, so also ask for the reason.
    lost="FAIL $b: 0 of ${SWEEP_CASES:-40} cases of pie"
    if [ "$(cat "$out/lost/verdict")" = FAIL ] && grep -qxF "$lost" "$out/lost/report"; then
        echo "ok lost: $lost"
    else
        echo "not ok lost: no verdict FAIL with '$lost'"
        cat "$out/lost/report"
        failed=1
    fi
else
    for b in "${backends[@]}"; do
        prepare "$b"
        if build "$out/$b" "$b" "$host" "$target" 2>"$out/$b/build.err"; then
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
