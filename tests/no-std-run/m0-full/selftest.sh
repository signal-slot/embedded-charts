#!/usr/bin/env bash
# Proves with real images on QEMU that check.sh fails on a changed checksum, a
# missing scenario, a panic, a lockup and a hang, and also on no scenario, a
# missing END line, a wrong backend and a failed build, each for the right
# reason.
#
#   tests/no-std-run/m0-full/selftest.sh [backend]      (default: integer-math)
#
# A clean run comes first. It need not pass (a real difference is check.sh's to
# report), but it must be complete, and what a faulty image is expected to print
# must not be in it already.
set -euo pipefail
export LC_ALL=C

here=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
backend=${1:-integer-math}
work=${CARGO_TARGET_DIR:-$here/target}
[[ $work == /* ]] || work=$PWD/$work
export CARGO_TARGET_DIR=$work
mkdir -p "$work"
tmp=$(mktemp -d "${TMPDIR:-$work}/m0-full-selftest.XXXXXX")
trap 'rm -rf "$tmp"' EXIT

# Two checks at once would overwrite each other's programs and logs.
exec 9>"$work/m0-full.lock"
flock 9
export M0FULL_LOCKED=1

fails=0

rc=0
M0FULL_SELFTEST='' "$here/check.sh" "$backend" >"$tmp/clean" 2>&1 || rc=$?
clean=$work/$backend/target.txt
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

# has <text> <file>: a line of the file starts with "DIFF <text>".
has() {
    local line
    while IFS= read -r line; do
        [[ $line != "DIFF $1"* ]] || return 0
    done <"$2"
    return 1
}

# judge <label> <exit status> <text...>: check.sh must have exited with 1 and
# printed a DIFF line that starts with each text, which the clean run did not.
judge() {
    local label=$1 rc=$2 text ok=1
    shift 2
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
        echo "FAIL $label: check.sh exit $rc"
        sed 's/^/     | /' "$tmp/out"
        fails=$((fails + 1))
    fi
}

# expect <fault> <timeout> <text...>
expect() {
    local fault=$1 limit=$2 rc=0
    shift 2
    M0FULL_SELFTEST=$fault QEMU_TIMEOUT=$limit "$here/check.sh" "$backend" >"$tmp/out" 2>&1 || rc=$?
    judge "$fault" "$rc" "$@"
}

expect checksum 120 "$name: target: ok=1 sum=$bad "
expect missing 120 "$name: missing in the target output"
expect panic 120 "target: panic: PANIC at src/main.rs:" "$backend: QEMU ended with exit status 1"
expect lockup 120 "$backend: Lockup"
expect hang 5 "$backend: timeout: QEMU did not end within 5 s" "target: no END line"
expect empty 120 "target: no scenarios"
expect no-end 120 "target: no END line"
expect backend 120 "$backend: target output has no line 'BEGIN backend=$backend'"

# A failed build must not fall back to the programs of the last run. There is no
# such feature, so cargo fails, with an image and a host program left in place.
mkdir -p "$work/selftest-$backend/image-tree/thumbv6m-none-eabi/release"
cp "$work/$backend/image-tree/thumbv6m-none-eabi/release/m0-full" \
    "$work/selftest-$backend/image-tree/thumbv6m-none-eabi/release/m0-full"
expect build-fail 120 "$backend: the build failed"

# QEMU may not exit after a lockup. A stand-in that says Lockup and stays must
# be stopped at once, long before the timeout.
cat >"$tmp/stuck-qemu" <<'STUCK'
#!/usr/bin/env bash
case "$*" in
    "-machine help") echo "microbit             stand-in" ;;
    --version) echo "stand-in for a QEMU that stays after a lockup" ;;
    *)
        echo "qemu: fatal: Lockup: can't escalate 3 to HardFault" >&2
        exec sleep 600
        ;;
esac
STUCK
chmod +x "$tmp/stuck-qemu"
rc=0
start=$SECONDS
M0FULL_SELFTEST=lockup QEMU_SYSTEM_ARM=$tmp/stuck-qemu QEMU_TIMEOUT=300 \
    "$here/check.sh" "$backend" >"$tmp/out" 2>&1 || rc=$?
# The time includes the build; only a wait for the timeout gets this long.
if [ $((SECONDS - start)) -ge 240 ]; then
    echo "     waited $((SECONDS - start)) s"
    rc=timeout
fi
judge "lockup without exit" "$rc" "$backend: Lockup"

if [ "$fails" -ne 0 ]; then
    echo "== $fails check(s) failed"
    exit 1
fi
echo "== all checks passed"
