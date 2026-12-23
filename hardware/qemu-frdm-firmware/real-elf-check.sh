#!/usr/bin/env bash
# Runs the real FRDM-MCXA153 firmware ELF, the image that gets flashed, on an
# emulated Cortex-M33 (QEMU mps2-an505, FPU and DSP off) and talks to it over
# its own RTT buffers (real-elf-client.py). It compares fnv and lit of every
# kernel run with expected.txt, and the standard charts with the host reference
# (`../run.sh check`).
#
# A pass is not an on-board result: the emulated machine has 32 KiB of RAM
# instead of 24, so a stack or an access that leaves the real RAM does not fault
# here; its flash is writable; and it has no cycle counter (the firmware falls
# back to SysTick). The boot ROM, clocks, a debug probe and flashing are not
# covered. The cycle counts in the log are not measurements.
#
#   real-elf-check.sh [<elf>]                     run <elf> (default: build it)
#   real-elf-check.sh --compare LOG [EXPECTED]    compare a saved log only
#
# Environment: LOG=<file> saves the emulator's output, QEMU=<program> replaces
# qemu-system-arm, QEMU_TIMEOUT=<seconds> is the longest wait for READY or for
# one answer (default 20).
#
# Exit status: 0 everything matches; 1 a wrong value, a missing or extra run,
# ERR, PANIC, HARDFAULT, no answer, or a build or QEMU failure; 2 a tool is
# missing, or wrong usage. 130 or 143 if interrupted.
#
# Needs: python3 (3.7 or newer), qemu-system-arm, cargo and, to build, the Rust
# target thumbv8m.main-none-eabi. --compare needs only cargo.
set -euo pipefail

here=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
crate=$here/../frdm-mcxa153
target=thumbv8m.main-none-eabi
runs=25

fail() {
    echo "real-elf-check.sh: $*" >&2
    exit 1
}

missing() {
    echo "real-elf-check.sh: $* not found" >&2
    exit 2
}

usage() {
    echo "usage: real-elf-check.sh [<elf>] | --compare <log> [<expected>]" >&2
    exit 2
}

# read_variants EXPECTED: fills `variants` with "scn opt value fnv lit" lines.
variants=()
read_variants() {
    local scn opt val fnv lit rest
    [ -r "$1" ] || fail "cannot read $1"
    variants=()
    while read -r scn opt val fnv lit rest || [ -n "$scn" ]; do
        case $scn in '' | '#'*) continue ;; esac
        [[ $scn =~ ^k_[a-z]+$ && $opt =~ ^(sqrt|sin|cos|line|rect)$ &&
            $val =~ ^(on|off)$ && $fnv =~ ^[0-9a-f]{8}$ && $lit =~ ^[0-9]+$ &&
            -z $rest ]] || fail "bad line in $1: $scn $opt $val $fnv $lit $rest"
        variants+=("$scn $opt $val $fnv $lit")
    done <"$1"
    [ "${#variants[@]}" -gt 0 ] || fail "no variants in $1"
}

# compare_kernels LOG EXPECTED: one MATCH or DIFF line per variant of EXPECTED.
compare_kernels() {
    local log=$1 expected=$2 status=0 line key i variant bad
    local scn opt val fnv lit ready=0 finished=0
    local -A got=() switch=([sqrt]=off [sin]=off [cos]=off [line]=off [rect]=off)
    local run_re='^RUN (scn=k_[a-z]+ sqrt=[a-z]+ sin=[a-z]+ cos=[a-z]+ line=[a-z]+ rect=[a-z]+ i=[0-9]+) cycles=[0-9]+ stack=[0-9]+ (fnv=[0-9a-f]{8} lit=[0-9]+)$'
    [ -r "$log" ] || fail "cannot read $log"
    read_variants "$expected"

    while IFS= read -r line || [ -n "$line" ]; do
        line=${line%$'\r'}
        case $line in
        *PANIC* | *HARDFAULT* | *"ERR "*)
            echo "DIFF the log has: $line"
            status=1
            ;;
        "READY frdm-mcxa153") ready=1 ;;
        "# commands done") finished=1 ;;
        esac
        if [[ $line =~ $run_re ]]; then
            key=${BASH_REMATCH[1]}
            if [ -n "${got[$key]:-}" ]; then
                echo "DIFF extra run: $line"
                status=1
            fi
            got[$key]=${BASH_REMATCH[2]}
        elif [[ $line == *"RUN scn=k_"* ]]; then
            echo "DIFF damaged RUN line: $line"
            status=1
        fi
    done <"$log"

    if [ "$ready" -eq 0 ]; then
        echo "DIFF no 'READY frdm-mcxa153' line: the firmware did not start"
        status=1
    fi
    if [ "$finished" -eq 0 ]; then
        echo "DIFF no '# commands done' line: the run did not finish"
        status=1
    fi

    for variant in "${variants[@]}"; do
        read -r scn opt val fnv lit <<<"$variant"
        switch[$opt]=$val
        bad=""
        for ((i = 0; i < runs; i++)); do
            key="scn=$scn sqrt=${switch[sqrt]} sin=${switch[sin]} cos=${switch[cos]}"
            key+=" line=${switch[line]} rect=${switch[rect]} i=$i"
            if [ -z "$bad" ]; then
                if [ -z "${got[$key]:-}" ]; then
                    bad="missing run: $key"
                elif [ "${got[$key]}" != "fnv=$fnv lit=$lit" ]; then
                    bad="run i=$i: expected fnv=$fnv lit=$lit, got ${got[$key]}"
                fi
            fi
            unset 'got[$key]'
        done
        if [ -z "$bad" ]; then
            echo "MATCH $scn $opt=$val fnv=$fnv lit=$lit ($runs runs)"
        else
            echo "DIFF $scn $opt=$val: $bad"
            status=1
        fi
    done

    for key in "${!got[@]}"; do
        echo "DIFF extra run: $key ${got[$key]}"
        status=1
    done
    if [ "$status" -eq 0 ]; then
        echo "== all ${#variants[@]} variants match"
    fi
    return "$status"
}

# compare_all LOG EXPECTED: kernels and charts, reported separately.
compare_all() {
    local status=0
    echo "== kernels, compared with ${2##*/}"
    compare_kernels "$1" "$2" || status=1
    echo "== standard charts, run.sh check"
    # The firmware is built with its default features, so the reference is too.
    env -u RUN_FEATURES "$here/../run.sh" check frdm-mcxa153 "$1" || status=1
    if [ "$status" -ne 0 ]; then
        echo "== differences found" >&2
    fi
    return "$status"
}

if [ "${1-}" = --compare ]; then
    if [ "$#" -lt 2 ] || [ "$#" -gt 3 ]; then
        usage
    fi
    command -v "${CARGO:-cargo}" >/dev/null || missing "${CARGO:-cargo}"
    status=0
    compare_all "$2" "${3:-$here/expected.txt}" || status=1
    exit "$status"
fi
[ "$#" -le 1 ] || usage
case ${1-} in -*) usage ;; esac

qemu=${QEMU:-qemu-system-arm}
for tool in "${CARGO:-cargo}" python3 "$qemu"; do
    command -v "$tool" >/dev/null || missing "$tool"
done
python3 -I -c 'import sys; sys.exit(sys.version_info < (3, 7))' ||
    missing "python3 3.7 or newer"

tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
# Without these, bash goes on after a client that handled the signal itself.
trap 'exit 129' HUP
trap 'exit 130' INT
trap 'exit 143' TERM

if [ "$#" -eq 1 ]; then
    elf=$1
    [ -f "$elf" ] || fail "no such file: $elf"
    # A name that starts with "-" is not an option.
    case $elf in /*) ;; *) elf=$PWD/$elf ;; esac
else
    command -v rustc >/dev/null || missing rustc
    # Cargo reads .cargo/config.toml, and rustup the toolchain, from the crate.
    libdir=$(cd "$crate" && rustc --print target-libdir --target "$target") ||
        fail "rustc failed"
    compgen -G "$libdir/libcore-*.rlib" >/dev/null ||
        missing "Rust target $target (rustup target add $target)"
    echo "== build hardware/frdm-mcxa153 (release, $target)"
    target_dir=${CARGO_TARGET_DIR:-target}
    # The unset variables would replace the crate's rustflags.
    (
        cd "$crate"
        unset RUSTFLAGS CARGO_ENCODED_RUSTFLAGS CARGO_TARGET_THUMBV8M_MAIN_NONE_EABI_RUSTFLAGS
        "${CARGO:-cargo}" build --quiet --release --locked --target "$target" \
            --target-dir "$target_dir"
    ) || fail "build failed"
    case $target_dir in /*) ;; *) target_dir=$crate/$target_dir ;; esac
    elf=$tmp/firmware.elf
    cp "$target_dir/$target/release/frdm-mcxa153-measure" "$elf" || fail "no image"
fi

# The switches stay on from one variant to the next, as in expected.txt.
read_variants "$here/expected.txt"
commands=()
for variant in "${variants[@]}"; do
    read -r scn opt val _ <<<"$variant"
    commands+=("scn $scn" "opt $opt $val" "run $runs")
done
commands+=("std")

# A relative LOG is relative to the caller's directory.
log=${LOG:-$tmp/log}

echo "== QEMU mps2-an505, cortex-m33, FPU and DSP off"
rc=0
QEMU=$qemu python3 -I "$here/real-elf-client.py" "$elf" "${commands[@]}" >"$log" || rc=$?
cat "$log"
case $rc in
0) ;;
2) exit 2 ;;
*) fail "the emulator session failed" ;;
esac

status=0
compare_all "$log" "$here/expected.txt" || status=1
exit "$status"
