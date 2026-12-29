#!/usr/bin/env bash
# Proves with real images on QEMU that check.sh fails on a panic, a timeout, a
# changed checksum, a missing scenario, an empty frame, a failed build, a build
# or espflash that leaves no new file and a missing QEMU, each for the right
# reason.
#
#   tests/no-std-run/esp32/selftest.sh [backend]      (default: integer-math)
#
# A clean run comes first. It need not pass (a real difference is check.sh's
# to report), but it must be complete, and what a faulty image is expected to
# print must not be in it already. Needs what check.sh needs.
set -euo pipefail
export LC_ALL=C
unset CDPATH

here=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
backend=${1:-integer-math}
mkdir -p "$here/target"
tmp=$(mktemp -d "${TMPDIR:-$here/target}/esp32-selftest.XXXXXX")
trap 'rm -rf "$tmp"' EXIT

fails=0
fail() {
    echo "FAIL $*"
    fails=$((fails + 1))
}

# The clean image, built without any selftest feature.
rc=0
clean=$here/target/$backend/target.txt
# check.sh can fail before it removes the log of an earlier run.
rm -f "$clean"
ESP32_SELFTEST='' "$here/check.sh" "$backend" >"$tmp/clean" 2>&1 || rc=$?
if [ "$rc" -gt 1 ] || ! grep -q '^END count=' "$clean"; then
    sed 's/^/     | /' "$tmp/clean"
    echo "FAIL the clean image did not run to its end (check.sh exit $rc)"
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

# has <text> <file>: a line of the file starts with "DIFF <text>".
has() {
    local line
    while IFS= read -r line; do
        [[ $line != "DIFF $1"* ]] || return 0
    done <"$2"
    return 1
}

# expect <label> <fault> <timeout> <text...>: check.sh must exit with 1 and print
# a DIFF line that starts with each text, which the clean run did not print.
expect() {
    local label=$1 fault=$2 limit=$3 rc=0 text ok=1
    shift 3
    ESP32_SELFTEST=$fault QEMU_TIMEOUT=$limit "$here/check.sh" "$backend" >"$tmp/out" 2>&1 || rc=$?
    [ "$rc" -eq 1 ] || ok=0
    for text in "$@"; do
        if ! has "$text" "$tmp/out" || has "$text" "$tmp/clean"; then
            echo "     no new line: DIFF $text"
            ok=0
        fi
    done
    if [ "$ok" -eq 1 ]; then
        echo "ok   $label: check.sh exit 1, DIFF $1"
    else
        fail "$label: check.sh exit $rc"
        sed 's/^/     | /' "$tmp/out"
    fi
}

expect 'changed checksum' checksum 60 "$name: target: ok=1 sum=$bad "
expect 'missing scenario' missing 60 "$name: missing in the target output"
expect 'empty frame' empty 60 "target: empty frame: RUN name=selftest_empty "
expect panic panic 60 "$backend: the image panicked" "target: panic: PANIC "
# The image never returns from its second scenario.
expect timeout hang 15 "$backend: timeout: no END line within 15 s" "target: no END line"
expect 'failed build' build 60 "$backend: the build failed (image)"

# Tools that succeed without writing anything: the files of the run before must
# not be used in their place.
real_cargo=$(command -v cargo)
mkdir "$tmp/cargo" "$tmp/espflash"
cat >"$tmp/cargo/cargo" <<'STUB'
#!/usr/bin/env bash
[[ " $* " == *" --bin host "* ]] || exit 0
exec "$SELFTEST_CARGO" "$@"
STUB
printf '#!/bin/sh\nexit 0\n' >"$tmp/espflash/espflash"
chmod +x "$tmp/cargo/cargo" "$tmp/espflash/espflash"
PATH=$tmp/cargo:$PATH SELFTEST_CARGO=$real_cargo \
    expect 'old ELF' '' 60 "$backend: the build did not make the ELF"
PATH=$tmp/espflash:$PATH \
    expect 'old flash image' '' 60 "$backend: espflash did not make the flash image"

rc=0
QEMU_XTENSA=$tmp/no-such-qemu "$here/check.sh" "$backend" >"$tmp/out" 2>&1 || rc=$?
if [ "$rc" -eq 2 ] && ! grep -q '^PASS' "$tmp/out"; then
    echo "ok   missing QEMU: check.sh exit 2, no PASS"
else
    fail "missing QEMU: check.sh exit $rc"
    sed 's/^/     | /' "$tmp/out"
fi

if [ "$fails" -ne 0 ]; then
    echo "== $fails check(s) failed"
    exit 1
fi
echo "== all checks passed"
