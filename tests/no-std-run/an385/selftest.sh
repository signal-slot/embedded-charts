#!/usr/bin/env bash
# Proves with real images on QEMU that check.sh fails on a panic, a hang, a
# changed checksum and a missing scenario, each for the right reason.
#
#   tests/no-std-run/an385/selftest.sh [backend]      (default: integer-math)
#
# A clean run comes first. It need not pass (a real difference is check.sh's
# to report), but it must be complete, and what a faulty image is expected to
# print must not be in it already.
set -euo pipefail
export LC_ALL=C

here=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
backend=${1:-integer-math}
tmp=$(mktemp -d "${TMPDIR:-/tmp}/an385-selftest.XXXXXX")
trap 'rm -rf "$tmp"' EXIT

fails=0
fail() {
    echo "FAIL $*"
    fails=$((fails + 1))
}

# The clean image, built without any selftest feature.
rc=0
AN385_SELFTEST='' "$here/check.sh" "$backend" >"$tmp/clean" 2>&1 || rc=$?
clean=$here/target/$backend/target.txt
if [ "$rc" -gt 1 ] || ! grep -q '^END count=' "$clean"; then
    sed 's/^/     | /' "$tmp/clean"
    echo "FAIL the clean image did not run to its end"
    exit 1
fi
echo "ok   clean image runs to its end (check.sh exit $rc)"

# The first scenario, which the checksum and missing images change.
first=$(grep -m 1 '^RUN ' "$clean")
name=${first#RUN name=}
name=${name%% *}
sum=${first#* sum=}
sum=${sum%% *}
if [ "${sum:0:1}" = 0 ]; then bad=1${sum:1}; else bad=0${sum:1}; fi

# expect <fault> <timeout> <text...>: check.sh must exit with 1 and print a DIFF
# line that starts with each text, which the clean run did not print.
expect() {
    local fault=$1 limit=$2 rc=0 text ok=1
    shift 2
    AN385_SELFTEST=$fault QEMU_TIMEOUT=$limit "$here/check.sh" "$backend" >"$tmp/out" 2>&1 || rc=$?
    [ "$rc" -eq 1 ] || ok=0
    for text in "$@"; do
        if ! has "$text" "$tmp/out" || has "$text" "$tmp/clean"; then
            echo "     no new line: DIFF $text"
            ok=0
        fi
    done
    if [ "$ok" -eq 1 ]; then
        echo "ok   $fault: check.sh exit 1, DIFF $1"
    else
        fail "$fault: check.sh exit $rc"
        sed 's/^/     | /' "$tmp/out"
    fi
}

# has <text> <file>: a line of the file starts with "DIFF <text>".
has() {
    local line
    while IFS= read -r line; do
        [[ $line != "DIFF $1"* ]] || return 0
    done <"$2"
    return 1
}

expect panic 60 "target: panic: PANIC at src/main.rs:" "$backend: QEMU ended with exit status 1"
expect hang 5 "$backend: timeout: QEMU did not end within 5 s" "target: no END line"
expect checksum 60 "$name: target: ok=1 sum=$bad "
expect missing 60 "$name: missing in the target output"

if [ "$fails" -ne 0 ]; then
    echo "== $fails check(s) failed"
    exit 1
fi
echo "== all checks passed"
