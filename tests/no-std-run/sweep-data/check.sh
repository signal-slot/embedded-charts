#!/usr/bin/env bash
# Runs the seeded data sweep on the host and on two emulated processors, for
# all five maths backends, and compares every case. See README.md.
#
#   check.sh [backend...]                      compare (default: all five)
#   check.sh --self-test [backend]             prove that the check can fail
#   check.sh --trace "FAMILY CASE" [backend]   print the values of one case:
#                                              host | mps2-an385 | riscv32-virt
#
# Environment: QEMU_TIMEOUT (seconds per run, 60), QEMU_RISCV32 (path of
# qemu-system-riscv32).
#
# Exit status: 0 every case is equal, 1 a value differs, a case is missing, a
# panic, a timeout or a failed build, 2 the check cannot run, 3 every value
# matches and only the bits of NaN results differ.
set -euo pipefail
export LC_ALL=C

# It could make cd enter another checkout.
unset CDPATH
cd "$(dirname "${BASH_SOURCE[0]}")"

declare -A types=(
    [floating-point]=FloatingPointBackend
    [libm-math]=LibmBackend
    [fixed-point]=FixedPointBackend
    [integer-math]=IntegerBackend
    [cordic-math]=CordicBackend
)
all_backends=(floating-point libm-math fixed-point integer-math cordic-math)
# thumbv6m code runs on an emulated Cortex-M3.
declare -A triples=(
    [host]=$(rustc -vV | sed -n 's/^host: //p')
    [mps2-an385]=thumbv6m-none-eabi
    [riscv32-virt]=riscv32imac-unknown-none-elf
)
machines=(mps2-an385 riscv32-virt)
# Fewer cases than this mean that the sweep itself is broken.
min_cases=500
# The least cases of each family; at least half of them must be ok.
families="ring=120 mean=60 median=60 min-max=60 first=60 last=60 max=60 min=60 group-stats=60
    lttb=120 uniform=60 stream-buffer=60 pipeline=60 bounds=120 log-scale=180 linear-scale=120"

die() {
    echo "check.sh: $*" >&2
    exit 2
}

mode=compare
traced=""
backends=()
while [ $# -gt 0 ]; do
    case $1 in
        --self-test) mode=self-test ;;
        --trace)
            mode=trace
            [ $# -ge 2 ] || die '--trace needs "FAMILY CASE"'
            traced=$2
            shift
            ;;
        -h | --help)
            sed -n '2,/^set /{/^#/s/^# \{0,1\}//p}' check.sh
            exit 0
            ;;
        *)
            [ -n "${types[$1]:-}" ] || die "unknown option or backend: $1"
            # Twice the same one would share its files.
            [[ " ${backends[*]} " == *" $1 "* ]] || backends+=("$1")
            ;;
    esac
    shift
done
if [ "${#backends[@]}" -eq 0 ]; then
    backends=("${all_backends[@]}")
    [ "$mode" = compare ] || backends=(libm-math)
fi
[ "$mode" = compare ] || [ "${#backends[@]}" -eq 1 ] || die "--$mode takes one backend"

limit=${QEMU_TIMEOUT:-60}
[[ $limit =~ ^[1-9][0-9]*$ ]] || die "QEMU_TIMEOUT must be whole seconds"

# ---------------------------------------------------------------------- QEMU

# Ubuntu's package, unpacked without root.
qemu_dir=${CONNECTED_DEPS_DIR:-$PWD/target}/qemu-system-misc

fetch_qemu() {
    local new
    echo "unpacking qemu-system-misc into $qemu_dir" >&2
    mkdir -p "$(dirname "$qemu_dir")"
    new=$(mktemp -d "$qemu_dir.XXXXXX")
    (cd "$new" && apt-get download qemu-system-misc) >&2 &&
        dpkg-deb -x "$new"/qemu-system-misc_*.deb "$new/root" &&
        mv -T "$new/root" "$qemu_dir" &&
        rm -rf "${new:?}"
}

qemu_arm=$(command -v qemu-system-arm) || die "qemu-system-arm not found"
qemu_riscv=${QEMU_RISCV32:-$(command -v qemu-system-riscv32 || true)}
if [ -z "$qemu_riscv" ]; then
    qemu_riscv=$qemu_dir/usr/bin/qemu-system-riscv32
    [ -x "$qemu_riscv" ] || fetch_qemu || die "cannot get qemu-system-riscv32"
fi
"$qemu_riscv" --version >/dev/null || die "$qemu_riscv does not run"

# ------------------------------------------------------------- build and run

unset CARGO_BUILD_TARGET CARGO_TARGET_DIR
mkdir -p target
exec 9>target/check.lock
flock 9 # two checks at once would overwrite each other's files
results=$PWD/target/results/$mode
rm -rf "$results"
mkdir -p "$results"

# build BACKEND NAME [FEATURE]: the programs NAME-<machine>. One cargo call and
# one target directory for everything: the dependencies are compiled once, and
# cargo spreads the three targets over the cores.
build() {
    local backend=$1 name=$2 feature=${3:-} machine
    local args=(--quiet --locked --release --target-dir target/build
        --features "$backend $feature")
    for machine in "${!triples[@]}"; do
        args+=(--target "${triples[$machine]}")
        # Else an old program is copied when the new one gets another name.
        rm -f "target/build/${triples[$machine]}/release/sweep-data"
    done
    cargo build "${args[@]}" || return 1
    for machine in "${!triples[@]}"; do
        cp "target/build/${triples[$machine]}/release/sweep-data" "$name-$machine"
    done
}

# run MACHINE PROGRAM SECONDS: output to PROGRAM.txt, exit status to
# PROGRAM.status.
run() {
    local machine=$1 program=$2 seconds=$3 status=0 command
    case $machine in
        host) command=("$program") ;;
        mps2-an385)
            command=("$qemu_arm" -machine mps2-an385 -cpu cortex-m3 -display none
                -monitor none -serial none
                -semihosting-config "enable=on,target=native" -kernel "$program")
            ;;
        riscv32-virt)
            command=("$qemu_riscv" -M virt -bios none -display none
                -monitor none -serial stdio -kernel "$program")
            ;;
    esac
    timeout --kill-after=5 "$seconds" "${command[@]}" \
        >"$program.txt" 2>"$program.stderr" </dev/null || status=$?
    echo "$status" >"$program.status"
}

# complete LABEL HOST_OUTPUT: every family has its cases, and at least half of
# them are ok. compare() holds the targets to the host's cases.
complete() {
    awk -v label="$1" -v list="${families//$'\n'/ }" '
        $1 == "CASE" { n[$2]++; if ($4 == "ok") ok[$2]++ }
        END {
            count = split(list, wanted, " ")
            for (i = 1; i <= count; i++) {
                split(wanted[i], want, "=")
                name = want[1]
                if (n[name] + 0 < want[2] + 0) {
                    print "FAILED " label ": " n[name] + 0 " cases of " name ", fewer than " want[2]; bad = 1
                } else if (2 * ok[name] < n[name]) {
                    print "FAILED " label ": only " ok[name] + 0 " of " n[name] " cases of " name " are ok"; bad = 1
                }
            }
            exit bad
        }' "$2"
}

# finished LABEL PROGRAM BACKEND: fails unless the run ended well and complete.
finished() {
    local label=$1 out=$2.txt status cases
    status=$(cat "$2.status")
    if grep -a -m 1 '^PANIC ' "$out" | sed "s|^PANIC|PANIC $label:|" | grep .; then
        return 1
    elif [ "$status" -eq 124 ] || [ "$status" -eq 137 ]; then
        echo "TIMEOUT $label: last line '$(tail -n 1 "$out")'"
        return 1
    elif [ "$status" -ne 0 ]; then
        echo "FAILED $label: exit status $status, last lines:"
        cat "$out" "$2.stderr" | tail -n 4 | sed 's/^/    /'
        return 1
    elif [ "$(head -n 1 "$out")" != "BACKEND ${types[$3]}" ]; then
        echo "FAILED $label: wrong backend: $(head -n 1 "$out")"
        return 1
    fi
    cases=$(grep -c '^CASE ' "$out" || true)
    if [ "$(tail -n 1 "$out")" != "END cases=$cases" ]; then
        echo "FAILED $label: $cases cases, last line '$(tail -n 1 "$out")'"
        return 1
    elif [ "$cases" -lt "$min_cases" ]; then
        echo "FAILED $label: $cases cases, fewer than $min_cases"
        return 1
    fi
}

# worst STATUS STATUS: 1 before 3 before 0.
worst() {
    if [ "$1" -eq 1 ] || [ "$2" -eq 1 ]; then
        echo 1
    else
        echo $(($1 > $2 ? $1 : $2))
    fi
}

# compare MACHINE BACKEND HOST_PROGRAM PROGRAM: prints what differs. Returns 0,
# 1 or 3 as this script does.
compare() {
    local label="$1 $2"
    finished "host $2" "$3" "$2" || return 1
    finished "$label" "$4" "$2" || return 1
    awk -v label="$label" '
        # CASE family number result... bits values nan: `values` is the checksum
        # in which every NaN counts as the same one.
        $1 != "CASE" { next }
        {
            key = $2 " " $3
            result = $4
            for (f = 5; f <= NF - 3; f++) result = result " " $f
            bits = $(NF - 2); value = result " " $(NF - 1)
        }
        NR == FNR {
            if (key in host) { print "TWICE host: " key; bad = 1 }
            host[key] = value; hostbits[key] = bits; order[++n] = key
            hostnan += $NF; next
        }
        key in target { print "TWICE " label ": " key; bad = 1 }
        {
            target[key] = value; targetbits[key] = bits
            if ($NF) { targetnan++; if (!($2 in family)) names[++m] = $2; family[$2]++ }
        }
        !(key in host) { print "EXTRA " label ": " key; bad = 1 }
        END {
            for (i = 1; i <= n; i++) {
                key = order[i]
                if (!(key in target)) {
                    print "MISSING " label ": " key; bad = 1
                } else if (target[key] != host[key]) {
                    print "DIFF " label ": " key ": " target[key] ", host " host[key]
                    bad = 1
                } else if (targetbits[key] != hostbits[key]) {
                    print "NANBITS " label ": " key ": bits " targetbits[key] \
                        ", host " hostbits[key]
                    nanbits++
                } else equal++
            }
            for (i = 1; i <= m; i++)
                list = list (i > 1 ? ", " : " (") names[i] " " family[names[i]]
            if (m) list = list ")"
            print "OKNAN " label ": cases that returned Ok(NaN): " targetnan + 0 list \
                ", on the host " hostnan + 0 "; see ../findings/sweep-data.md"
            if (bad)
                print "FAILED " label ": " equal + 0 " of " n " cases equal, " \
                    nanbits + 0 " differ only in NaN bits"
            else if (nanbits)
                print "VALUES " label ": " n " of " n " cases match in every value, " \
                    nanbits " of them not in the bits of NaN"
            else
                print "MATCH " label ": " equal + 0 " of " n " cases equal"
            exit bad ? 1 : nanbits ? 3 : 0
        }' "$3.txt" "$4.txt"
}

# start_runs NAME SECONDS MACHINE...: programs of one build, in the background
start_runs() {
    local name=$1 seconds=$2 machine
    shift 2
    for machine in "$@"; do
        run "$machine" "$name-$machine" "$seconds" 9>&- &
    done
}

# --------------------------------------------------------------------- modes

check() {
    local backend machine code status=0 failed=""
    for backend in "${backends[@]}"; do
        if build "$backend" "$results/$backend"; then
            start_runs "$results/$backend" "$limit" host "${machines[@]}"
        else
            failed+=" $backend "
        fi
    done
    wait
    for backend in "${backends[@]}"; do
        if [[ $failed == *" $backend "* ]]; then
            echo "FAILED $backend: build"
            status=1
            continue
        fi
        for machine in "${machines[@]}"; do
            code=0
            compare "$machine" "$backend" "$results/$backend-host" \
                "$results/$backend-$machine" || code=$?
            status=$(worst "$status" "$code")
        done
    done
    # A family that is lost on both sides does not show in the comparison.
    for backend in "${backends[@]}"; do
        [[ $failed == *" $backend "* ]] ||
            complete "host $backend" "$results/$backend-host.txt" || status=1
    done
    return "$status"
}

# Each fault built into the image must fail with its own message and status.
self_test() {
    local backend=${backends[0]} machine fault out host want expected base
    local seconds code status=0
    local faults=(sum missing panic hang)
    # These change what a case returns, differently on the host and the targets.
    local value_faults=(nan-number nan-sign value value-nan zero-sign)
    build "$backend" "$results/none" || return 1
    start_runs "$results/none" "$limit" host "${machines[@]}"
    for fault in "${faults[@]}"; do
        build "$backend" "$results/$fault" "fault-$fault" || return 1
        # A run takes about a second, so 10 are enough to reach the endless loop.
        seconds=$limit
        [ "$fault" != hang ] || seconds=10
        start_runs "$results/$fault" "$seconds" "${machines[@]}"
    done
    for fault in "${value_faults[@]}"; do
        build "$backend" "$results/$fault" "fault-$fault" || return 1
        start_runs "$results/$fault" "$limit" host "${machines[@]}"
    done
    wait
    for machine in "${machines[@]}"; do
        # The library itself may differ: a fault must add its own message.
        base=0
        compare "$machine" "$backend" "$results/none-host" "$results/none-$machine" \
            >"$results/none-$machine.verdict" || base=$?
        if grep -qE '^(DIFF|VALUES|MATCH) ' "$results/none-$machine.verdict"; then
            echo "ok   $machine no fault: $(tail -n 1 "$results/none-$machine.verdict")"
        else
            echo "FAIL $machine no fault:"
            sed 's/^/    /' "$results/none-$machine.verdict"
            status=1
        fi
        for fault in "${faults[@]}" "${value_faults[@]}"; do
            out=$results/$fault-$machine
            host=$results/none-host
            [[ " ${value_faults[*]} " != *" $fault "* ]] || host=$results/$fault-host
            expected=1
            case $fault in
                sum) want="^DIFF $machine $backend: lttb 7: " ;;
                missing) want="^MISSING $machine $backend: lttb 7$" ;;
                panic) want="^PANIC $machine $backend: panicked at " ;;
                hang) want="^TIMEOUT $machine $backend: last line 'CASE lttb 6 " ;;
                nan-number | value | value-nan | zero-sign)
                    want="^DIFF $machine $backend: lttb 7: "
                    ;;
                nan-sign)
                    want="^NANBITS $machine $backend: lttb 7: "
                    # 3, unless the library itself has a value difference.
                    expected=$(worst "$base" 3)
                    ;;
            esac
            code=0
            compare "$machine" "$backend" "$host" "$out" >"$out.verdict" || code=$?
            if [ "$code" -eq "$expected" ] && grep -q "$want" "$out.verdict" &&
                ! grep -q "$want" "$results/none-$machine.verdict"; then
                echo "ok   $machine $fault, status $code: $(grep -m 1 "$want" "$out.verdict")"
            else
                echo "FAIL $machine $fault: status $code, not $expected, output:"
                sed 's/^/    /' "$out.verdict"
                status=1
            fi
        done
    done
    grep -v '^CASE ring ' "$results/none-host.txt" >"$results/lost.txt"
    out=$(complete "host $backend" "$results/lost.txt") || true
    if complete "host $backend" "$results/none-host.txt" &&
        [ "$out" = "FAILED host $backend: 0 cases of ring, fewer than 120" ]; then
        echo "ok   lost family: $out"
    else
        echo "FAIL lost family: '$out'"
        status=1
    fi
    return "$status"
}

trace() {
    local backend=${backends[0]} machine
    build "$backend" "$results/trace" trace || return 1
    start_runs "$results/trace" "$limit" host "${machines[@]}"
    wait
    for machine in host "${machines[@]}"; do
        finished "$machine $backend" "$results/trace-$machine" "$backend" || return 1
        awk -v key="$traced" '
            $1 == "TRACE" { on = ($2 " " $3 == key) }
            on' "$results/trace-$machine.txt" >"$results/$machine.case"
        [ -s "$results/$machine.case" ] || die "no case '$traced'"
    done
    paste -d '|' "$results/host.case" "$results/mps2-an385.case" \
        "$results/riscv32-virt.case" | sed 's/|/ | /g'
}

began=$SECONDS
status=0
case $mode in
    trace) trace || status=1 ;;
    self-test) self_test || status=1 ;;
    compare) check || status=$? ;;
esac
if [ "$mode" != trace ]; then
    case $status in
        0) verdict=passed ;;
        3) verdict="every value matches, NaN bits differ," ;;
        *) verdict=FAILED ;;
    esac
    echo "== $verdict in $((SECONDS - began)) s (outputs: $results)"
fi
exit "$status"
