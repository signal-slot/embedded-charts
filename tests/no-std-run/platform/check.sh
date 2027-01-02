#!/usr/bin/env bash
# Runs the platform code of src/platform as target code on emulated processors.
#
#   bash tests/no-std-run/platform/check.sh
#
# Exit status:
#   0  every group of every target is ok
#   1  only library findings: a group says FAIL (see README.md)
#   2  the check itself failed: build, old image, panic, timeout, missing group,
#      missing end marker, wrong platform type, or the emulator
#
# Environment (all optional):
#   PLATFORM_TARGETS     targets to run (default: all three)
#   PLATFORM_TIMEOUT     seconds for one emulator run (default: 120)
#   PLATFORM_FEATURES    cargo features of the image (selftest.sh: fault-*)
#   QEMU_SYSTEM_RISCV32  the emulator, if it is not on PATH
#   CARGO, CARGO_TARGET_DIR
set -u -o pipefail

ALL_TARGETS="thumbv6m-none-eabi thumbv7em-none-eabihf riscv32imac-unknown-none-elf"
GROUPS_EXPECTED="
sqrt.normal sqrt.test sqrt.subnormal
sin.quadrant sin.test sin.wide sin.far
cos.quadrant cos.test cos.wide cos.far
sqrt.zero sqrt.negative sqrt.special sin.special cos.special
line.direction line.point line.outside
rect.size rect.zero rect.outside"

dir=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd) || exit 2
target_dir=$(realpath -m "${CARGO_TARGET_DIR:-$dir/target}") || exit 2
export CARGO_TARGET_DIR="$target_dir"
cd "$dir" || exit 2

targets=${PLATFORM_TARGETS:-$ALL_TARGETS}
limit=${PLATFORM_TIMEOUT:-120}
cargo=${CARGO:-cargo}

riscv_qemu() {
    local q
    for q in "${QEMU_SYSTEM_RISCV32:-}" qemu-system-riscv32 \
        "${CONNECTED_DEPS_DIR:-/nonexistent}/qemu-riscv32/root/usr/bin/qemu-system-riscv32" \
        "${CONNECTED_DEPS_DIR:-/nonexistent}/qemu-system-misc/root/usr/bin/qemu-system-riscv32"; do
        if [ -n "$q" ] && command -v "$q" >/dev/null 2>&1; then
            echo "$q"
            return 0
        fi
    done
    return 1
}

mkdir -p "$target_dir" || exit 2
# Two checks at once would overwrite each other's programs and logs.
exec 9>"$target_dir/platform-check.lock" || exit 2
flock 9 || exit 2

# With --foreground below, so that Ctrl-C stops the emulator and the check.
trap 'exit 130' INT

broken=0
findings=0
fail() {
    echo "CHECK FAILED $target: $*"
    broken=1
}

for target in $targets; do
    echo "=== $target"
    case $target in
        thumbv6m-none-eabi)
            platform=CortexM0Platform
            echo "QEMU mps2-an385: a Cortex-M3 running Cortex-M0 code, not a Cortex-M0"
            ;;
        thumbv7em-none-eabihf)
            platform=CortexM4Platform
            echo "QEMU mps2-an386: a Cortex-M4 with FPU"
            ;;
        riscv32imac-unknown-none-elf)
            platform=RiscVPlatform
            echo "QEMU riscv32 virt"
            ;;
        *)
            fail "unknown target"
            continue
            ;;
    esac

    build_id="$(date +%s%N)-$$-$RANDOM"
    if ! PLATFORM_BUILD_ID=$build_id "$cargo" build --quiet --release --locked \
        --target "$target" --features "${PLATFORM_FEATURES:-}"; then
        fail "build failed"
        continue
    fi
    image=$target_dir/$target/release/platform-run
    if [ ! -f "$image" ]; then
        fail "build failed: no image at $image"
        continue
    fi

    case $target in
        thumbv6m-none-eabi) run=(qemu-system-arm -machine mps2-an385) ;;
        thumbv7em-none-eabihf) run=(qemu-system-arm -machine mps2-an386) ;;
        *)
            if ! qemu=$(riscv_qemu); then
                fail "the image was built but NOT RUN: no qemu-system-riscv32 (see README.md)"
                continue
            fi
            run=("$qemu" -machine virt -bios none)
            ;;
    esac
    case $target in
        thumb*) run+=(-semihosting-config "enable=on,target=native" -serial none) ;;
        *) run+=(-serial stdio) ;;
    esac

    log=$target_dir/$target/platform-run.log
    timeout --foreground --kill-after=5 "$limit" "${run[@]}" -display none -monitor none \
        -kernel "$image" </dev/null >"$log" 2>&1
    status=$?
    cat "$log"

    if [ "$status" = 124 ] || [ "$status" = 137 ]; then
        fail "timeout after $limit s"
        continue
    fi
    if grep -q '^PANIC:' "$log"; then
        fail "panic in the image"
        continue
    fi
    [ "$status" = 0 ] || fail "the emulator ended with status $status"

    read -r first <"$log"
    case $first in
        "build id=$build_id "*) ;;
        *)
            fail "old image: it does not print the id of this build ($build_id)"
            continue
            ;;
    esac
    [ "$first" = "build id=$build_id platform=$platform selected=$platform" ] ||
        fail "wrong platform type, expected $platform: $first"

    expected=0
    for group in $GROUPS_EXPECTED; do
        expected=$((expected + 1))
        count=$(grep -c "^group $group platform=" "$log")
        if [ "$count" = 0 ]; then
            fail "missing group $group"
        elif [ "$count" != 1 ]; then
            fail "group $group printed $count times"
        fi
    done
    grep -qx "end groups=$expected" "$log" ||
        fail "missing end marker 'end groups=$expected'"
    if grep '^group ' "$log" | grep -qvE ' (ok|FAIL)$'; then
        fail "a group line is cut off"
    fi
    if grep -E '^group .* FAIL$' "$log" >/dev/null; then
        echo "FINDING $target: $(grep -cE '^group .* FAIL$' "$log") group(s) FAIL (see README.md)"
        findings=1
    fi
done

echo
if [ "$broken" = 1 ]; then
    echo "platform check: the check failed"
    exit 2
fi
if [ "$findings" = 1 ]; then
    echo "platform check: library findings, see README.md"
    exit 1
fi
echo "platform check: ok ($targets)"
