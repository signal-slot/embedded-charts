#!/usr/bin/env bash
# Shows that check.sh fails when it should. It runs check.sh once for a real
# emulator log, then compares edited copies of that log and of expected.txt.
# Needs what check.sh needs. Exit status: 0 all cases behave, 1 one does not,
# 2 a tool is missing.
set -euo pipefail

here=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT

echo "== real run"
rc=0
LOG=$tmp/log "$here/check.sh" >"$tmp/out" 2>&1 || rc=$?
if [ "$rc" -ne 0 ]; then
    cat "$tmp/out"
    echo "check-selftest.sh: check.sh itself fails (exit $rc)" >&2
    exit "$rc"
fi

failed=0

# expect STATUS TEXT NAME COMMAND...: COMMAND must exit with STATUS and print
# TEXT.
expect() {
    local want=$1 text=$2 name=$3 rc=0
    shift 3
    "$@" >"$tmp/out" 2>&1 || rc=$?
    if [ "$rc" -eq "$want" ] && grep -qF -- "$text" "$tmp/out"; then
        echo "ok   $name"
    else
        echo "FAIL $name: exit $rc, wanted $want and '$text'"
        tail -n 20 "$tmp/out"
        failed=1
    fi
}

# edited FILE SED-SCRIPT OUTPUT: a changed copy; the script must change it.
edited() {
    sed "$2" "$1" >"$3"
    if cmp -s "$1" "$3"; then
        echo "check-selftest.sh: '$2' changes nothing in $1" >&2
        exit 1
    fi
}

check=$here/check.sh
exp=$here/expected.txt

expect 0 "all 10 variants match" "saved log" "$check" --compare "$tmp/log"

edited "$exp" 's/^\(k_sin sin on\) 25296c42 /\1 25296c43 /' "$tmp/exp"
expect 1 "DIFF k_sin sin=on: run i=0" "edited expected fnv" \
    "$check" --compare "$tmp/log" "$tmp/exp"

edited "$exp" 's/^\(k_rect rect off f989beb3\) 864$/\1 865/' "$tmp/exp"
expect 1 "DIFF k_rect rect=off: run i=0" "edited expected lit" \
    "$check" --compare "$tmp/log" "$tmp/exp"

edited "$tmp/log" '/^RUN scn=k_cos .*cos=on .* i=7 /d' "$tmp/bad"
expect 1 "DIFF k_cos cos=on: missing run" "one missing run" "$check" --compare "$tmp/bad"

edited "$tmp/log" '/^RUN scn=k_rect .*rect=on /d' "$tmp/bad"
expect 1 "DIFF k_rect rect=on: missing run" "missing variant" "$check" --compare "$tmp/bad"

edited "$tmp/log" '/^RUN scn=k_line .* i=3 /p' "$tmp/bad"
expect 1 "DIFF extra run" "repeated run" "$check" --compare "$tmp/bad"

edited "$tmp/log" 's/^\(RUN scn=k_line .*\) i=24 \(.*\)$/&\n\1 i=25 \2/' "$tmp/bad"
expect 1 "DIFF extra run" "26th run" "$check" --compare "$tmp/bad"

for word in "ERR draw failed" "PANIC" "HARDFAULT pc=00000000"; do
    edited "$tmp/log" "\$a $word" "$tmp/bad"
    expect 1 "DIFF the log has: $word" "${word%% *} in the log" "$check" --compare "$tmp/bad"
done

edited "$tmp/log" '/^# commands done$/d' "$tmp/bad"
expect 1 "did not finish" "unfinished log" "$check" --compare "$tmp/bad"

printf '#!/bin/sh\nexit 1\n' >"$tmp/qemu-fails"
printf '#!/bin/sh\nexec sleep 30\n' >"$tmp/qemu-hangs"
chmod +x "$tmp/qemu-fails" "$tmp/qemu-hangs"
expect 1 "QEMU failed (exit 1)" "QEMU failure" env QEMU="$tmp/qemu-fails" "$check"
expect 1 "QEMU timed out" "timeout" env QEMU="$tmp/qemu-hangs" QEMU_TIMEOUT=1 "$check"
expect 2 "no-such-qemu not found" "missing tool" env QEMU=no-such-qemu "$check"

if [ "$failed" -ne 0 ]; then
    echo "== selftest failed" >&2
    exit 1
fi
echo "== all cases behave"
