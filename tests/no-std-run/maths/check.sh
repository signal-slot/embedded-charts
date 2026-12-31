#!/usr/bin/env bash
# Compares the result bits of embedded-charts' maths functions between the host
# and two emulated processors, for all five maths backends. See README.md.
#
#   check.sh [--dev] [--inputs] [backend...]
#                                         compare (default: all five backends)
#   check.sh [--dev] --detail FUNCTION/GROUP BACKEND
#                                         print single inputs, three columns
#   check.sh --self-test                  prove that the comparison can fail
#
# After a difference in a value the first differing inputs are printed as well;
# with --inputs also after a difference only in the bits of a NaN.
# --dev builds with the dev profile (overflow checks and debug assertions on).
#
# Environment: JOBS (backends at once), QEMU_TIMEOUT (seconds per run, 60),
# QEMU_RISCV32 (path of qemu-system-riscv32), CARGO_TARGET_DIR (default: target/
# here), CHECK_SCRIPT (--self-test: the script its scratch copy runs, default
# this one).
#
# Exit status: 0 no difference, 1 a value differs or a run failed, 2 cannot run,
# 3 only the bits of NaN results differ (sign or payload).
set -euo pipefail

# An exported CDPATH would make `cd` enter another checkout.
unset CDPATH
cd "$(dirname "${BASH_SOURCE[0]}")"
library=../../..

declare -A types=(
    [floating-point]=FloatingPointBackend
    [libm-math]=LibmBackend
    [fixed-point]=FixedPointBackend
    [integer-math]=IntegerBackend
    [cordic-math]=CordicBackend
)
all_backends=(floating-point libm-math fixed-point integer-math cordic-math)
# Result lines the host prints today: a group lost on both sides would compare
# equal. Lower limits, so raise them when functions or groups are added.
declare -A min_lines=(
    [floating-point]=181 [libm-math]=181 [cordic-math]=181
    [fixed-point]=164 [integer-math]=164
)
# Targets and their machines: thumbv6m code runs on an emulated Cortex-M3.
declare -A triples=(
    [mps2-an385]=thumbv6m-none-eabi
    [riscv32-virt]=riscv32imac-unknown-none-elf
)
machines=(mps2-an385 riscv32-virt)
faults=(result panic hang missing)

usage() {
    sed -n '2,/^set /{/^#/s/^# \{0,1\}//p}' "check.sh"
}

die() {
    echo "check.sh: $*" >&2
    exit 2
}

profile=release
mode=compare
inputs=0
detail=""
backends=()
while [ $# -gt 0 ]; do
    case $1 in
        --dev) profile=dev ;;
        --inputs) inputs=1 ;;
        --self-test) mode=self-test ;;
        --detail)
            mode=detail
            [ $# -ge 2 ] || die "--detail needs FUNCTION/GROUP"
            detail=$2
            shift
            ;;
        -h | --help)
            usage
            exit 0
            ;;
        *)
            [ -n "${types[$1]:-}" ] || die "unknown option or backend: $1"
            backends+=("$1")
            ;;
    esac
    shift
done
[ "${#backends[@]}" -gt 0 ] || backends=("${all_backends[@]}")
if [ "$mode" = detail ] && [ "${#backends[@]}" -ne 1 ]; then
    die "--detail needs one backend"
fi

qemu_timeout=${QEMU_TIMEOUT:-60}
[[ $qemu_timeout =~ ^[1-9][0-9]*$ ]] || die "QEMU_TIMEOUT must be whole seconds"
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
    die "no usable qemu-system-riscv32. Install it (Debian/Ubuntu: qemu-system-riscv," \
        "before 26.04 qemu-system-misc) or set QEMU_RISCV32; see README.md"
}
find_riscv

# Backends at once: one per core, and 1.5 GiB of free memory for each.
cores=$(nproc)
memory_jobs=$(awk '/^MemAvailable:/ { print int($2 / 1572864) }' /proc/meminfo)
jobs=${JOBS:-$((cores < memory_jobs ? cores : memory_jobs))}
[[ $jobs =~ ^[0-9]+$ ]] || die "JOBS must be a number"
[ "$jobs" -ge 1 ] || jobs=1
export CARGO_BUILD_JOBS=$(((cores + jobs - 1) / jobs))

target_root=${CARGO_TARGET_DIR:-$PWD/target}
unset CARGO_BUILD_TARGET
results=$target_root/results/$profile-$mode
rm -rf "$results"
mkdir -p "$results"

# build BACKEND MACHINE OUTPUT [FEATURE...]: builds the program and copies it.
# Each backend has a target directory, so that cargo's locks do not serialize.
build() {
    local backend=$1 machine=$2 output=$3
    shift 3
    local features="$backend $*" dir=$target_root/$backend sub=$profile
    local args=(--quiet --locked --profile "$profile" --features "$features")
    [ "$profile" != dev ] || sub=debug
    local program=$dir/$sub/maths-probe
    if [ "$machine" != host ]; then
        args+=(--target "${triples[$machine]}")
        program=$dir/${triples[$machine]}/$sub/maths-probe
    fi
    # Removed first: a build that puts its result elsewhere (renamed binary,
    # build.target in a Cargo configuration) must not leave an old one to copy.
    rm -f "$program" &&
        CARGO_TARGET_DIR=$dir cargo build "${args[@]}" &&
        cp "$program" "$output"
}

# run MACHINE PROGRAM OUTPUT TIMEOUT: runs it; the exit status goes to
# OUTPUT.status.
run() {
    local machine=$1 program=$2 output=$3 limit=$4 status=0
    local command
    case $machine in
        host) command=("$program") ;;
        mps2-an385)
            command=("$qemu_arm" -machine mps2-an385 -cpu cortex-m3 -display none
                -monitor none -serial none
                -semihosting-config "enable=on,target=native" -kernel "$program")
            ;;
        riscv32-virt)
            command=("${QEMU_RISCV[@]}" -machine virt -bios none -display none
                -monitor none -serial stdio -kernel "$program")
            ;;
    esac
    timeout --kill-after=5 "$limit" "${command[@]}" \
        >"$output" 2>"$output.stderr" </dev/null || status=$?
    echo "$status" >"$output.status"
}

# worst STATUS STATUS: 1 before 3 before 0.
worst() {
    if [ "$1" -eq 1 ] || [ "$2" -eq 1 ]; then
        echo 1
    else
        echo $(($1 > $2 ? $1 : $2))
    fi
}

# finished LABEL OUTPUT BACKEND: fails unless the run ended well and complete.
finished() {
    local label=$1 output=$2 backend=$3 status
    status=$(cat "$output.status")
    if [ "$status" -eq 124 ] || [ "$status" -eq 137 ]; then
        echo "TIMEOUT $label: stopped in '$(tail -n 1 "$output")'"
        return 1
    elif [ "$status" -ne 0 ]; then
        echo "FAILED $label: exit status $status, last output:"
        cat "$output" "$output.stderr" | tail -n 4 | sed 's/^/    /'
        return 1
    elif [ "$(head -n 1 "$output")" != "BACKEND ${types[$backend]}" ]; then
        echo "FAILED $label: wrong backend: $(head -n 1 "$output")"
        return 1
    elif ! tail -n 1 "$output" | grep -q '^END lines='; then
        echo "FAILED $label: no END line"
        return 1
    fi
}

# compare LABEL HOST_OUTPUT TARGET_OUTPUT BACKEND: prints what differs. Lines
# are matched by function and group, their first two words. Returns 0, 1 or 3 as
# this script does.
compare() {
    local label=$1 host=$2 target=$3 backend=$4
    finished "host $backend" "$host" "$backend" || return 1
    finished "$label" "$target" "$backend" || return 1
    awk -v label="$label" '
        { key = $1 " " $2 }
        NR == FNR { host[key] = $0; order[++n] = key; next }
        { target[key] = $0 }
        !(key in host) { print "EXTRA " label ": " $0; bad = 1 }
        END {
            for (i = 1; i <= n; i++) {
                key = order[i]
                if (key ~ /^(BACKEND|END) /) continue
                compared++
                if (!(key in target)) {
                    print "MISSING " label ": " key; bad = 1
                } else if (target[key] != host[key]) {
                    # The last field is the checksum that ignores NaN bits, and
                    # n= is the third.
                    split(target[key], t, " "); split(host[key], h, " ")
                    if (t[3] == h[3] && t[5] == h[5]) {
                        kind = "NANBITS "; nan_only++
                    } else {
                        kind = "DIFF "; bad = 1
                    }
                    print kind label ": " target[key]
                    print "     host: " host[key]
                }
            }
            if (!compared) { print "FAILED " label ": no lines"; bad = 1 }
            if (!bad && !nan_only) print "MATCH " label ": " compared " lines"
            else if (!bad) print "VALUES " label ": " compared " lines match in every value, " \
                nan_only " of them not in the bits of NaN"
            exit bad ? 1 : nan_only ? 3 : 0
        }' "$host" "$target"
}

# covered OUTPUT: every public function of Math and of the interpolation module
# has a line. The names come from the source, so a new function is noticed.
covered() {
    local name status=0
    while read -r name; do
        if ! grep -q "^$name " "$1"; then
            echo "MISSING $name: a public function without a line"
            status=1
        fi
    done < <(
        sed -n 's/^    pub fn \([a-z0-9_]*\).*/Math::\1/p' "$library/src/math/mod.rs" |
            grep -vx 'Math::backend' | sort -u
        sed -n 's/^    pub fn \([a-z0-9_]*\).*/interpolation::\1/p' \
            "$library/src/math/interpolation.rs" | sort -u
    )
    return "$status"
}

# shellcheck disable=SC2317 # called through check_backend
# enough OUTPUT BACKEND: the host printed at least today's number of results.
enough() {
    local lines
    lines=$(grep -cE '^[A-Za-z0-9_]+::[a-z0-9_]+ ' "$1") || true
    if [ "$lines" -lt "${min_lines[$2]}" ]; then
        echo "MISSING $2: $lines lines, at least ${min_lines[$2]} expected"
        return 1
    fi
}

# shellcheck disable=SC2317 # called through check_backend
# single_inputs BACKEND LOG: after a difference, runs the detail build and
# prints the first differing inputs of each function and group.
single_inputs() {
    local backend=$1 log=$2 machine dir=$results/$1
    build "$backend" host "$dir/host-detail" detail || return 1
    run host "$dir/host-detail" "$dir/host-detail.txt" "$qemu_timeout"
    for machine in "${machines[@]}"; do
        grep -qE "^(DIFF|NANBITS|FAILED|TIMEOUT) $machine " "$log" || continue
        build "$backend" "$machine" "$dir/$machine-detail" detail || return 1
        run "$machine" "$dir/$machine-detail" "$dir/$machine-detail.txt" "$qemu_timeout"
        echo "-- $machine $backend: single inputs (bits), first 3 per line"
        awk '
            NR == FNR { host[FNR] = $0; next }
            $0 != host[FNR] {
                key = $1 " " $2
                a = $0; b = host[FNR]
                sub(/.*->/, "", a); sub(/.*->/, "", b)
                kind = "NaN bits only"
                m = split(a, x, " "); k = split(b, y, " ")
                if (m != k) kind = "value"
                for (i = 1; i <= m; i++)
                    if (x[i] != y[i] && !(x[i] ~ /n$/ && y[i] ~ /n$/)) kind = "value"
                if (!(key in seen)) { seen[key] = 1; order[++n] = key }
                count[key, kind]++
                if (count[key, kind] <= 3)
                    text[key] = text[key] "    " kind ": " $0 "\n" \
                        "        host:" b "\n"
            }
            END {
                for (i = 1; i <= n; i++) {
                    key = order[i]
                    printf "  %s: %d value, %d NaN bits only\n%s", key, \
                        count[key, "value"], count[key, "NaN bits only"], text[key]
                }
            }' "$dir/host-detail.txt" "$dir/$machine-detail.txt"
    done
}

# shellcheck disable=SC2317 # called by name through in_parallel
# check_backend BACKEND: builds, runs and compares one backend.
check_backend() {
    local backend=$1 machine code status=0 dir=$results/$1
    mkdir -p "$dir"
    for machine in host "${machines[@]}"; do
        build "$backend" "$machine" "$dir/$machine" || {
            echo "FAILED $machine $backend: build"
            return 1
        }
        run "$machine" "$dir/$machine" "$dir/$machine.txt" "$qemu_timeout"
    done
    covered "$dir/host.txt" || status=1
    enough "$dir/host.txt" "$backend" || status=1
    for machine in "${machines[@]}"; do
        code=0
        compare "$machine $backend" "$dir/host.txt" "$dir/$machine.txt" "$backend" \
            >"$dir/verdict" || code=$?
        status=$(worst "$status" "$code")
        cat "$dir/verdict"
        cat "$dir/verdict" >>"$dir/verdicts"
    done
    if [ "$status" -eq 1 ] || { [ "$status" -eq 3 ] && [ "$inputs" -eq 1 ]; }; then
        single_inputs "$backend" "$dir/verdicts" || echo "FAILED $backend: detail build"
    fi
    return "$status"
}

# in_parallel FUNCTION ITEM...: runs FUNCTION for each item, $jobs at a time, and
# prints the outputs in order. Returns the worst status.
in_parallel() {
    local function=$1 item status=0
    shift
    for item in "$@"; do
        while [ "$(jobs -rp | wc -l)" -ge "$jobs" ]; do
            wait -n || true
        done
        (
            code=0
            "$function" "$item" >"$results/$item.log" 2>&1 || code=$?
            echo "$code" >"$results/$item.code"
        ) &
    done
    wait
    for item in "$@"; do
        cat "$results/$item.log"
        status=$(worst "$status" "$(cat "$results/$item.code" 2>/dev/null || echo 1)")
    done
    return "$status"
}

# scratch_copy DIR: a checkout with the library and this probe, to break.
scratch_copy() {
    local probe=$1/tests/no-std-run/maths
    mkdir -p "$probe"
    # The manifest names the examples and benches, so cargo wants them too.
    cp -R "$library"/{Cargo.toml,src,examples,benches} "$1/"
    cp -R Cargo.toml Cargo.lock build.rs src "$probe/"
    cp "${CHECK_SCRIPT:-check.sh}" "$probe/check.sh"
}

# expect NAME STATUSES PATTERN [VARIABLE=VALUE...]: runs the script of the scratch
# copy in $tree for one backend, by a relative path as a user would.
expect() {
    local name=$1 statuses=$2 want=$3 code=0 out=$results/scratch.log args=()
    shift 3
    [ "$profile" != dev ] || args=(--dev)
    (
        cd "$tree/tests/no-std-run" &&
            env -u CARGO_TARGET_DIR CONNECTED_DEPS_DIR="${CONNECTED_DEPS_DIR:-$PWD/target}" "$@" \
                bash maths/check.sh "${args[@]}" integer-math
    ) >"$out" 2>&1 || code=$?
    if [[ " $statuses " == *" $code "* ]] && grep -qE "$want" "$out"; then
        echo "ok   $name, status $code: $(grep -m 1 -E "$want" "$out")"
    else
        echo "FAIL $name: status $code, last output:"
        tail -n 8 "$out" | sed 's/^/    /'
        return 1
    fi
}

# Faults that the script once passed, each put into a copy of the checkout whose
# old programs are still there.
self_test_scratch() {
    local tree=$results/tree decoy=$results/decoy probe machine triple real shim
    local status=0
    probe=$tree/tests/no-std-run/maths
    scratch_copy "$tree"
    expect "copy without a fault" "0 3" "^(MATCH|VALUES) riscv32-virt " || return 1

    # A build that succeeds and leaves no new program for one target.
    real=$(command -v cargo)
    shim=$results/shim
    mkdir -p "$shim"
    for machine in "${machines[@]}"; do
        triple=${triples[$machine]}
        # shellcheck disable=SC2016 # the shim expands "$a", not this shell
        printf '#!/bin/sh\nfor a; do [ "$a" != %s ] || exit 0; done\nexec %q "$@"\n' \
            "$triple" "$real" >"$shim/cargo"
        chmod +x "$shim/cargo"
        expect "old $machine image" 1 "^FAILED $machine integer-math: build" \
            "PATH=$shim:$PATH" || status=1
    done

    cp "$probe/Cargo.toml" "$results/Cargo.toml.kept"
    sed -i '/^\[\[bin\]\]$/,/^$/s/^name = .*/name = "renamed"/' "$probe/Cargo.toml"
    expect "renamed binary" 1 "^FAILED host integer-math: build" || status=1
    cp "$results/Cargo.toml.kept" "$probe/Cargo.toml"

    mkdir -p "$probe/.cargo"
    printf '[build]\ntarget = "%s"\n' "$(rustc -vV | sed -n 's/^host: //p')" \
        >"$probe/.cargo/config.toml"
    expect "build.target in a configuration" 1 "^FAILED host integer-math: build" ||
        status=1
    rm -r "$probe/.cargo"

    # A group that neither the host nor a target prints.
    cp "$probe/src/report.rs" "$results/report.rs.kept"
    sed -i 's/if cfg!(feature = "fault-missing") && faulty {/if group == "ordinary" {/' \
        "$probe/src/report.rs"
    expect "group lost on both sides" 1 "^MISSING integer-math: [0-9]+ lines, at least " ||
        status=1
    cp "$results/report.rs.kept" "$probe/src/report.rs"

    # CDPATH leads to a good copy while the current one does not compile.
    scratch_copy "$decoy"
    echo 'compile_error!("broken tree");' >>"$probe/src/main.rs"
    expect "exported CDPATH" 1 "^FAILED host integer-math: build" \
        "CDPATH=$decoy/tests/no-std-run" || status=1
    return "$status"
}

# A fault built into the target program must give its own message; then the
# faults around it, see self_test_scratch.
self_test() {
    local backend=integer-math dir=$results machine fault out want limit status=0
    echo "== self-test with $backend"
    build "$backend" host "$dir/host"
    run host "$dir/host" "$dir/host.txt" "$qemu_timeout"
    for machine in "${machines[@]}"; do
        for fault in none "${faults[@]}"; do
            out=$dir/$machine-$fault
            limit=$qemu_timeout
            case $fault in
                none) want="^(MATCH|VALUES) " ;;
                result) want="^DIFF .*Math::sin ordinary " ;;
                panic) want="PANIC panicked at src/report.rs" ;;
                hang)
                    want="^TIMEOUT .*Math::sin ordinary "
                    limit=5
                    ;;
                missing) want="^MISSING .*Math::sin ordinary" ;;
            esac
            if [ "$fault" = none ]; then
                build "$backend" "$machine" "$out"
            else
                build "$backend" "$machine" "$out" "fault-$fault"
            fi || {
                echo "FAIL $machine fault=$fault: build"
                status=1
                continue
            }
            run "$machine" "$out" "$out.txt" "$limit"
            local code=0 failed=0 should_fail=1
            [ "$fault" != none ] || should_fail=0
            compare "$machine $backend" "$dir/host.txt" "$out.txt" "$backend" \
                >"$out.verdict" || code=$?
            # Without a fault the values match (0, or 3 for the bits of NaN).
            [ "$code" -ne 1 ] || failed=1
            if [ "$failed" -eq "$should_fail" ] && grep -qE "$want" "$out.verdict"; then
                echo "ok   $machine fault=$fault, status $code: $(grep -m 1 -E "$want" "$out.verdict")"
            else
                echo "FAIL $machine fault=$fault: status $code, output:"
                sed 's/^/    /' "$out.verdict"
                status=1
            fi
        done
    done
    # A host output without one function: the coverage check must notice it.
    grep -v '^Math::tan ' "$dir/host.txt" >"$dir/uncovered.txt"
    if covered "$dir/host.txt" && ! covered "$dir/uncovered.txt" >"$dir/uncovered.verdict"; then
        echo "ok   coverage: $(cat "$dir/uncovered.verdict")"
    else
        echo "FAIL coverage: a removed function was not noticed"
        status=1
    fi
    self_test_scratch || status=1
    return "$status"
}

print_detail() {
    local backend=${backends[0]} machine dir=$results
    for machine in host "${machines[@]}"; do
        build "$backend" "$machine" "$dir/$machine" detail
        run "$machine" "$dir/$machine" "$dir/$machine.txt" "$qemu_timeout"
        grep "^${detail%/*} ${detail##*/} " "$dir/$machine.txt" | sed 's/.*->//' >"$dir/$machine.column" || true
        finished "$machine $backend" "$dir/$machine.txt" "$backend" || true
    done
    [ -s "$dir/host.column" ] || die "no results for $detail"
    echo "# ${detail%/*} ${detail##*/}: input -> host | mps2-an385 | riscv32-virt"
    paste -d '|' <(grep "^${detail%/*} ${detail##*/} " "$dir/host.txt") \
        "$dir/mps2-an385.column" "$dir/riscv32-virt.column"
}

start=$SECONDS
status=0
case $mode in
    detail) print_detail ;;
    self-test) self_test || status=1 ;;
    compare)
        echo "== ${#backends[@]} backends, $jobs at once, $profile profile"
        in_parallel check_backend "${backends[@]}" || status=$?
        ;;
esac
if [ "$mode" != detail ]; then
    if [ "$status" -eq 3 ]; then
        echo "== every value matches, NaN bits differ; $((SECONDS - start)) s (outputs: $results)"
    elif [ "$status" -eq 0 ]; then
        echo "== passed in $((SECONDS - start)) s"
    else
        echo "== FAILED after $((SECONDS - start)) s (outputs: $results)"
    fi
fi
exit "$status"
