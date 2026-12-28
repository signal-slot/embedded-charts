#!/usr/bin/env bash
# Proves with real images that check.sh passes without a fault and fails for a
# budget set too low, an operation missing from the output or from the budget
# file, a changed checksum, a panic, a timeout, a failed build with an old image
# in place, a second maths backend in the library, and a missing emulator; and
# that it names a budget that is looser than the rule without failing.
#
# Usage: selftest.sh [<backend>]      (default: floating-point)
# The cases for the rule build all five backends, and that of the second backend
# builds floating-point, whatever <backend> is.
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

# expect_notes <name> <note...>: the "note:" lines of that case are exactly
# these, in this order.
expect_notes() {
    local name=$1 got want
    shift
    got=$(grep '^note:' "$dir/$name.out") || got=''
    want=$([ "$#" -eq 0 ] || printf '%s\n' "$@")
    if [ "$got" != "$want" ]; then
        echo "FAIL $name: wanted these notes:"
        printf '     | %s\n' "${want:-(none)}"
        echo "     got:"
        printf '     | %s\n' "${got:-(none)}"
        fails=$((fails + 1))
    else
        [ -z "$got" ] || printf '       %s\n' "$@"
    fi
}

# Budgets exactly by the rule of README.md, from a run of all five backends:
# no note. Then `line` one step of 8 above it and `pie` far above: both are
# named, and the check still passes. The committed budgets are not used, so that
# an improvement in src/ cannot fail these cases.
all=(floating-point integer-math fixed-point libm-math cordic-math)
expect all-backends 0 -- bash "$here/check.sh" "${all[@]}"
if [ "$fails" -ne 0 ]; then
    echo "== the check fails with all backends, so the other cases would prove nothing"
    exit 1
fi
for b in "${all[@]}"; do cat "$here/target/$b/"{"$arm","$riscv"}.values; done |
    awk '$2 > max[$1] { max[$1] = $2 }
        END { for (o in max) {
            v = max[o]; r = int((v * 11 + 9) / 10); if (r < v + 128) r = v + 128
            print o, int((r + 7) / 8) * 8, v } }' | sort >"$dir/peaks.txt"
awk '{ print $1, $2 }' "$dir/peaks.txt" >"$dir/exact.txt"
expect budgets-by-the-rule 0 -- bash "$here/check.sh" --budgets "$dir/exact.txt" "${all[@]}"
expect_notes budgets-by-the-rule

read -r line_rule line_peak < <(awk '$1 == "line" { print $2, $3 }' "$dir/peaks.txt")
read -r pie_rule pie_peak < <(awk '$1 == "pie" { print $2, $3 }' "$dir/peaks.txt")
awk -v line="$((line_rule + 8))" -v pie="$((pie_rule * 3))" \
    '$1 == "line" { $2 = line } $1 == "pie" { $2 = pie } { print }' "$dir/exact.txt" >"$dir/loose.txt"
expect loose-budget 0 -- bash "$here/check.sh" --budgets "$dir/loose.txt" "${all[@]}"
# The rows are in the order of the budget file, which is sorted here.
note() { echo "note: $1: the budget of $2 bytes is above the $3 that the rule gives for the largest value, $4"; }
expect_notes loose-budget \
    "$(note line "$((line_rule + 8))" "$line_rule" "$line_peak")" \
    "$(note pie "$((pie_rule * 3))" "$pie_rule" "$pie_peak")"

# With one backend the rule is not known: only the far looser budget is named.
expect loose-budget-one-backend 0 -- check --budgets "$dir/loose.txt"
pie_one=$(sort -k2n "$here/target/$backend/"{"$arm","$riscv"}.values | awk '$1 == "pie" { v = $2 } END { print v }')
expect_notes loose-budget-one-backend \
    "note: pie: the budget of $((pie_rule * 3)) bytes is far above the largest value of this run, $pie_one"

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

# A scratch copy of the crate whose floating-point feature also switches on the
# integer backend. The library then computes the same values, so only the rule
# on its features can notice. The copy has its own place for the library.
copy=$dir/second-backend
mkdir -p "$copy"
cp -R "$here/"{Cargo.toml,Cargo.lock,build.rs,check.sh,budgets.txt,an385.x,virt.x,src} "$copy/"
sed -i -e "s|path = \"\.\./\.\./\.\.\"|path = \"$(cd "$here/../../.." && pwd)\"|" \
    -e '/^floating-point = /s|\]$|, "embedded-charts/integer-math"]|' "$copy/Cargo.toml"
grep '^floating-point = .*"embedded-charts/integer-math"' "$copy/Cargo.toml" >/dev/null || {
    echo "FAIL second-backend: the second backend was not planted"
    fails=$((fails + 1))
}
refused="floating-point: embedded-charts is not built with this maths backend alone \(features: .*integer-math"
expect second-backend 1 \
    "^FAIL host $refused" \
    "^FAIL $arm $refused" \
    "^FAIL $riscv $refused" \
    -- env CONNECTED_DEPS_DIR="${CONNECTED_DEPS_DIR:-$here/target}" \
    bash "$copy/check.sh" floating-point

expect no-emulator 2 "^check\.sh: \\\$QEMU_SYSTEM_RISCV32 .* does not run" \
    -- env QEMU_SYSTEM_RISCV32="$dir/no-such-qemu" bash "$here/check.sh" "$backend"

echo "Wall time: $((SECONDS - begin)) s"
if [ "$fails" -ne 0 ]; then
    echo "== $fails case(s) not as they should be"
    exit 1
fi
echo "== check.sh finds every fault"
