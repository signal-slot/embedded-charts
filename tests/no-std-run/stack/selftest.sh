#!/usr/bin/env bash
# Proves with real images that check.sh passes without a fault and fails for a
# budget set too low, an operation missing from the output or from the budget
# file, a changed checksum, a panic, a timeout, a failed build with an old image
# in place, and a missing emulator.
#
# Usage: selftest.sh [<backend>]      (default: floating-point)
#
# The faulty images are built through crate features that are off by default.
# Every case names all FAIL lines it expects, so another failure does not count.
set -euo pipefail
export LC_ALL=C

here=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
backend=${1:-floating-point}
dir=$here/target/selftest
arm=thumbv6m-none-eabi
riscv=riscv32imac-unknown-none-elf
mkdir -p "$dir"
begin=$SECONDS
fails=0

# expect <name> <exit status> <regex...> -- <command...>
# Every regex must match a line that starts with FAIL (or "check.sh:"), and
# every such line must match a regex.
expect() {
    local name=$1 want=$2 rc=0 line re matched problem=''
    local regexes=() lines=() log=$dir/$1.out
    shift 2
    while [ "$1" != -- ]; do
        regexes+=("$1")
        shift
    done
    shift
    "$@" >"$log" 2>&1 || rc=$?
    # The last line is the verdict, not a finding.
    mapfile -t lines < <(grep -E '^(FAIL|check\.sh:) ' "$log" | grep -vxF 'FAIL (see the FAIL lines above)')
    [ "$rc" -eq "$want" ] || problem="exit status $rc, wanted $want"
    for re in "${regexes[@]}"; do
        matched=0
        for line in "${lines[@]}"; do if [[ $line =~ $re ]]; then matched=1; fi; done
        [ "$matched" -eq 1 ] || problem+="; no line matches '$re'"
    done
    for line in "${lines[@]}"; do
        matched=0
        for re in "${regexes[@]}"; do if [[ $line =~ $re ]]; then matched=1; fi; done
        [ "$matched" -eq 1 ] || problem+="; unexpected '$line'"
    done
    if [ -n "$problem" ]; then
        echo "FAIL $name: ${problem#; }"
        sed 's/^/     | /' "$log"
        fails=$((fails + 1))
    else
        echo "ok   $name: check.sh exits with $rc"
        [ "${#lines[@]}" -eq 0 ] || printf '       %s\n' "${lines[@]}"
    fi
}

check() { bash "$here/check.sh" "$@" "$backend"; }

expect no-fault 0 -- check
if [ "$fails" -ne 0 ]; then
    echo "== the check fails without a fault, so the other cases would prove nothing"
    exit 1
fi

# The budget of `line` one byte below the larger value; that of `pie` equal to
# it, which is still allowed.
largest() { sort -k2n "$here/target/$backend/"{"$arm","$riscv"}.values | awk -v o="$1" '$1 == o { v = $2 } END { print v }'; }
line=$(largest line)
pie=$(largest pie)
awk -v line="$((line - 1))" -v pie="$pie" \
    '$1 == "line" { $2 = line } $1 == "pie" { $2 = pie } { print }' "$here/budgets.txt" >"$dir/low.txt"
expect budget-too-low 1 \
    "^FAIL ($arm|$riscv) $backend: line: measured $line bytes, budget $((line - 1))\$" \
    -- check --budgets "$dir/low.txt"

grep -v '^line ' "$here/budgets.txt" >"$dir/without.txt"
expect no-budget 1 \
    "^FAIL $arm $backend: line: measured [0-9]+ bytes, but has no budget\$" \
    "^FAIL $riscv $backend: line: measured [0-9]+ bytes, but has no budget\$" \
    -- check --budgets "$dir/without.txt"

{
    cat "$here/budgets.txt"
    echo "no_such_operation 1000"
} >"$dir/extra.txt"
expect budget-without-operation 1 \
    "^FAIL $arm $backend: no_such_operation: has a budget, but" \
    "^FAIL $riscv $backend: no_such_operation: has a budget, but" \
    -- check --budgets "$dir/extra.txt"

expect missing-operation 1 \
    "^FAIL $arm $backend: line: missing from the target output\$" \
    "^FAIL $riscv $backend: line: missing from the target output\$" \
    -- check --fault missing

expect changed-checksum 1 \
    "^FAIL $arm $backend: line: differs from the host: " \
    "^FAIL $riscv $backend: line: differs from the host: " \
    -- check --fault checksum

expect panic 1 \
    "^FAIL $arm $backend: panic: PANIC " \
    "^FAIL $arm $backend: QEMU ended with exit status 1\$" \
    "^FAIL $arm $backend: the target output is not complete\$" \
    "^FAIL $riscv $backend: panic: PANIC " \
    "^FAIL $riscv $backend: QEMU ended with exit status 3\$" \
    "^FAIL $riscv $backend: the target output is not complete\$" \
    -- check --fault panic

expect timeout 1 \
    "^FAIL $arm $backend: timeout after 5 s\$" \
    "^FAIL $arm $backend: the target output is not complete\$" \
    "^FAIL $riscv $backend: timeout after 5 s\$" \
    "^FAIL $riscv $backend: the target output is not complete\$" \
    -- check --fault hang --timeout 5

# The images of the cases above are in place. The compiler now refuses one
# target: its old image must not be judged.
cat >"$dir/rustc-wrapper" <<EOF
#!/bin/sh
case "\$*" in *$arm*) echo "selftest: no $arm" >&2; exit 1 ;; esac
exec "\$@"
EOF
chmod +x "$dir/rustc-wrapper"
[ -f "$here/target/$backend/$arm/release/stack-check" ] || {
    echo "FAIL old-image: there is no old image to test with"
    fails=$((fails + 1))
}
expect old-image 1 "^FAIL $arm $backend: the build failed\$" \
    -- env RUSTC_WRAPPER="$dir/rustc-wrapper" bash "$here/check.sh" "$backend"

expect no-emulator 2 "^check\.sh: \\\$QEMU_SYSTEM_RISCV32 .* does not run" \
    -- env QEMU_SYSTEM_RISCV32="$dir/no-such-qemu" bash "$here/check.sh" "$backend"

echo "Wall time: $((SECONDS - begin)) s"
if [ "$fails" -ne 0 ]; then
    echo "== $fails case(s) not as they should be"
    exit 1
fi
echo "== check.sh finds every fault"
