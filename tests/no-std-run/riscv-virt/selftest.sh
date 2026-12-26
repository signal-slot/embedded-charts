#!/usr/bin/env bash
# Proves with real images that check.sh fails on a panic, a trap, a hang, a
# changed checksum and a missing scenario, and that it names each of them.
#
# Usage: selftest.sh [<backend>]      (default: floating-point)
#
# Each fault is a crate feature that is off by default (src/fault.rs). The run
# without a fault comes first: every fault must add its own DIFF lines to those
# of that run, and nothing else, so a real difference does not disturb the test.
set -euo pipefail
export LC_ALL=C

here=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
backend=${1:-floating-point}
dir=$here/target/selftest
mkdir -p "$dir"
fails=0

# run <name> <check.sh options...>: leaves the output, its DIFF lines and the
# exit status in $dir/<name>.*
run() {
    local name=$1 rc=0
    shift
    bash "$here/check.sh" "$@" "$backend" >"$dir/$name.out" 2>&1 || rc=$?
    { grep '^DIFF ' "$dir/$name.out" || true; } | sort >"$dir/$name.diff"
    echo "$rc" >"$dir/$name.rc"
}

fail() {
    echo "FAIL $1: $2"
    sed 's/^/     | /' "$dir/$1.out"
    fails=$((fails + 1))
}

# expect <fault> <verdict, a regex> <new DIFF lines, a regex for all of them,
# sorted and joined with ';'> <check.sh options...>
expect() {
    local fault=$1 verdict=$2 want=$3 new
    shift 3
    run "$fault" --fault "$fault" "$@"
    new=$(comm -13 "$dir/none.diff" "$dir/$fault.diff" | paste -sd ';')
    if [ "$(cat "$dir/$fault.rc")" -ne 1 ]; then
        fail "$fault" "check.sh exits $(cat "$dir/$fault.rc"), wanted 1"
    elif ! grep -qE "^  $backend +FAIL $verdict" "$dir/$fault.out"; then
        fail "$fault" "no verdict '$verdict'"
    elif ! [[ $new =~ ^$want$ ]]; then
        fail "$fault" "new DIFF lines '$new', wanted '$want'"
    else
        echo "ok   $fault: $(sed -nE "s/^  $backend +//p" "$dir/$fault.out"): $new"
    fi
}

run none
# Without a fault the image has to run to its end, or the rest proves nothing.
if ! grep -qE "^  $backend +(PASS|FAIL output differs from the host's)$" "$dir/none.out"; then
    fail none "the image without a fault does not run to its end"
    exit 1
fi
if [ "$(cat "$dir/none.rc")" -eq 0 ]; then
    echo "ok   no fault: check.sh passes"
else
    echo "note: check.sh already fails without a fault; only additional DIFF lines count below"
fi

fields='ok=[01] sum=[0-9a-f]{8} lit=(-|[0-9]+)'
no_end='DIFF target: no END line'
expect panic 'panic ' "$no_end;DIFF target: panic: PANIC .*"
expect trap 'trap \(' "$no_end;DIFF target: panic: PANIC trap mcause=0x2 .*"
# The host needs milliseconds, but a loaded machine may need seconds. If the
# limit cut the scenarios short, there would be more DIFF lines than this one.
expect hang 'timeout after 10 s' "$no_end" --timeout 10
expect sum "output differs" "DIFF [a-z0-9_]+: target: $fields host: $fields"
# With a single scenario in the library none is left.
expect missing "output differs" \
    "DIFF END count: target=[0-9]+ host=[0-9]+;DIFF [a-z0-9_]+: missing in the target output \(host: $fields\)(;DIFF target: no scenarios)?"

if [ "$fails" -ne 0 ]; then
    echo "== $fails fault(s) not found as they should be"
    exit 1
fi
echo "== check.sh finds every fault"
