#!/usr/bin/env bash
# Runs the seeded sweep on the host and on two emulated processors and compares
# every line, for all five maths backends. See README.md.
#
#   check.sh [option...] [backend...]     compare (default: all five backends)
#   check.sh --self-test                  prove that the check finds faults
#
#   --fault KIND   build in a deliberate fault, so that the check must fail:
#                  sum, missing, panic or hang in the emulated images, backend
#                  for images with another maths backend, or lost for a family
#                  that the host and the images all drop
#   --timeout N    seconds for one run of the program (default: 60)
#
# Environment: QEMU_RISCV32 (path of qemu-system-riscv32), CARGO_TARGET_DIR
# (default: target/ here). Every check removes build/ in that directory first,
# so it compiles everything again and no old program can count.
#
# Exit status: 0 every line matches; 1 a difference, a missing case or family, a
# wrong backend, a panic, a timeout or a failed build or run; 2 the check cannot
# run.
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
# thumbv6m is Cortex-M0 code; the machine's processor is a Cortex-M3.
declare -A triples=(
    [mps2-an385]=thumbv6m-none-eabi
    [riscv32-virt]=riscv32imac-unknown-none-elf
)
machines=(mps2-an385 riscv32-virt)
# The cases of each family. A family or case that is lost on both sides does not
# show in the comparison, so this list is separate from the one in src/lib.rs.
families="palette=48 interpolate=96 hex=64 contrast=128 theme=80 time_manual=96
    time_monotonic=96 frame_timer=64 animated_frame=48 series_static=64
    series_window=64 series_ring=64 fluent_line=96 fluent_bar=80 text=112"

usage() {
    sed -n '2,/^set /{/^#/s/^# \{0,1\}//p}' check.sh
}

die() {
    echo "check.sh: $*" >&2
    exit 2
}

self_test=0
fault=""
limit=60
backends=()
while [ $# -gt 0 ]; do
    case $1 in
        --self-test) self_test=1 ;;
        --fault | --timeout)
            [ $# -ge 2 ] || die "$1 needs a value"
            case $1 in
                --fault) fault=$2 ;;
                --timeout) limit=$2 ;;
            esac
            shift
            ;;
        -h | --help)
            usage
            exit 0
            ;;
        *)
            [ -n "${types[$1]:-}" ] || die "unknown option or backend: $1"
            # Twice the same one would share a directory.
            [[ " ${backends[*]} " == *" $1 "* ]] || backends+=("$1")
            ;;
    esac
    shift
done
[ "${#backends[@]}" -gt 0 ] || backends=("${all_backends[@]}")
case $fault in
    "" | sum | missing | lost | panic | hang | backend) ;;
    *) die "unknown fault: $fault" ;;
esac
[[ $limit =~ ^[1-9][0-9]*$ ]] || die "--timeout needs whole seconds"

target_root=$(realpath -m "${CARGO_TARGET_DIR:-target}")
unset CARGO_BUILD_TARGET CARGO_TARGET_DIR

now() { date +%s%3N; }
seconds() { printf '%d.%d s' $((($2 - $1) / 1000)) $((($2 - $1) % 1000 / 100)); }
begin=$(now)

# complete BACKEND HOST_OUTPUT: every family has all its cases and no other
# family is there, and at least half of a family's cases are useful: ok and, if
# the line has a lit count, lighting a pixel. compare() holds the targets to the
# host's lines.
complete() {
    awk -v label="$1" -v list="${families//$'\n'/ }" '
        /^(BACKEND|END) / { next }
        { n[$1]++; if ($3 == "ok" && $NF != "lit=0") good[$1]++ }
        END {
            count = split(list, wanted, " ")
            for (i = 1; i <= count; i++) {
                split(wanted[i], want, "=")
                name = want[1]
                known[name] = 1
                if (n[name] + 0 != want[2] + 0) {
                    print "FAILED host " label ": " n[name] + 0 " cases of " name ", not " want[2]; bad = 1
                } else if (2 * good[name] < n[name]) {
                    print "FAILED host " label ": only " good[name] + 0 " useful cases of " n[name] " of " name; bad = 1
                }
            }
            for (name in n) if (!(name in known)) {
                print "FAILED host " label ": unlisted family " name; bad = 1
            }
            exit bad
        }' "$2"
}

# --------------------------------------------------------------- self-test

# Runs this script with each fault and expects status 1 and, for both machines,
# the message that belongs to the fault.
if [ "$self_test" -eq 1 ]; then
    backend=integer-math
    dir=$target_root/self-test
    mkdir -p "$dir"
    failed=0
    for kind in none sum missing lost backend panic hang; do
        options=(--fault "$kind")
        want_status=1
        case $kind in
            none)
                options=()
                want_status=0
                want="^MATCH MACHINE "
                ;;
            sum) want="^DIFF MACHINE $backend: theme 007 " ;;
            missing) want="^MISSING MACHINE $backend: theme 007$" ;;
            # Both machines still match the host: only the list of families
            # can notice it.
            lost) want="^FAILED host $backend: 0 cases of theme, not 80$|^MATCH MACHINE " ;;
            backend) want="^FAILED MACHINE $backend: wrong backend: " ;;
            panic) want="^FAILED MACHINE $backend: .* in 'theme 007 PANIC panicked at src/lib.rs" ;;
            hang)
                want="^TIMEOUT MACHINE $backend: .* in 'theme 007 '"
                options+=(--timeout 10)
                ;;
        esac
        status=0
        CARGO_TARGET_DIR=$target_root bash check.sh "${options[@]}" "$backend" \
            >"$dir/$kind.txt" 2>&1 || status=$?
        verdict=ok
        [ "$status" -eq "$want_status" ] || verdict=FAIL
        for machine in "${machines[@]}"; do
            grep -qE "${want//MACHINE/$machine}" "$dir/$kind.txt" || verdict=FAIL
        done
        if [ "$kind" = lost ]; then
            grep -qE "${want%%|*}" "$dir/$kind.txt" || verdict=FAIL
        fi
        echo "$verdict   fault=$kind: exit status $status"
        if [ "$verdict" = ok ]; then
            grep -E "${want//MACHINE/[a-z0-9-]+}" "$dir/$kind.txt" | sed 's/^/       /'
        else
            sed 's/^/     | /' "$dir/$kind.txt"
            failed=1
        fi
    done
    if [ "$failed" -eq 0 ]; then
        echo "== the check finds every fault; $(seconds "$begin" "$(now)")"
    else
        echo "== SELF-TEST FAILED after $(seconds "$begin" "$(now)")"
    fi
    exit "$failed"
fi

# -------------------------------------------------------------------- QEMU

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
    local deps=${CONNECTED_DEPS_DIR:-$target_root} root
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

# ------------------------------------------------------------- one backend

host_triple=$(rustc -vV | sed -n 's/^host: //p')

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

# build BACKEND DIR: the host program and both images, copied to DIR. One cargo
# call builds all three side by side. The backends share a cargo directory and
# are built one after the other: that is faster than building the dependencies
# once per backend.
build() {
    local backend=$1 dir=$2 machine triple other=libm-math images=()
    local args=(--quiet --locked --release --no-default-features --target-dir "$build_dir")
    for machine in "${machines[@]}"; do
        images+=(--target "${triples[$machine]}")
    done
    for triple in "$host_triple" "${triples[@]}"; do
        one_backend "$backend" --target "$triple" --no-default-features --features "$backend" || return 1
    done
    # So that a build that writes nothing cannot leave the last backend's.
    for triple in "$host_triple" "${triples[@]}"; do
        rm -f "$build_dir/$triple/release/sweep-style"
    done
    case $fault in
        "" | lost)
            cargo build "${args[@]}" --features "$backend${fault:+,fault-$fault}" \
                --target "$host_triple" "${images[@]}"
            ;;
        backend)
            [ "$backend" != "$other" ] || other=integer-math
            cargo build "${args[@]}" --features "$backend" --target "$host_triple" &&
                cargo build "${args[@]}" --features "$other" "${images[@]}"
            ;;
        *)
            cargo build "${args[@]}" --features "$backend" --target "$host_triple" &&
                cargo build "${args[@]}" --features "$backend,fault-$fault" "${images[@]}"
            ;;
    esac || return 1
    for machine in host "${machines[@]}"; do
        triple=${triples[$machine]:-$host_triple}
        cp "$build_dir/$triple/release/sweep-style" "$dir/$machine" || return 1
    done
}

# run MACHINE DIR: runs the program with the time limit; the output goes to
# DIR/MACHINE.txt and the exit status to DIR/MACHINE.status.
run() {
    local machine=$1 dir=$2 status=0 command
    local program=$dir/$machine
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
    timeout --kill-after=5 "$limit" "${command[@]}" \
        >"$dir/$machine.txt" 2>"$dir/$machine.stderr" </dev/null || status=$?
    echo "$status" >"$dir/$machine.status"
}

# finished MACHINE BACKEND DIR: fails unless the run ended well, with the right
# backend and as many lines as its last line says.
finished() {
    local label="$1 $2" output=$3/$1.txt status last cases
    status=$(cat "$3/$1.status")
    if [ "$status" -eq 124 ] || [ "$status" -eq 137 ]; then
        echo "TIMEOUT $label: stopped after $limit s in '$(tail -n 1 "$output")'"
        return 1
    elif [ "$status" -ne 0 ]; then
        # The case is on the line before PANIC, the message on the one after.
        last=$(grep -B 1 -A 1 '^PANIC ' "$output" | tr -s '\n ' ' ' || true)
        echo "FAILED $label: exit status $status in '${last:-$(tail -n 1 "$output")}'"
        sed 's/^/    /' "$3/$1.stderr"
        return 1
    elif [ "$(head -n 1 "$output")" != "BACKEND ${types[$2]}" ]; then
        echo "FAILED $label: wrong backend: $(head -n 1 "$output")"
        return 1
    fi
    cases=$(grep -cE '^[a-z0-9_]+ [0-9]{3} (ok|err) sum=[0-9a-f]{8} lit=(-|[0-9]+)$' "$output" || true)
    if [ "$(tail -n 1 "$output")" != "END cases=$cases" ]; then
        echo "FAILED $label: $cases complete lines, but the last line is '$(tail -n 1 "$output")'"
        return 1
    fi
}

# compare MACHINE BACKEND DIR: every host line must be in the machine's output,
# and nothing else. Lines belong together by name and case number.
compare() {
    finished "$1" "$2" "$3" || return 1
    awk -v label="$1 $2" '
        /^(BACKEND|END) / { next }
        { key = $1 " " $2 }
        FNR == NR {
            if (key in host) { print "FAILED " label ": two host lines for " key; bad = 1 }
            host[key] = $0; order[++n] = key; next
        }
        { target[key] = $0 }
        !(key in host) { print "EXTRA " label ": " $0; bad = 1 }
        END {
            for (i = 1; i <= n; i++) {
                key = order[i]
                if (!(key in target)) {
                    print "MISSING " label ": " key; bad = 1
                } else if (target[key] != host[key]) {
                    print "DIFF " label ": " target[key]
                    print "     host: " host[key]; bad = 1
                }
            }
            if (!bad) print "MATCH " label ": " n " cases"
            exit bad
        }' "$3/host.txt" "$3/$1.txt"
}

# run_and_compare BACKEND DIR: all three runs at once, then the comparison.
run_and_compare() {
    local backend=$1 dir=$2 machine status=0 start
    start=$(now)
    for machine in host "${machines[@]}"; do
        run "$machine" "$dir" &
    done
    wait
    echo "TIME $backend: runs $(seconds "$start" "$(now)")"
    finished host "$backend" "$dir" || return 1
    complete "$backend" "$dir/host.txt" || status=1
    for machine in "${machines[@]}"; do
        compare "$machine" "$backend" "$dir" || status=1
    done
    return "$status"
}

# -------------------------------------------------------------------- main

mkdir -p "$target_root"
# Two checks at once would overwrite each other's programs.
exec 9>"$target_root/check.lock"
flock 9

results=$target_root/results
# Nothing that an earlier check or another checkout compiled may count.
build_dir=$target_root/build
rm -rf "${build_dir:?}"
echo "== ${#backends[@]} backend(s)${fault:+, deliberate fault: $fault}"
for backend in "${backends[@]}"; do
    dir=$results/$backend
    # Nothing of an earlier run may count for this one.
    rm -rf "${results:?}/$backend"
    mkdir -p "$dir"
    start=$(now)
    if ! build "$backend" "$dir"; then
        echo "FAILED $backend: build" >"$dir/log"
        continue
    fi
    echo "TIME $backend: build $(seconds "$start" "$(now)")" >"$dir/log"
    # The runs go on while the next backend is built.
    (
        if run_and_compare "$backend" "$dir" >>"$dir/log" 2>&1; then
            touch "$dir/passed"
        fi
    ) 9>&- &
done
wait

status=0
for backend in "${backends[@]}"; do
    cat "$results/$backend/log"
    [ -e "$results/$backend/passed" ] || status=1
done
if [ "$status" -eq 0 ]; then
    echo "== passed in $(seconds "$begin" "$(now)")"
else
    echo "== FAILED after $(seconds "$begin" "$(now)") (outputs: $results/<backend>/*.txt)"
fi
exit "$status"
