#!/usr/bin/env bash
# Draws the FRDM-MCXA153 shield's pictures (boot pattern and each chart of
# chart-bench's FRDM command set with its label strip) on an emulated
# Cortex-M33 (QEMU mps2-an505, thumbv8m.main-none-eabi, soft-float like the
# board) and on the host, built from the same commit, and compares the lines.
# No expected value is stored.
#
# Also runs hardware/qemu-an505's image and compares the commands it prints
# ('CMD' lines) with the ones this check's program prints, so that a chart
# added there alone cannot go undrawn here.
#
#   hardware/qemu-an505-shield/check.sh              compare
#   hardware/qemu-an505-shield/check.sh --selftest   compare, then prove that a
#                                                    changed checksum, a missing
#                                                    line, a picture lost on
#                                                    both sides, a panic, a
#                                                    hang, a command added or
#                                                    removed there and no list
#                                                    from there each fail the
#                                                    check
#
# Fails on a differing, missing or extra line, a required picture the host did
# not print, a picture that failed to draw or drew outside the panel, a command
# list that differs from hardware/qemu-an505's or cannot be read, a panic, and
# a timeout (QEMU_TIMEOUT seconds per emulator run, default 60).
#
# Needs: qemu-system-arm, the Rust target thumbv8m.main-none-eabi.
# RUSTFLAGS and CARGO_ENCODED_RUSTFLAGS are ignored.
set -euo pipefail

here=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
# cargo reads .cargo/config.toml from the working directory.
cd "$here"
target=thumbv8m.main-none-eabi
qemu_timeout=${QEMU_TIMEOUT:-60}
# They would drop the linker script that .cargo/config.toml names.
unset RUSTFLAGS CARGO_ENCODED_RUSTFLAGS

usage() {
    echo "usage: check.sh [--selftest | --fault <checksum|missing|lost|panic|hang|" \
        "command-added|command-removed|no-list>]" >&2
    exit 2
}

fault=""
selftest=0
case "${1:-}" in
"") [ $# -eq 0 ] || usage ;;
--selftest)
    [ $# -eq 1 ] || usage
    selftest=1
    ;;
--fault) [ $# -eq 2 ] || usage && fault=$2 ;;
*) usage ;;
esac
case "$fault" in
"" | checksum | missing | lost | panic | hang) ;;
command-added | command-removed | no-list) ;;
*) usage ;;
esac

command -v qemu-system-arm >/dev/null || {
    echo "check.sh: qemu-system-arm not found" >&2
    exit 2
}

if [ "$selftest" -eq 1 ]; then
    echo "== selftest: the unchanged image must pass"
    "$here/check.sh"
    status=0
    # fault, and what the failing run must say (an extended regular expression)
    for spec in \
        'checksum:^DIFF line32: .*wsum' \
        'missing:^MISSING pie5r28' \
        'lost:^MISSING pie5r28: no line from the host' \
        'panic:^PANIC$' \
        'hang:timed out' \
        'command-added:^COMMANDS missing here .*: run kind=bar n=3$' \
        'command-removed:^COMMANDS extra here .*: std$' \
        'no-list:^check.sh: no command list from hardware/qemu-an505'; do
        name=${spec%%:*}
        want=${spec#*:}
        limit=$qemu_timeout
        [ "$name" = hang ] && limit=10
        rc=0
        out=$(QEMU_TIMEOUT=$limit "$here/check.sh" --fault "$name" 2>&1) || rc=$?
        if [ "$rc" -eq 1 ] && grep -qE -- "$want" <<<"$out"; then
            echo "SELFTEST ok: $name fails the check (exit 1): $(grep -m1 -E -- "$want" <<<"$out" | cut -c1-100)"
        else
            echo "SELFTEST FAILED: $name: exit $rc, wanted 1 and '$want'" >&2
            printf '%s\n' "$out" >&2
            status=1
        fi
    done
    exit "$status"
fi

host=$(rustc -vV | sed -n 's/^host: //p')

# Neither side may use the library's std maths.
for t in "$host" "$target"; do
    tree=$(cargo tree --locked -q --target "$t" -e features -i embedded-charts)
    if grep -q 'embedded-charts feature "std"' <<<"$tree"; then
        echo "check.sh: embedded-charts has its std feature on for $t" >&2
        exit 1
    fi
    if ! grep -q 'embedded-charts feature "floating-point"' <<<"$tree" ||
        grep -qE 'embedded-charts feature "(libm-math|fixed-point|integer-math|cordic-math)"' <<<"$tree"; then
        echo "check.sh: floating-point is not the only maths backend for $t" >&2
        exit 1
    fi
done

# Faulted images get their own build directory.
build="$here/target"
features=()
case "$fault" in
# The other faults are injected into the output below, not built into the image.
checksum | missing | panic | hang)
    build="$here/target/fault"
    features=(--features "fault-$fault")
    ;;
esac

echo "== build (release, $target)"
elf="$build/$target/release/qemu-an505-shield-check"
# Else an old image runs when the new one gets another name.
rm -f "$elf"
cargo build --locked -q --release --target "$target" --target-dir "$build" "${features[@]}"

echo "== host ($host)"
host_out=$(cargo run --locked -q --release --target "$host" --target-dir "$here/target")
printf '%s\n' "$host_out"

echo "== QEMU mps2-an505"
rc=0
qemu_out=$(timeout -k 5 "$qemu_timeout" qemu-system-arm -machine mps2-an505 -cpu cortex-m33 \
    -nographic -semihosting-config enable=on,target=native -kernel "$elf" 2>&1 </dev/null) || rc=$?
printf '%s\n' "$qemu_out"
if [ "$rc" -eq 124 ] || [ "$rc" -eq 137 ]; then
    echo "check.sh: QEMU timed out after ${qemu_timeout}s" >&2
    exit 1
elif [ "$rc" -ne 0 ]; then
    echo "check.sh: QEMU failed (exit $rc)" >&2
    exit 1
fi

if [ "$fault" = lost ]; then
    host_out=$(grep -v '^PIC name=pie5r28 ' <<<"$host_out")
    qemu_out=$(grep -v '^PIC name=pie5r28 ' <<<"$qemu_out")
fi

# The other check's list is what its image prints, not a copy of its source.
echo "== QEMU mps2-an505: the commands of hardware/qemu-an505"
an505="$here/../qemu-an505"
an505_elf="$here/target/an505/$target/release/qemu-an505-check"
rm -f "$an505_elf"
# Built from its directory, for its .cargo/config.toml.
if ! (cd "$an505" && cargo build --locked -q --release --target "$target" \
    --target-dir "$here/target/an505"); then
    echo "check.sh: no command list from hardware/qemu-an505: it does not build" >&2
    exit 1
fi
rc=0
an505_out=$(timeout -k 5 "$qemu_timeout" qemu-system-arm -machine mps2-an505 -cpu cortex-m33 \
    -nographic -semihosting-config enable=on,target=native -kernel "$an505_elf" 2>&1 </dev/null) || rc=$?
if [ "$rc" -ne 0 ]; then
    printf '%s\n' "$an505_out"
    echo "check.sh: no command list from hardware/qemu-an505: QEMU exit $rc" >&2
    exit 1
fi
case "$fault" in
command-added) an505_out+=$'\nCMD run kind=bar n=3' ;;
command-removed) an505_out=$(grep -vx 'CMD std' <<<"$an505_out") ;;
no-list) an505_out=$(grep -v '^CMD ' <<<"$an505_out" || true) ;;
esac

echo "== comparison"
status=0

theirs=$(sed -n 's/^CMD //p' <<<"$an505_out" | LC_ALL=C sort)
ours=$(sed -n 's/^CMD //p' <<<"$host_out" | LC_ALL=C sort)
if [ -z "$theirs" ]; then
    echo "check.sh: no command list from hardware/qemu-an505: its image printed no CMD line" >&2
    exit 1
fi
if [ -z "$ours" ]; then
    echo "check.sh: the host program printed no CMD line" >&2
    exit 1
fi
while read -r cmd; do
    [ -n "$cmd" ] || continue
    echo "COMMANDS missing here (in hardware/qemu-an505, not in src/lib.rs): $cmd"
    status=1
done < <(LC_ALL=C comm -23 <(printf '%s\n' "$theirs") <(printf '%s\n' "$ours"))
while read -r cmd; do
    [ -n "$cmd" ] || continue
    echo "COMMANDS extra here (in src/lib.rs, not in hardware/qemu-an505): $cmd"
    status=1
done < <(LC_ALL=C comm -13 <(printf '%s\n' "$theirs") <(printf '%s\n' "$ours"))
declare -A host_line=() qemu_line=()
names=()
while read -r line; do
    name=${line#PIC name=}
    name=${name%% *}
    names+=("$name")
    host_line[$name]=$line
done < <(grep '^PIC name=' <<<"$host_out" || true)
while read -r line; do
    name=${line#PIC name=}
    name=${name%% *}
    if [ -z "${host_line[$name]+x}" ] || [ -n "${qemu_line[$name]+x}" ]; then
        echo "EXTRA $line"
        status=1
    fi
    qemu_line[$name]=$line
done < <(grep '^PIC name=' <<<"$qemu_out" || true)

if [ "${#names[@]}" -eq 0 ]; then
    echo "DIFF the host printed no PIC lines"
    exit 1
fi

# Every picture there is today: one lost on both sides would not differ.
for want in boot line32 bar6 pie5r28 pie7r20; do
    if [ -z "${host_line[$want]+x}" ]; then
        echo "MISSING $want: no line from the host"
        status=1
    fi
done

for name in "${names[@]}"; do
    h=${host_line[$name]}
    q=${qemu_line[$name]:-}
    if [ -z "$q" ]; then
        echo "MISSING $name: no line from QEMU"
        status=1
    elif [ "$q" != "$h" ]; then
        read -ra hf <<<"$h"
        read -ra qf <<<"$q"
        fields=""
        for ((i = 0; i < ${#hf[@]} || i < ${#qf[@]}; i++)); do
            if [ "${hf[i]:-}" != "${qf[i]:-}" ]; then
                fields+=" [host ${hf[i]:--} qemu ${qf[i]:--}]"
            fi
        done
        echo "DIFF $name:$fields"
        status=1
    elif [[ $h != *" ok=1 "* || $h != *" outside=0 "* ]]; then
        echo "BAD $name: failed to draw or drew outside the panel: $h"
        status=1
    else
        echo "MATCH $name"
    fi
done

# The banner and the end line.
for prefix in READY END; do
    h=$(grep "^$prefix " <<<"$host_out" || true)
    q=$(grep "^$prefix " <<<"$qemu_out" || true)
    if [ -z "$h" ] || [ -z "$q" ]; then
        echo "MISSING $prefix line"
        status=1
    elif [ "$h" != "$q" ]; then
        echo "DIFF $prefix: host '$h' qemu '$q'"
        status=1
    fi
done

if [ "$status" -eq 0 ]; then
    echo "== all ${#names[@]} pictures match"
else
    echo "== check failed" >&2
fi
exit "$status"
