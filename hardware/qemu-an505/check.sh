#!/usr/bin/env bash
# Runs chart-bench's frdm-mcxa153 commands on an emulated Cortex-M33 (QEMU
# mps2-an505, thumbv8m.main-none-eabi, soft-float like the board) and
# compares each RUN line with the host reference built from the same commit.
#
#   hardware/qemu-an505/check.sh
#
# Compared fields: name kind n radius ok draw fnv lit (cycles, us and stack
# are measured on a board only; both sides print '-'). Prints MATCH or DIFF
# per line and exits non-zero on any difference or failure. A line matches only
# with ok=1, the charts in 'required' must be there, and floating-point must be
# the only maths backend of the image and of hardware/chart-bench.
#
# Needs: qemu-system-arm, the Rust target thumbv8m.main-none-eabi.
# Environment: QEMU_TIMEOUT (seconds, default 60), CARGO_TARGET_DIR (image
# build; default ./target).
set -euo pipefail

# The image must be the one .cargo/config.toml describes and the reference a
# host build: these would replace the target or the linker flags.
unset CARGO_BUILD_TARGET RUSTFLAGS CARGO_ENCODED_RUSTFLAGS

here=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
root=$(cd "$here/../.." && pwd)

# The commands come from the image itself: src/main.rs (COMMANDS) prints a
# 'CMD <command>' line before running each one; they are read from there below.
fields=(name kind n radius ok draw fnv lit)
# A chart lost from the image's commands or from chart-bench is lost on both
# sides, so it is asked for by name.
required=(line32 bar6 pie5r28 pie7r20)
qemu_timeout=${QEMU_TIMEOUT:-60}

command -v qemu-system-arm >/dev/null || {
    echo "check.sh: qemu-system-arm not found" >&2
    exit 2
}

# The image is run from the directory it is built into, so an older one
# elsewhere is never picked up.
target_dir=$(realpath -m "${CARGO_TARGET_DIR:-$here/target}")

# With another maths backend on both sides the lines would still match.
check_backend() { # which build, its 'cargo tree -e features -i embedded-charts'
    local on
    on=$(grep -oE 'embedded-charts feature "(floating-point|libm-math|fixed-point|integer-math|cordic-math)"' <<<"$2" |
        cut -d'"' -f2 | sort -u | paste -sd' ' -) || true
    if [ "$on" != floating-point ]; then
        echo "DIFF $1: maths backends on: '$on', expected only 'floating-point'"
        exit 1
    fi
}
tree=(cargo tree --locked -e features -i embedded-charts)
image_tree=$(cd "$here" && "${tree[@]}" --target thumbv8m.main-none-eabi)
check_backend image "$image_tree"
host_tree=$(cd "$root" && "${tree[@]}" --manifest-path hardware/chart-bench/Cargo.toml)
check_backend hardware/chart-bench "$host_tree"

echo "== build (release, thumbv8m.main-none-eabi)"
elf="$target_dir/thumbv8m.main-none-eabi/release/qemu-an505-check"
# A build that writes its image elsewhere must not leave an older one to run.
rm -f "$elf"
(cd "$here" && cargo build -q --release --target thumbv8m.main-none-eabi --target-dir "$target_dir")

echo "== QEMU mps2-an505"
qemu_out=$(timeout "$qemu_timeout" qemu-system-arm -machine mps2-an505 -cpu cortex-m33 \
    -nographic -semihosting-config enable=on,target=native -kernel "$elf") || {
    rc=$?
    printf '%s\n' "$qemu_out"
    echo "check.sh: QEMU failed or timed out (exit $rc)" >&2
    exit 1
}
printf '%s\n' "$qemu_out"

mapfile -t commands < <(sed -n 's/^CMD //p' <<<"$qemu_out")
if [ "${#commands[@]}" -eq 0 ]; then
    echo "DIFF QEMU printed no CMD lines"
    exit 1
fi

echo "== host reference"
host_out=""
for cmd in "${commands[@]}"; do
    # The command is passed as separate words; the reference joins them.
    # From $root: this directory's .cargo/config.toml selects the image target.
    # shellcheck disable=SC2086
    out=$(cd "$root" && cargo run -q --manifest-path "$root/hardware/chart-bench/Cargo.toml" \
        --example reference -- frdm-mcxa153 $cmd)
    printf '%s\n' "$out"
    host_out+="$out"$'\n'
done

# Every command must have ended with END on QEMU.
ends=$(grep -c '^END$' <<<"$qemu_out" || true)
if [ "$ends" -ne "${#commands[@]}" ]; then
    echo "DIFF QEMU printed $ends END lines for ${#commands[@]} commands"
    exit 1
fi

# The compared fields of a RUN line, space separated, in the order of $fields.
pick() {
    local line=$1 f tok val out=""
    for f in "${fields[@]}"; do
        val="?"
        for tok in $line; do
            if [ "${tok%%=*}" = "$f" ]; then
                val=${tok#*=}
            fi
        done
        out+="$f=$val "
    done
    printf '%s' "${out% }"
}

mapfile -t qemu_runs < <(grep '^RUN ' <<<"$qemu_out" || true)
mapfile -t host_runs < <(grep '^RUN ' <<<"$host_out" || true)

echo "== comparison (${fields[*]})"
status=0
for name in "${required[@]}"; do
    grep -q "^RUN .* name=$name " <<<"$qemu_out" || {
        echo "DIFF no '$name' chart in the QEMU output"
        status=1
    }
done
count=${#host_runs[@]}
if [ "${#qemu_runs[@]}" -gt "$count" ]; then
    count=${#qemu_runs[@]}
fi
if [ "$count" -eq 0 ]; then
    echo "DIFF no RUN lines"
    exit 1
fi
for ((i = 0; i < count; i++)); do
    q=$(pick "${qemu_runs[i]:-}")
    h=$(pick "${host_runs[i]:-}")
    if [ -n "${qemu_runs[i]:-}" ] && [ -n "${host_runs[i]:-}" ] && [ "$q" = "$h" ] && [[ " $q " == *" ok=1 "* ]]; then
        echo "MATCH $q"
    else
        echo "DIFF qemu: $q"
        echo "     host: $h"
        status=1
    fi
done

if [ "$status" -eq 0 ]; then
    echo "== all $count lines match"
else
    echo "== differences found" >&2
fi
exit "$status"
