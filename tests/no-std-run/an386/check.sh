#!/usr/bin/env bash
# Runs chart-bench's line, bar and pie commands on an emulated Cortex-M4 with
# FPU (QEMU mps2-an386, thumbv7em-none-eabihf, release) with each of the five
# maths backends, and compares every RUN line with chart-bench's host example
# 'reference' built from the same commit and backend. Nothing is stored.
#
#   tests/no-std-run/an386/check.sh             all five backends
#   tests/no-std-run/an386/check.sh <backend>…  only these
#   tests/no-std-run/an386/check.sh selftest    show that failures are noticed
#
# Prints MATCH or DIFF for each RUN line (the whole line is compared). Exit 0:
# all match; 1: a difference, a missing line, fewer RUN lines than expected, a
# draw that failed on both sides, a fault, a panic, a timeout or a failed
# build; 2: the check could not be set up.
#
# Needs: qemu-system-arm, the Rust target thumbv7em-none-eabihf and
# llvm-objdump (rustup component add llvm-tools), or arm-none-eabi-objdump.
#
# Environment: QEMU_TIMEOUT (seconds per run, 60), BUILD_TIMEOUT (per cargo
# build, 900), JOBS (backends at once; default from cores and free memory),
# AN386_TARGET_DIR (build directory, ./target). CARGO_BUILD_TARGET, RUSTFLAGS,
# CARGO_ENCODED_RUSTFLAGS and CDPATH are ignored.
set -euo pipefail

# Each of these would change what is built, where it is put, or which tree
# `cd` finds. Unset before the first `cd`.
unset CARGO_BUILD_TARGET RUSTFLAGS CARGO_ENCODED_RUSTFLAGS CDPATH

here=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
root=$(cd "$here/../../.." && pwd)
bench="$root/hardware/chart-bench"
target_dir=${AN386_TARGET_DIR:-$here/target}
# Builds run from other directories, so a relative one must be made absolute.
[[ $target_dir == /* ]] || target_dir="$PWD/$target_dir"
qemu_timeout=${QEMU_TIMEOUT:-60}
build_timeout=${BUILD_TIMEOUT:-900}
triple=thumbv7em-none-eabihf
# RUN lines of the image's command list today. Commands deleted from that list
# are lost on both sides, so only this number notices. A lower limit: raise it
# when commands are added.
min_runs=33
all_backends=(floating-point libm-math fixed-point cordic-math integer-math)

die() {
    echo "check.sh: $*" >&2
    exit 2
}

for tool in cargo qemu-system-arm timeout; do
    command -v "$tool" >/dev/null || die "$tool not found"
done

# The host reference is built for this triple, whatever a Cargo configuration's
# build.target says.
host_triple=$(cd "$here" && rustc -vV | sed -n 's/^host: //p')
[ -n "$host_triple" ] || die "rustc -vV names no host"

find_objdump() {
    local sysroot
    sysroot=$(cd "$here" && rustc --print sysroot)
    if [ -x "$sysroot/lib/rustlib/$host_triple/bin/llvm-objdump" ]; then
        echo "$sysroot/lib/rustlib/$host_triple/bin/llvm-objdump"
    else
        command -v llvm-objdump || command -v arm-none-eabi-objdump
    fi
}
objdump=$(find_objdump) ||
    die "no llvm-objdump (rustup component add llvm-tools) or arm-none-eabi-objdump"

# Host and image must build the library's dependencies in the same versions:
# every package chart-bench's lock file names must be in ours.
locked() {
    awk -F'"' '/^name = /{n=$2} /^version = /{if (n != "") print n, $2; n=""}' "$1" | sort
}
other=$(comm -23 <(locked "$bench/Cargo.lock") <(locked "$here/Cargo.lock"))
[ -z "$other" ] || die "Cargo.lock does not have chart-bench's versions of: ${other//$'\n'/, }"

# Cargo jobs per build; set once the number of parallel backends is known.
cargo_jobs=$(nproc)

# build_image <dir> <features>: prints the path of the ELF.
build_image() {
    local elf="$1/$triple/release/qemu-an386-check"
    # Removed first, so an image left by an earlier build cannot be run when
    # this build puts its result elsewhere.
    rm -f "$elf" || return 1
    (cd "$here" && timeout "$build_timeout" cargo build -q --locked --release \
        -j "$cargo_jobs" --target "$triple" --target-dir "$1" \
        --no-default-features --features "$2") >&2 || return 1
    [ -f "$elf" ] || {
        echo "check.sh: the image build left no $elf" >&2
        return 1
    }
    echo "$elf"
}

# build_host <dir> <backend>: prints the path of chart-bench's reference. Built
# from $here like the image, so the caller's directory and its Cargo
# configuration play no part.
build_host() {
    local host="$1/$host_triple/debug/examples/reference"
    rm -f "$host" || return 1
    (cd "$here" && timeout "$build_timeout" cargo build -q --locked \
        -j "$cargo_jobs" --manifest-path "$bench/Cargo.toml" \
        --target "$host_triple" --target-dir "$1" \
        --no-default-features --features "$2" --example reference) >&2 || return 1
    [ -f "$host" ] || {
        echo "check.sh: the host build left no $host" >&2
        return 1
    }
    echo "$host"
}

# Prints how many FPU instructions of the image do arithmetic, comparison or
# conversion on f32 values, and the first of each of a few kinds.
fpu_evidence() {
    local asm n op
    asm=$("$objdump" -d "$1") || return 1
    n=$(grep -cE '[[:space:]]v(add|sub|mul|nmul|div|sqrt|cmpe?|cvt[a-z]?|mla|mls|fma|fms|abs|neg)(\.[a-z0-9]+)*\.f32' <<<"$asm") || true
    echo "FPU instructions with f32 operands in the image: $n"
    for op in vadd vsub vmul vdiv vsqrt vcmp vcvt vfma vfms vmla; do
        grep -m1 -E "[[:space:]]${op}[a-z]?(\.[a-z0-9]+)*\.f32" <<<"$asm" || true
    done
    [ "$n" -gt 0 ]
}

# check_fpu <qemu output>: CPACR grants CP10 and CP11, MVFR0 reports an FPU,
# and a floating-point instruction had run by the end.
check_fpu() {
    local first last cpacr mvfr0
    first=$(grep -m1 '^FPU ' <<<"$1") || return 1
    last=$(grep '^FPU ' <<<"$1" | tail -n1)
    cpacr=$(sed -n 's/.*cpacr=\([0-9a-f]\{8\}\).*/\1/p' <<<"$first")
    mvfr0=$(sed -n 's/.*mvfr0=\([0-9a-f]\{8\}\).*/\1/p' <<<"$first")
    [ -n "$cpacr" ] && [ -n "$mvfr0" ] &&
        [ $((16#$cpacr >> 20 & 15)) -eq 15 ] && [ $((16#$mvfr0)) -ne 0 ] &&
        [[ $last == *" fpca=1" ]]
}

# run_backend <backend> <build subdirectory> [extra image feature]
run_backend() {
    local backend=$1 sub=$2 extra=${3:-} elf host qemu_out rc=0 status=0

    elf=$(build_image "$target_dir/$sub" "$backend${extra:+,$extra}") || {
        echo "FAIL $backend: image build failed or timed out"
        return 1
    }
    host=$(build_host "$target_dir/host-$backend" "$backend") || {
        echo "FAIL $backend: host reference build failed or timed out"
        return 1
    }

    fpu_evidence "$elf" || {
        echo "FAIL $backend: no FPU instructions in the image"
        status=1
    }

    qemu_out=$(timeout "$qemu_timeout" qemu-system-arm -machine mps2-an386 \
        -nographic -semihosting-config enable=on,target=native -kernel "$elf" \
        </dev/null 2>&1) || rc=$?
    # A failed run is still compared, to show which lines are missing.
    if [ "$rc" -eq 124 ]; then
        echo "FAIL $backend: QEMU timed out after ${qemu_timeout}s"
        status=1
    elif [ "$rc" -ne 0 ]; then
        echo "FAIL $backend: QEMU exit $rc"
        status=1
    fi
    grep -E '^(PANIC|HARDFAULT|NO STDOUT|qemu)' <<<"$qemu_out" || true
    grep -E '^(READY|FPU) ' <<<"$qemu_out" || true

    # A run that did not end cleanly has no closing FPU line to judge.
    if [ "$rc" -eq 0 ] && ! check_fpu "$qemu_out"; then
        echo "FAIL $backend: the emulated FPU is off or was not seen in use"
        status=1
    fi

    local commands=() cmd
    mapfile -t commands < <(sed -n 's/^CMD //p' <<<"$qemu_out")
    if ! grep -qx "DONE commands=${#commands[@]}" <<<"$qemu_out"; then
        echo "FAIL $backend: no DONE line for ${#commands[@]} commands, the image did not finish"
        status=1
    fi
    if [ "${#commands[@]}" -eq 0 ]; then
        echo "FAIL $backend: no CMD lines"
        return 1
    fi

    # Compare command by command, so a missing line does not shift the rest.
    local i host_out host_runs qemu_runs j count matched=0 differed=0 failed=0
    for i in "${!commands[@]}"; do
        cmd=${commands[i]}
        # The command is passed as separate words; the reference joins them.
        # shellcheck disable=SC2086
        host_out=$(timeout "$qemu_timeout" "$host" frdm-mcxa153 $cmd) || {
            echo "FAIL $backend: host reference failed on '$cmd'"
            status=1
            continue
        }
        if [ "$i" -eq 0 ] &&
            [ "$(grep '^READY ' <<<"$qemu_out")" != "$(grep '^READY ' <<<"$host_out")" ]; then
            echo "FAIL $backend: READY lines differ, host: $(grep '^READY ' <<<"$host_out")"
            status=1
        fi
        if grep -q '^ERR ' <<<"$host_out"; then
            echo "FAIL $backend: '$cmd' is refused: $(grep '^ERR ' <<<"$host_out")"
            status=1
        fi
        # The RUN lines of the (i+1)th CMD block of the image's output.
        mapfile -t qemu_runs < <(awk -v want=$((i + 1)) \
            '/^CMD /{n++; next} /^(FPU|DONE) /{n=0} n == want && /^RUN /' <<<"$qemu_out")
        mapfile -t host_runs < <(grep '^RUN ' <<<"$host_out" || true)
        count=${#host_runs[@]}
        [ "${#qemu_runs[@]}" -le "$count" ] || count=${#qemu_runs[@]}
        for ((j = 0; j < count; j++)); do
            if [ "${qemu_runs[j]:-}" = "${host_runs[j]:-}" ] &&
                [[ " ${qemu_runs[j]} " != *" ok=1 "* ]]; then
                echo "FAIL $backend: the draw failed on both sides: ${qemu_runs[j]}"
                failed=$((failed + 1))
                status=1
            elif [ "${qemu_runs[j]:-}" = "${host_runs[j]:-}" ]; then
                echo "MATCH $backend ${qemu_runs[j]}"
                matched=$((matched + 1))
            else
                echo "DIFF $backend '$cmd'"
                echo "     qemu: ${qemu_runs[j]:-<missing line>}"
                echo "     host: ${host_runs[j]:-<missing line>}"
                differed=$((differed + 1))
                status=1
            fi
        done
    done
    local compared=$((matched + differed + failed))
    if [ "$compared" -lt "$min_runs" ]; then
        echo "FAIL $backend: $compared RUN lines compared, at least $min_runs expected"
        status=1
    fi
    echo "== $backend: $matched MATCH, $differed DIFF, $failed failed draws, ${#commands[@]} commands"
    return "$status"
}

# Each case builds one deliberately broken image and expects exit 1 and the
# message that names the failure. selftest.sh then breaks copies of the tree
# and of the environment and runs this script on them.
selftest() {
    local feature want out rc status=0 normal_timeout=$qemu_timeout
    while IFS='|' read -r feature want; do
        qemu_timeout=$normal_timeout
        [ "$feature" != selftest-hang ] || qemu_timeout=10
        rc=0
        out=$(run_backend floating-point selftest "$feature" 2>&1) || rc=$?
        echo "== $feature: exit $rc"
        grep -E -m7 '^(FAIL|PANIC|HARDFAULT|DIFF |     (qemu|host): |== )' <<<"$out" || true
        if [ "$rc" -eq 1 ] && grep -qE "$want" <<<"$out"; then
            echo "SELFTEST PASS $feature"
        else
            echo "SELFTEST FAIL $feature: expected exit 1 and /$want/"
            status=1
        fi
    done <<'CASES'
selftest-panic|^PANIC
selftest-fault|^HARDFAULT
selftest-hang|QEMU timed out
selftest-change|^     qemu: .* ok=0
selftest-missing|^     qemu: <missing line>
CASES
    AN386_TARGET_DIR="$target_dir" bash "$here/selftest.sh" || status=1
    return "$status"
}

if [ "${1:-}" = selftest ]; then
    [ $# -eq 1 ] || die "selftest takes no other arguments"
    selftest && exit 0
    exit 1
fi

backends=("$@")
[ $# -gt 0 ] || backends=("${all_backends[@]}")
for b in "${backends[@]}"; do
    [[ " ${all_backends[*]} " == *" $b "* ]] || die "unknown backend '$b' (${all_backends[*]})"
done

# Backends at once: one per core, and 1.5 GB of available memory each.
cores=$(nproc)
mem_kb=$(awk '/^MemAvailable:/{print $2}' /proc/meminfo 2>/dev/null || true)
jobs=${JOBS:-$((${mem_kb:-0} / 1572864))}
[ "$jobs" -le "$cores" ] || jobs=$cores
[ "$jobs" -le "${#backends[@]}" ] || jobs=${#backends[@]}
[ "$jobs" -ge 1 ] || jobs=1
cargo_jobs=$((cores / jobs > 0 ? cores / jobs : 1))

logs="$target_dir/logs"
mkdir -p "$logs"
start=$SECONDS
echo "== ${#backends[@]} backends, $jobs at once, $cargo_jobs cargo jobs each"
for b in "${backends[@]}"; do
    # Emptied first, so a status left by an earlier run cannot count.
    : >"$logs/$b.status"
    while [ "$(jobs -rp | wc -l)" -ge "$jobs" ]; do
        wait -n || true
    done
    (
        rc=0
        run_backend "$b" "image-$b" >"$logs/$b.log" 2>&1 || rc=$?
        echo "$rc" >"$logs/$b.status"
    ) &
done
wait

status=0
for b in "${backends[@]}"; do
    echo "== $b (mps2-an386, $triple)"
    cat "$logs/$b.log"
    [ "$(cat "$logs/$b.status")" = 0 ] || status=1
done
if [ "$status" -eq 0 ]; then
    echo "== all backends match ($((SECONDS - start))s)"
else
    echo "== differences or failures found ($((SECONDS - start))s)" >&2
fi
exit "$status"
