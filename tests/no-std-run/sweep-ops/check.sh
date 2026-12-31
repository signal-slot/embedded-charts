#!/usr/bin/env bash
# Runs the generated operation sequences on the host and on two emulated
# processors, for all five maths backends, and compares every sequence. See
# README.md.
#
#   check.sh [backend...]                       compare (default: all five)
#   check.sh --self-test [backend]              prove that the check can fail
#   check.sh --trace "TYPE NUMBER" [backend]    print the operations of one
#                                               sequence up to the first
#                                               difference, or all of them
#
# Environment: QEMU_TIMEOUT (seconds per run, 120), QEMU_RISCV32 (path of
# qemu-system-riscv32).
#
# Exit status: 0 every sequence is equal, 1 a difference, a missing sequence or
# type, a wrong backend, a panic, a timeout or a failed build, 2 the check
# cannot run.
set -euo pipefail
export LC_ALL=C

cd "$(dirname "${BASH_SOURCE[0]}")"

declare -A backend_types=(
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
# Not taken from the program, so that a type cannot get lost on both sides.
types="ring stream-buffer source pipeline manager value-animator multi-state"
types+=" stream-animator time-based viewport"
min_sequences=100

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
            [ $# -ge 2 ] || die '--trace needs "TYPE NUMBER"'
            traced=$2
            shift
            ;;
        -h | --help)
            sed -n '2,/^set /{/^#/s/^# \{0,1\}//p}' check.sh
            exit 0
            ;;
        *)
            [ -n "${backend_types[$1]:-}" ] || die "unknown option or backend: $1"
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
if [ "$mode" = trace ]; then
    [[ $traced =~ ^([a-z-]+)\ [0-9]{1,9}$ && " $types " == *" ${BASH_REMATCH[1]} "* ]] ||
        die "--trace needs \"TYPE NUMBER\", with a type of: $types"
fi

limit=${QEMU_TIMEOUT:-120}
[[ $limit =~ ^[1-9][0-9]*$ ]] || die "QEMU_TIMEOUT must be whole seconds"

# ---------------------------------------------------------------------- QEMU

qemu_arm=$(command -v qemu-system-arm) || die "qemu-system-arm not found"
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

# fetch_qemu <directory> <package> [<library package>...]: unpacks them into a
# new directory and, if the emulator in it runs, moves that into place. A copy
# that another check put there first is kept and used.
fetch_qemu() {
    local dir=$1 new deb
    shift
    mkdir -p "$(dirname "$dir")" || return 1
    new=$(mktemp -d "$dir.XXXXXX") || return 1
    mkdir "$new/debs" "$new/root" || return 1
    echo "Fetching $* into $dir (no root needed)..." >&2
    if (cd "$new/debs" && apt-get download "$@") >&2 &&
        (for deb in "$new"/debs/*.deb; do dpkg-deb -x "$deb" "$new/root" || exit 1; done) &&
        use_unpacked "$new/root"; then
        rm -rf "${new:?}/debs"
        (
            flock 8 || exit 1
            use_unpacked "$dir/root" && exit 0
            [ ! -e "$dir" ] || mv -T "$dir" "$new.old" || exit 1
            mv -T "$new" "$dir"
        ) 8>"$dir.lock"
    fi
    rm -rf "${new:?}" "${new:?}.old"
    use_unpacked "$dir/root"
}

# Ubuntu 26.04 has the emulator in qemu-system-riscv, older releases have it in
# qemu-system-misc. Where it does not run as unpacked, its libraries come too.
fetch_emulator() {
    local dir=$1 package libs
    command -v apt-get >/dev/null && command -v dpkg-deb >/dev/null || return 1
    for package in qemu-system-riscv qemu-system-misc; do
        if fetch_qemu "$dir" "$package"; then return; fi
        mapfile -t libs < <(apt-cache depends --recurse --no-recommends --no-suggests \
            --no-conflicts --no-breaks --no-replaces --no-enhances "$package" 2>/dev/null |
            grep '^lib' | sort -u | while read -r lib; do
            dpkg-query -W -f='${Status}' "$lib" 2>/dev/null |
                grep 'install ok installed' >/dev/null || echo "$lib"
        done)
        if [ "${#libs[@]}" -gt 0 ] && fetch_qemu "$dir" "$package" "${libs[@]}"; then return; fi
    done
    return 1
}

find_riscv() {
    local deps=${CONNECTED_DEPS_DIR:-$PWD/target} root
    local name=QEMU_RISCV32 other=QEMU_SYSTEM_RISCV32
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
    if fetch_emulator "$deps/qemu-riscv32"; then return; fi
    die "no usable qemu-system-riscv32. Install it (Debian/Ubuntu: qemu-system-riscv," \
        "before 26.04 qemu-system-misc) or set QEMU_RISCV32; see README.md"
}
find_riscv

# ------------------------------------------------------------- build and run

unset CARGO_BUILD_TARGET CARGO_TARGET_DIR SWEEP_TRACE
mkdir -p target
exec 9>target/check.lock
flock 9 # two checks at once would overwrite each other's files
results=$PWD/target/results/$mode
rm -rf "$results"
mkdir -p "$results"

# one_backend <backend> <cargo tree argument>...: the library is built with that
# maths backend and no other one, and without std.
one_backend() {
    local want=$1 features others
    shift
    features=$(cargo tree --quiet --locked -e normal --prefix none -f '{lib} {f}' "$@" |
        sed -n 's/^embedded_charts \([^ ]*\).*/\1/p' | tr ',' '\n' | sort -u) || return 1
    others=$(grep -xE 'std|[a-z]+-(math|point)' <<<"$features" | grep -vx "$want" || true)
    if [ -n "$others" ] || ! grep -qx "$want" <<<"$features"; then
        echo "FAIL $want: the library is built with ${features//$'\n'/,}, not with $want only"
        return 1
    fi
}

# build NAME FEATURES: the programs NAME-<machine>. One cargo call and one
# target directory for everything: the dependencies are compiled once, and
# cargo spreads the three targets over the cores.
build() {
    local name=$1 features=$2 machine
    local args=(--quiet --locked --release --target-dir target/build --features "$features")
    for machine in "${!triples[@]}"; do
        args+=(--target "${triples[$machine]}")
        # Cargo must make each program anew, or there is none to copy.
        rm -f "target/build/${triples[$machine]}/release/sweep-ops" "$name-$machine"
    done
    cargo build "${args[@]}" || return 1
    for machine in "${!triples[@]}"; do
        cp "target/build/${triples[$machine]}/release/sweep-ops" "$name-$machine" || return 1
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
            command=("${QEMU_RISCV[@]}" -M virt -bios none -display none
                -monitor none -serial stdio -kernel "$program")
            ;;
    esac
    timeout --kill-after=5 "$seconds" "${command[@]}" \
        >"$program.txt" 2>"$program.stderr" </dev/null || status=$?
    echo "$status" >"$program.status"
}

# ended LABEL PROGRAM BACKEND: fails unless the run ended well, with the right
# backend and as many lines as it says.
ended() {
    local label=$1 out=$2.txt status cases
    status=$(cat "$2.status")
    if grep -a -m 1 '^PANIC ' "$out" | sed "s|^PANIC|PANIC $label:|" | grep .; then
        echo "    in: $(grep -a '^CASE ' "$out" | tail -n 1)"
        return 1
    elif [ "$status" -eq 124 ] || [ "$status" -eq 137 ]; then
        echo "TIMEOUT $label: last line '$(tail -n 1 "$out")'"
        return 1
    elif [ "$status" -ne 0 ]; then
        echo "FAILED $label: exit status $status, last lines:"
        cat "$out" "$2.stderr" | tail -n 4 | sed 's/^/    /'
        return 1
    elif [ "$(head -n 1 "$out")" != "BACKEND ${backend_types[$3]}" ]; then
        echo "FAILED $label: wrong backend: $(head -n 1 "$out")"
        return 1
    fi
    cases=$(grep -c '^CASE ' "$out" || true)
    if [ "$(tail -n 1 "$out")" != "END cases=$cases" ]; then
        echo "FAILED $label: $cases cases, last line '$(tail -n 1 "$out")'"
        return 1
    fi
}

# complete LABEL PROGRAM: fails unless each type has enough sequences, each with
# its own seed and 50 to 200 operations.
complete() {
    awk -v label="$1" -v types="$types" -v least="$min_sequences" '
        $1 != "CASE" { next }
        {
            count[$2]++
            ops = $5
            named = sub(/^ops=/, "", ops)
            ops += 0
            if (NF != 6 || !named || ops < 50 || ops > 200 || seen[$4]++) {
                print "FAILED " label ": bad line: " $0; bad = 1
            }
        }
        END {
            n = split(types, name, " ")
            for (i = 1; i <= n; i++) {
                if (count[name[i]] < least) {
                    print "LOST " label ": " name[i] " has " count[name[i]] + 0 \
                        " sequences, fewer than " least
                    bad = 1
                }
                delete count[name[i]]
            }
            for (type in count) {
                print "FAILED " label ": unknown type " type; bad = 1
            }
            exit bad
        }' "$2.txt"
}

# compare MACHINE BACKEND HOST_PROGRAM PROGRAM: prints what differs.
compare() {
    local label="$1 $2"
    ended "host $2" "$3" "$2" || return 1
    complete "host $2" "$3" || return 1
    ended "$label" "$4" "$2" || return 1
    awk -v label="$label" '
        $1 != "CASE" { next }
        { key = $2 " " $3; value = $4 " " $5 " " $6 }
        NR == FNR {
            if (key in host) { print "TWICE host: " key; bad = 1 }
            host[key] = value; order[++n] = key; next
        }
        key in target { print "TWICE " label ": " key; bad = 1 }
        { target[key] = value }
        !(key in host) { print "EXTRA " label ": " key; bad = 1 }
        END {
            for (i = 1; i <= n; i++) {
                key = order[i]
                if (!(key in target)) {
                    print "MISSING " label ": " key; bad = 1
                } else if (target[key] != host[key]) {
                    print "DIFF " label ": " key ": " target[key] ", host " host[key]
                    bad = 1
                } else equal++
            }
            print (bad ? "FAILED " : "MATCH ") label ": " equal + 0 " of " n " sequences equal"
            exit bad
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

# one_backends BACKEND: one_backend for the host program and both images.
one_backends() {
    local triple
    for triple in "${triples[@]}"; do
        one_backend "$1" --target "$triple" --features "$1" || return 1
    done
}

check() {
    local backend machine status=0 failed=""
    for backend in "${backends[@]}"; do
        if one_backends "$backend" && build "$results/$backend" "$backend"; then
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
            compare "$machine" "$backend" "$results/$backend-host" \
                "$results/$backend-$machine" || status=1
        done
    done
    return "$status"
}

# expect WHAT WANTED STATUS OUTPUT: a fault must fail with its own message.
expect() {
    if [ "$3" -ne 0 ] && grep -q "$2" "$4"; then
        echo "ok   $1: $(grep -m 1 "$2" "$4")"
    else
        echo "FAIL $1: status $3, output:"
        sed 's/^/    /' "$4"
        return 1
    fi
}

self_test() {
    local backend=${backends[0]} other=fixed-point machine fault name host want seconds code status=0
    local faults=(value missing type panic hang backend)
    [ "$backend" != "$other" ] || other=libm-math
    build "$results/none" "$backend" || return 1
    start_runs "$results/none" "$limit" host "${machines[@]}"
    for fault in "${faults[@]}"; do
        if [ "$fault" = backend ]; then
            build "$results/backend" "$other" || return 1
        else
            build "$results/$fault" "$backend fault-$fault" || return 1
        fi
        seconds=$limit
        # The run ends within seconds, except for the endless loop.
        [ "$fault" != hang ] || seconds=20
        start_runs "$results/$fault" "$seconds" "${machines[@]}"
        # Only here the host program is needed too.
        [ "$fault" != type ] || start_runs "$results/$fault" "$seconds" host
    done
    wait

    # The last build left programs behind. A failed one must not use them.
    code=0
    build "$results/stale" no-such-backend 2>"$results/stale.verdict" || code=$?
    if [ "$code" -ne 0 ] && ! compgen -G "$results/stale-*" >/dev/null &&
        ! compgen -G "target/build/*/release/sweep-ops" >/dev/null; then
        echo "ok   failed build: leaves no program to run"
    else
        echo "FAIL failed build: status $code, or an old program is still there"
        status=1
    fi

    for machine in "${machines[@]}"; do
        if compare "$machine" "$backend" "$results/none-host" "$results/none-$machine" \
            >"$results/none-$machine.verdict"; then
            echo "ok   $machine no fault: $(tail -n 1 "$results/none-$machine.verdict")"
        else
            echo "FAIL $machine no fault:"
            sed 's/^/    /' "$results/none-$machine.verdict"
            status=1
        fi
        for fault in "${faults[@]}"; do
            name=$results/$fault-$machine
            host=$results/none-host
            case $fault in
                value) want="^DIFF $machine $backend: viewport 7: " ;;
                missing) want="^MISSING $machine $backend: viewport 7$" ;;
                type) want="^MISSING $machine $backend: manager 0$" ;;
                panic) want="^PANIC $machine $backend: panicked at .*src/lib.rs" ;;
                hang) want="^TIMEOUT $machine $backend: last line 'CASE viewport 7 " ;;
                backend) want="^FAILED $machine $backend: wrong backend: " ;;
            esac
            code=0
            compare "$machine" "$backend" "$host" "$name" >"$name.verdict" || code=$?
            expect "$machine $fault" "$want" "$code" "$name.verdict" || status=1
        done
        # Equal programs that have both lost the type.
        name=$results/type-$machine
        code=0
        compare "$machine" "$backend" "$results/type-host" "$name" >"$name.both" || code=$?
        want="^LOST host $backend: manager has 0 sequences"
        expect "$machine type, also lost on the host" "$want" "$code" "$name.both" || status=1
    done
    return "$status"
}

trace() {
    local backend=${backends[0]} machine line status=0
    export SWEEP_TRACE=$traced
    build "$results/trace" "$backend" || return 1
    start_runs "$results/trace" "$limit" host "${machines[@]}"
    wait
    ended "host $backend" "$results/trace-host" "$backend" || return 1
    for machine in "${machines[@]}"; do
        ended "$machine $backend" "$results/trace-$machine" "$backend" || return 1
        cmp -s "$results/trace-host.txt" "$results/trace-$machine.txt" && continue
        status=1
        line=$(diff --unchanged-line-format= --old-line-format='%dn
' --new-line-format= "$results/trace-host.txt" "$results/trace-$machine.txt" | head -n 1 || true)
        echo "== $machine differs from the host in line ${line:-?}, after these operations:"
        head -n "${line:-1}" "$results/trace-host.txt" | grep -E '^(CASE|OP) '
        echo "host:       $(sed -n "${line:-1}p" "$results/trace-host.txt")"
        echo "$machine: $(sed -n "${line:-1}p" "$results/trace-$machine.txt")"
    done
    if [ "$status" -eq 0 ]; then
        grep -E '^(BACKEND|CASE|OP|ops)' "$results/trace-host.txt"
        echo "== equal on the host, ${machines[*]}; every value: $results/trace-host.txt"
    fi
    return "$status"
}

began=$SECONDS
status=0
case $mode in
    trace) trace || status=1 ;;
    self-test) self_test || status=1 ;;
    compare) check || status=1 ;;
esac
if [ "$mode" != trace ]; then
    [ "$status" -eq 0 ] && verdict=passed || verdict=FAILED
    echo "== $verdict in $((SECONDS - began)) s (outputs: $results)"
fi
exit "$status"
