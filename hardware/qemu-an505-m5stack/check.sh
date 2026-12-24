#!/usr/bin/env bash
# Runs chart-bench's m5stack-core-basic commands on an emulated Cortex-M33
# (QEMU mps2-an505, thumbv8m.main-none-eabi) and compares what it prints with
# the host reference built from the same commit. Nothing is stored: the
# expected lines are computed on every run.
#
#   hardware/qemu-an505-m5stack/check.sh            # the comparison
#   hardware/qemu-an505-m5stack/check.sh --selftest # prove the check can fail
#
# Every line is compared whole, except the values of cycles=, us= and stack=,
# which are time and stack measurements. Exits 0 when all lines match, 1 on a
# difference or a failed run, 2 when a tool is missing. The charts in
# 'required' must be there, and floating-point must be the only maths backend
# of the image and of hardware/chart-bench.
#
# Needs: qemu-system-arm, the Rust target thumbv8m.main-none-eabi.
# Environment: QEMU_SYSTEM_ARM (default qemu-system-arm), QEMU_TIMEOUT
# (seconds, default 60), CARGO_TARGET_DIR (image build; default ./target).
set -euo pipefail

# The image must be the one .cargo/config.toml describes and the reference a
# host build: these would replace the target or the linker flags.
unset CARGO_BUILD_TARGET RUSTFLAGS CARGO_ENCODED_RUSTFLAGS

here=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
root=$(cd "$here/../.." && pwd)
qemu=${QEMU_SYSTEM_ARM:-qemu-system-arm}
qemu_timeout=${QEMU_TIMEOUT:-60}
# A chart lost from the image's commands or from chart-bench is lost on both
# sides, so it is asked for by name.
required=(line48 bar6 pie5r50 line200 bar9 pie11r54)

command -v "$qemu" >/dev/null || {
    echo "check.sh: $qemu not found" >&2
    exit 2
}

# Runs this script against a stand-in for QEMU that spoils the real run, and
# requires exit 1 with the expected message.
selftest() {
    local tmp real status=0
    tmp=$(mktemp -d)
    # shellcheck disable=SC2064
    trap "rm -rf '$tmp'" EXIT
    real=$(command -v "$qemu")

    expect() { # name, body of the stand-in, timeout, message, rc
        local name=$1 out rc=0
        printf '#!/usr/bin/env bash\nset -o pipefail\nreal=%q\n%s\n' "$real" "$2" >"$tmp/$name"
        chmod +x "$tmp/$name"
        out=$(QEMU_SYSTEM_ARM="$tmp/$name" QEMU_TIMEOUT=$3 "$here/check.sh" 2>&1) || rc=$?
        echo "== selftest $name: exit $rc"
        grep -E '^(DIFF|     (qemu|host):|check\.sh:)' <<<"$out" || true
        if [ "$rc" -eq 1 ] && grep -qF -- "$4" <<<"$out"; then
            echo "PASS $name"
        else
            echo "FAIL $name: expected exit 1 and '$4'" >&2
            printf '%s\n' "$out" >&2
            status=1
        fi
    }

    # The last hex digit of the first draw= value is changed.
    expect altered-draw \
        '"$real" "$@" | sed -E "0,/ draw=/{/ draw=/{s/( draw=[0-9a-f]{7})0/\11/;t;s/( draw=[0-9a-f]{7})./\10/}}"' \
        "$qemu_timeout" "DIFF command 'std'"
    # The first RUN line is dropped.
    expect missing-line \
        '"$real" "$@" | sed "0,/^RUN /{/^RUN /d}"' \
        "$qemu_timeout" "DIFF command 'std'"
    # The last command and everything it printed is dropped.
    expect missing-command \
        '"$real" "$@" | sed "/^CMD run kind=pie/,\$d"' \
        "$qemu_timeout" "DIFF no 'run kind=pie' command"
    # QEMU never ends.
    expect timeout 'exec sleep 30' 2 "check.sh: QEMU timed out after 2 s"

    if [ "$status" -eq 0 ]; then
        echo "== selftest passed"
    else
        echo "== selftest failed" >&2
    fi
    return "$status"
}

case "${1:-}" in
"") ;;
--selftest)
    selftest
    exit
    ;;
*)
    echo "usage: check.sh [--selftest]" >&2
    exit 2
    ;;
esac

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
elf="$target_dir/thumbv8m.main-none-eabi/release/qemu-an505-m5stack-check"
# A build that writes its image elsewhere must not leave an older one to run.
rm -f "$elf"
(cd "$here" && cargo build -q --release --locked --target thumbv8m.main-none-eabi \
    --target-dir "$target_dir")

echo "== QEMU mps2-an505"
rc=0
qemu_out=$(timeout "$qemu_timeout" "$qemu" -machine mps2-an505 -cpu cortex-m33 \
    -nographic -semihosting-config enable=on,target=native -kernel "$elf") || rc=$?
printf '%s\n' "$qemu_out"
if [ "$rc" -eq 124 ]; then
    echo "check.sh: QEMU timed out after $qemu_timeout s" >&2
    exit 1
elif [ "$rc" -ne 0 ]; then
    echo "check.sh: QEMU or the image failed (exit $rc)" >&2
    exit 1
fi

status=0
# The image holds the list of commands; these must be among them.
for want in 'std' 'run kind=line' 'run kind=bar' 'run kind=pie'; do
    grep -qE "^CMD $want( |\$)" <<<"$qemu_out" || {
        echo "DIFF no '$want' command in the QEMU output"
        status=1
    }
done

for name in "${required[@]}"; do
    grep -q "^RUN .* name=$name " <<<"$qemu_out" || {
        echo "DIFF no '$name' chart in the QEMU output"
        status=1
    }
done

# Blanks the time and stack values.
mask() {
    sed -E 's/ (cycles|us|stack)=[^ ]*/ \1=*/g'
}

# The lines QEMU printed for one command: the banner, then the lines after its
# 'CMD' line up to the next one. The host reference prints the same.
qemu_block() {
    awk -v cmd="CMD $1" '
        NR == 1 { print; next }
        /^CMD / { on = ($0 == cmd); next }
        on' <<<"$qemu_out"
}

echo "== comparison with the host reference"
mapfile -t commands < <(sed -n 's/^CMD //p' <<<"$qemu_out")
matched=0
for cmd in "${commands[@]}"; do
    # shellcheck disable=SC2086 # the reference joins the words again
    # From $root: this directory's .cargo/config.toml selects the image target.
    host_out=$(cd "$root" && cargo run -q --locked \
        --manifest-path hardware/chart-bench/Cargo.toml \
        --target-dir "$here/target/host" \
        --example reference -- m5stack-core-basic $cmd)
    mapfile -t host < <(mask <<<"$host_out")
    mapfile -t target < <(qemu_block "$cmd" | mask)
    count=${#host[@]}
    if [ "${#target[@]}" -gt "$count" ]; then
        count=${#target[@]}
    fi
    for ((i = 0; i < count; i++)); do
        q=${target[i]-<no line>}
        h=${host[i]-<no line>}
        if [ "$q" = "$h" ]; then
            echo "MATCH $q"
            matched=$((matched + 1))
        else
            echo "DIFF command '$cmd'"
            echo "     qemu: $q"
            echo "     host: $h"
            status=1
        fi
    done
    # A RUN line that failed on both sides would match and prove nothing.
    if grep -q '^ERR \| ok=0 ' <<<"$host_out" || ! grep -q '^RUN ' <<<"$host_out"; then
        echo "DIFF command '$cmd' does not draw on the host"
        status=1
    fi
done

if [ "$status" -eq 0 ]; then
    echo "== all $matched lines match"
else
    echo "== differences found" >&2
fi
exit "$status"
