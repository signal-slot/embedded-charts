#!/usr/bin/env bash
# Proves that check.sh fails for each fault it is meant to catch.
#
#   bash tests/no-std-run/platform/selftest.sh
#
# The faults are cargo features of the image, except the old image, for which
# cargo is replaced by a program that builds nothing. Most cases run on
# thumbv7em-none-eabihf, the target without library findings for ARM.
set -u -o pipefail

dir=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd) || exit 2
target_dir=$(realpath -m "${CARGO_TARGET_DIR:-$dir/target}/selftest") || exit 2
export CARGO_TARGET_DIR="$target_dir"
mkdir -p "$target_dir" || exit 2
# check.sh turns Ctrl-C into a normal exit, so bash would go on without this.
trap 'exit 130' INT
# Two checks at once would overwrite each other's programs and logs.
exec 9>"$target_dir/selftest.lock" || exit 2
flock 9 || exit 2
unset PLATFORM_FEATURES PLATFORM_TARGETS PLATFORM_TIMEOUT

m4=thumbv7em-none-eabihf
failed=0

# expect <name> <exit status> <line pattern> [VAR=value ...]
expect() {
    local name=$1 want=$2 pattern=$3 status
    shift 3
    env "$@" bash "$dir/check.sh" >"$target_dir/$name.log" 2>&1
    status=$?
    if [ "$status" = "$want" ] && grep -qE -- "$pattern" "$target_dir/$name.log"; then
        echo "ok   $name (status $status)"
    else
        echo "FAIL $name: status $status, expected $want and a line matching: $pattern"
        tail -n 15 "$target_dir/$name.log"
        failed=1
    fi
}

expect control 0 '^platform check: ok' PLATFORM_TARGETS=$m4

# The image of the control run stays where it is, and nothing rebuilds it.
printf '#!/bin/sh\nexit 0\n' >"$target_dir/no-build"
chmod +x "$target_dir/no-build"
expect old-image 2 "^CHECK FAILED $m4: old image" \
    PLATFORM_TARGETS=$m4 CARGO="$target_dir/no-build"

expect build 2 "^CHECK FAILED $m4: build failed" \
    PLATFORM_TARGETS=$m4 PLATFORM_FEATURES=fault-build
expect panic 2 "^CHECK FAILED $m4: panic" \
    PLATFORM_TARGETS=$m4 PLATFORM_FEATURES=fault-panic
expect timeout 2 "^CHECK FAILED $m4: timeout" \
    PLATFORM_TARGETS=$m4 PLATFORM_FEATURES=fault-hang PLATFORM_TIMEOUT=10
expect missing-group 2 "^CHECK FAILED $m4: missing group rect.zero" \
    PLATFORM_TARGETS=$m4 PLATFORM_FEATURES=fault-skip-group
expect missing-end 2 "^CHECK FAILED $m4: missing end marker" \
    PLATFORM_TARGETS=$m4 PLATFORM_FEATURES=fault-no-end
for target in thumbv6m-none-eabi $m4 riscv32imac-unknown-none-elf; do
    expect "wrong-platform-$target" 2 "^CHECK FAILED $target: wrong platform type" \
        PLATFORM_TARGETS="$target" PLATFORM_FEATURES=fault-platform
done
# The judging itself: one wrong value and one wrong pixel.
expect accuracy 1 '^group sin.test .* FAIL$' \
    PLATFORM_TARGETS=$m4 PLATFORM_FEATURES=fault-accuracy
expect pixel 1 '^group rect.size .* FAIL$' \
    PLATFORM_TARGETS=$m4 PLATFORM_FEATURES=fault-pixel

if [ "$failed" = 1 ]; then
    echo "selftest: FAILED"
    exit 1
fi
echo "selftest: ok"
