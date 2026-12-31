#!/usr/bin/env bash
# Feeds extreme inputs to the library on the host and on two emulated processors
# and compares every line. Nothing is stored: all sides are built from this tree.
#
#   check.sh [<backend>...]      default: all five maths backends
#   check.sh --self-test         proves that the check can fail
#
# Targets: thumbv6m-none-eabi on QEMU mps2-an385 (a Cortex-M3 that runs
# Cortex-M0 code) and riscv32imac-unknown-none-elf on QEMU's riscv32 virt.
#
# Environment:
#   RUN_TIMEOUT   seconds for one run of the host program or of an emulator
#                 (default 120; with --self-test 10)
#   QEMU_SYSTEM_ARM, QEMU_SYSTEM_RISCV32   the emulators to use
#
# Exit status: 0 all lines match; 1 a difference, missing case, wrong maths
# backend, too few cases that succeed or draw, panic, timeout or failed build;
# 2 wrong usage or an emulator is missing.
set -euo pipefail
export LC_ALL=C

here=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
all=(floating-point libm-math fixed-point integer-math cordic-math)
out=$here/target/check
# What every backend must run: cases of each of these kinds (the name up to the
# first slash), and so many cases in all. Fewer means that cases got lost on all
# sides. The kinds in `drawing` draw into the frame.
drawing=(line smoothed_line curve bar stacked_bars stacked_lines pie donut scatter gauge heatmap
    box_plot error_bars axis line_axes)
kinds=("${drawing[@]}" nice_range nice_bounds ticks scale axis_value aggregate bounds)
# The smallest count of a backend today; raise it when cases are added.
min_cases=8996
# The type of the maths backend that each feature must select.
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

mode=check
backends=()
for arg in "$@"; do
    case $arg in
        --self-test) mode=self-test ;;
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
limit=${RUN_TIMEOUT:-$([ "$mode" = check ] && echo 120 || echo 10)}
[[ $limit =~ ^[1-9][0-9]*$ ]] || die "RUN_TIMEOUT is not a positive number"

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
        rm -f "$out/cargo/$t/release/extreme-inputs"
    done
    (cd "$here" && cargo build --quiet --release --locked --no-default-features \
        --features "$features" --target-dir "$out/cargo" "${flags[@]}") || return 1
    for t in "$@"; do cp "$out/cargo/$t/release/extreme-inputs" "$dir/$t" || return 1; done
}

# ended <label> <file> <exit status>: reports a run that did not end well, with
# the case it was in.
ended() {
    local label=$1 file=$2 rc=$3 last bad=0
    last=$(grep -v -e '^PANIC' -e '^$' "$file" | tail -n 1 | cut -d ' ' -f 1) || true
    case $rc in
        0) ;;
        124 | 137) echo "FAIL $label: timeout after $limit s in case $last" && bad=1 ;;
        *) echo "FAIL $label: ended with status $rc in case $last" && bad=1 ;;
    esac
    if grep '^PANIC' "$file" | sed "s/^/FAIL $label: /" | grep .; then bad=1; fi
    return "$bad"
}

# complete <label> <host file>: the host ran everything that it should, with the
# backend that the label starts with, and not only cases that fail or draw
# nothing. The targets are compared with it line by line.
complete() {
    local label=$1 file=$2 kind cases bad=0 type=${types[${1%% *}]}
    if ! head -n 1 "$file" | grep -q "^BEGIN backend=.*::$type\$"; then
        echo "FAIL $label: the backend is not $type" && bad=1
    fi
    # At least a twentieth of each kind must be ok, as many inputs are refused on
    # purpose, and a tenth of each drawing kind must draw something.
    awk -v label="$label" -v all="${kinds[*]}" -v drawing="${drawing[*]}" '
        { split($1, part, "/"); kind = part[1]; n[kind]++ }
        $2 == "ok" { ok[kind]++; if ($4 != "lit=0") lit[kind]++ }
        END {
            count = split(all, names, " ")
            for (i = 1; i <= count; i++) if (20 * ok[names[i]] < n[names[i]]) {
                print "FAIL " label ": only " ok[names[i]] + 0 " of " n[names[i]] " cases of " names[i] " are ok"
                bad = 1
            }
            count = split(drawing, names, " ")
            for (i = 1; i <= count; i++) if (10 * lit[names[i]] < n[names[i]]) {
                print "FAIL " label ": only " lit[names[i]] + 0 " of " n[names[i]] " cases of " names[i] " drew something"
                bad = 1
            }
            exit bad
        }' "$file" || bad=1
    cases=$(sed -n 's/^END cases=//p' "$file")
    if [ "${cases:-0}" -lt "$min_cases" ]; then
        echo "FAIL $label: ${cases:-0} cases, fewer than $min_cases" && bad=1
    fi
    for kind in "${kinds[@]}"; do
        grep -q "^$kind/" "$file" || { echo "FAIL $label: no case of $kind" && bad=1; }
    done
    if cut -d ' ' -f 1 "$file" | sort | uniq -d | sed "s/^/FAIL $label: name used twice: /" |
        grep .; then bad=1; fi
    return "$bad"
}

# compare <label> <host file> <emulator file>: lines are matched by the name of
# the case, so that a missing one does not shift the others.
compare() {
    awk -v label="$1" '
        FNR == 1 { file++ }
        file == 1 { want[$1] = $0; order[++n] = $1; next }
        $1 in seen || !($1 in want) {
            if ($0 != "" && $1 != "PANIC") { print "DIFF " label ": unexpected line: " $0; bad = 1 }
            next
        }
        { seen[$1] = $0 }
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
        }' "$2" "$3"
}

# run <backend> <directory>: runs the built programs and prints a report;
# leaves the verdict in <directory>/verdict.
run() {
    local backend=$1 dir=$2 bad=0 rc=0 arm_rc=0 riscv_rc=0 start arm_pid riscv_pid
    start=$(now)
    timeout -k 5 "$limit" "$arm" -machine mps2-an385 -nographic -monitor none -serial none \
        -semihosting-config enable=on,target=native -kernel "$dir/thumbv6m-none-eabi" \
        </dev/null >"$dir/arm.txt" 2>"$dir/arm.err" &
    arm_pid=$!
    timeout -k 5 "$limit" "${QEMU_RISCV[@]}" -M virt -bios none -nodefaults -display none \
        -monitor none -serial stdio -kernel "$dir/riscv32imac-unknown-none-elf" \
        </dev/null >"$dir/riscv.txt" 2>"$dir/riscv.err" &
    riscv_pid=$!
    timeout -k 5 "$limit" "$dir/$host" </dev/null >"$dir/host.txt" 2>"$dir/host.err" || rc=$?
    wait "$arm_pid" || arm_rc=$?
    wait "$riscv_pid" || riscv_rc=$?
    sed 's/^/stderr: /' "$dir"/{host,arm,riscv}.err
    ended "$backend host" "$dir/host.txt" "$rc" || bad=1
    complete "$backend host" "$dir/host.txt" || bad=1
    ended "$backend thumbv6m" "$dir/arm.txt" "$arm_rc" || bad=1
    compare "$backend thumbv6m" "$dir/host.txt" "$dir/arm.txt" || bad=1
    ended "$backend riscv32imac" "$dir/riscv.txt" "$riscv_rc" || bad=1
    compare "$backend riscv32imac" "$dir/host.txt" "$dir/riscv.txt" || bad=1
    echo "$backend: $(sed -n 's/^END cases=//p' "$dir/host.txt") cases, runs $(seconds "$start" "$(now)")"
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
        if ! grep -E "$target: $2" "$report" | sed "s/^/ok $fault: /" | head -n 1 | grep .; then
            echo "not ok $fault: no line '$target: $2'"
            head -n 20 "$report"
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
# These would change the settings of the host program and the images.
unset CARGO_BUILD_TARGET CARGO_PROFILE_RELEASE_OVERFLOW_CHECKS CARGO_PROFILE_RELEASE_DEBUG_ASSERTIONS

# prepare <name>: an empty $out/<name>
prepare() {
    mkdir -p "$out/$1"
    rm -f "${out:?}/${1:?}"/*
}

failed=0
if [ "$mode" = self-test ]; then
    # One backend is enough: the faults are in the runner, not in the maths.
    b=${backends[0]}
    faults=(checksum missing panic hang)
    prepare none
    build "$out/none" "$b" "$host" "${targets[@]}" || die "the program does not build"
    for fault in "${faults[@]}"; do
        prepare "$fault"
        build "$out/$fault" "$b,fault-$fault" "${targets[@]}" || die "the fault does not build"
        cp "$out/none/$host" "$out/$fault/$host"
    done
    # Without a fault the check must pass, or the rest proves nothing. It runs
    # alone and with the usual limit, so that a slow machine is not a fault.
    fault_limit=$limit limit=120
    run "$b" "$out/none" >"$out/none/report" 2>&1 9>&-
    limit=$fault_limit
    cat "$out/none/report"
    echo "no fault: $(cat "$out/none/verdict")"
    [ "$(cat "$out/none/verdict")" = PASS ] || failed=1
    for fault in "${faults[@]}"; do
        run "$b" "$out/$fault" >"$out/$fault/report" 2>&1 9>&- &
    done
    wait
    second=$(sed -n 3p "$out/none/host.txt" | cut -d ' ' -f 1)
    expect checksum "target $second " || failed=1
    expect missing "missing: $second\$" || failed=1
    expect panic 'PANIC .*deliberate fault' || failed=1
    expect hang "timeout after $limit s in case $second\$" || failed=1
    # A chart type that is gone on all sides.
    grep -v '^pie/' "$out/none/host.txt" >"$out/none/no-pie.txt"
    lost=$(complete "$b no-pie" "$out/none/no-pie.txt") || true
    if grep -qx "FAIL $b no-pie: no case of pie" <<<"$lost"; then echo "ok lost: $lost"; else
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
