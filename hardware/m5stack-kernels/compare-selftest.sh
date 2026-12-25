#!/usr/bin/env bash
# Self-test of compare.sh: no board, no emulator, no toolchain. The fixture log
# is built from expected.txt, so it stays right when the values change.
#
#   bash hardware/m5stack-kernels/compare-selftest.sh
set -euo pipefail

here=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
tmp=$(mktemp -d "${TMPDIR:-$here}/kernels-selftest.XXXXXX")
trap 'rm -rf "$tmp"' EXIT
failed=0

# A serial log as the firmware writes it: CR LF, boot text, one run of each
# variant, and a chart scenario whose RUN line is not a kernel.
{
    printf 'I (31) boot: Loaded app from partition at offset 0x10000\n'
    printf 'READY board=m5stack-core-basic backend=floating-point\n'
    printf 'OK scn=k_sqrt\nEND\n'
    grep '^scn=' "$here/expected.txt" |
        awk '{ sub(/^scn=/, "RUN scn="); sub(/ fnv=/, " i=0 us=" NR * 7 " fnv="); print }'
    printf 'RUN scn=line platform=- renderer=- i=0 us=5 fnv=00000000\nEND n=1\n'
} | sed 's/$/\r/' >"$tmp/good.log"

# The line of one variant, to edit.
sqrt='^RUN scn=k_sqrt platform=native renderer=- '

# expect <name> <exit code> <extended regex in the output> <args of compare.sh>
expect() {
    local name=$1 code=$2 pattern=$3 out rc=0
    shift 3
    out=$(bash "$here/compare.sh" "$@" 2>&1) || rc=$?
    if [ "$rc" = "$code" ] && grep -qE -- "$pattern" <<<"$out"; then
        echo "ok   $name"
    else
        echo "FAIL $name: exit $rc (want $code), pattern '$pattern', output:"
        printf '%s\n' "$out"
        failed=1
    fi
}

expect "good log" 0 '^kernels: 17 match, 0 bad \(0 missing\)$' "$tmp/good.log"

sed "/$sqrt/s/fnv=[0-9a-f]*/fnv=deadbeef/" "$tmp/good.log" >"$tmp/changed.log"
expect "changed fnv" 1 '^DIFF scn=k_sqrt platform=native renderer=- fnv=deadbeef ' "$tmp/changed.log"
expect "changed fnv, summary" 1 '^kernels: 16 match, 1 bad \(0 missing\)$' "$tmp/changed.log"

sed "/$sqrt/d" "$tmp/good.log" >"$tmp/missing.log"
expect "missing variant" 1 '^MISSING scn=k_sqrt platform=native renderer=-$' "$tmp/missing.log"
expect "missing variant, summary" 1 '^kernels: 16 match, 1 bad \(1 missing\)$' "$tmp/missing.log"

# Two repeats of which one differs, in either order.
{ cat "$tmp/good.log"; grep "$sqrt" "$tmp/changed.log"; } >"$tmp/second.log"
expect "second repeat differs" 1 '\(1 of 2 runs differ\)' "$tmp/second.log"
{ cat "$tmp/changed.log"; grep "$sqrt" "$tmp/good.log"; } >"$tmp/first.log"
expect "first repeat differs" 1 '\(1 of 2 runs differ\)' "$tmp/first.log"

sed 's/backend=floating-point/backend=libm-math/' "$tmp/good.log" >"$tmp/backend.log"
expect "other backend" 2 'backend=libm-math' "$tmp/backend.log"

sed '/^READY /d' "$tmp/good.log" >"$tmp/noready.log"
expect "no READY line" 0 'warning: no READY line' "$tmp/noready.log"

{ cat "$tmp/good.log"; echo 'RUN scn=k_new platform=native renderer=- i=0 us=1 fnv=00000000'; } >"$tmp/unknown.log"
expect "unknown variant" 1 '^UNKNOWN scn=k_new ' "$tmp/unknown.log"

# Shell syntax in a field stays text.
sed "/$sqrt/s|fnv=[0-9a-f]*|fnv=a[\$(touch\${IFS}$tmp/pwned)]|" "$tmp/good.log" >"$tmp/hostile.log"
expect "hostile field" 1 '^DIFF scn=k_sqrt ' "$tmp/hostile.log"
if [ -e "$tmp/pwned" ]; then
    echo "FAIL hostile field: text from the log was executed"
    failed=1
fi

expect "no argument" 2 'usage:'
expect "two arguments" 2 'usage:' "$tmp/good.log" "$tmp/good.log"
expect "no such file" 2 'cannot read' "$tmp/absent.log"
expect "a directory" 2 'cannot read' "$tmp"

if [ "$failed" != 0 ]; then
    echo "compare-selftest: FAILED"
    exit 1
fi
echo "compare-selftest: all passed"
