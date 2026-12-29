#!/usr/bin/env bash
# Proves that check.sh fails, each time for the right reason. With real images
# on QEMU: a changed checksum, a missing scenario, a panic, a stack overflow, a
# hang and a failed build. With a stand-in for QEMU: a lockup that does not end
# QEMU. With edited outputs of a good run: what else check.sh refuses.
#
#   tests/no-std-run/m0-real/selftest.sh [backend]      (default: integer-math)
#
# It builds in selftest/ under check.sh's target directory, so it does not
# disturb a check. A second self-test waits for the first one. The unchanged
# image has to pass first.
#
# Exit status: 0 every fault was found, 1 otherwise.
set -euo pipefail
export LC_ALL=C

here=$(CDPATH='' cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
check=$here/check.sh
backend=${1:-integer-math}
work=${CARGO_TARGET_DIR:-$here/target}
[[ $work == /* ]] || work=$PWD/$work
work=$work/selftest
unset M0REAL_SELFTEST JOBS

mkdir -p "$work"
exec 9>"$work/selftest.lock"
flock 9
tmp=$work/tmp
rm -rf "$tmp"
mkdir "$tmp"

# expect <label> <exit status> <output> <text...>: check.sh must have exited
# with 1 and printed a DIFF line that starts with each text.
expect() {
    local label=$1 rc=$2 out=$3 text ok=1
    shift 3
    [ "$rc" = 1 ] || ok=0
    for text in "$@"; do
        if ! awk -v t="DIFF $text" 'index($0, t) == 1 { f = 1 } END { exit !f }' "$out"; then
            echo "     no line: DIFF $text"
            ok=0
        fi
    done
    if [ "$ok" -eq 1 ]; then
        echo "ok   $label: check.sh exit 1, DIFF $1"
    else
        echo "FAIL $label: check.sh exit $rc"
        sed 's/^/     | /' "$out"
    fi
}

# image <lane> <fault> <timeout> <text...>: a check of an image with a fault.
image() {
    local lane=$1 fault=$2 limit=$3 rc=0
    shift 3
    CARGO_TARGET_DIR=$work/$lane M0REAL_SELFTEST=$fault QEMU_TIMEOUT=$limit \
        "$check" "$backend" >"$tmp/$fault" 2>&1 || rc=$?
    expect "$fault" "$rc" "$tmp/$fault" "$@"
}

# The first scenario of the list, which the checksum and missing images change.
name=$(awk 'NF == 1 { print $1; exit }' "$here/scenarios.txt")

# Each lane has its own target directory, and its checks run one after another.
lane1() {
    local rc=0
    CARGO_TARGET_DIR=$work/lane1 "$check" "$backend" >"$tmp/clean" 2>&1 || rc=$?
    if [ "$rc" -ne 0 ]; then
        echo "FAIL unchanged image: check.sh exit $rc"
        sed 's/^/     | /' "$tmp/clean"
        return
    fi
    echo "ok   unchanged image: check.sh exit 0"
    cp "$work/lane1/out/$backend/target.txt" "$work/lane1/out/$backend/host.txt" "$tmp"
    edits
    # There is no such feature, so cargo fails, with the programs of the last
    # check left in place. They must not be used.
    image lane1 build-fail 120 "$backend: the build failed"
    if grep '^MATCH' "$tmp/build-fail"; then
        echo "FAIL build-fail: old programs were compared"
    fi
}

lane2() {
    image lane2 checksum 120 "$name: target: ok=1 sum="
    image lane2 missing 120 "$name: missing in the target output"
    image lane2 panic 120 "target: panic: PANIC at src/main.rs:" \
        "$backend: QEMU ended with exit status 1"
}

lane3() {
    local rc=0 start
    image lane3 overflow 120 "$backend: Lockup"
    image lane3 hang 5 "$backend: timeout: QEMU did not end within 5 s" "target: no END line"
    # QEMU may not exit after a lockup. A stand-in that says Lockup and stays
    # must be stopped at once, long before the timeout.
    cat >"$tmp/stuck-qemu" <<'STUCK'
#!/usr/bin/env bash
case "$*" in
    "-machine help") echo "microbit             stand-in" ;;
    --version) echo "stand-in for a QEMU that stays after a lockup" ;;
    *)
        echo "qemu: fatal: Lockup: can't escalate 3 to HardFault" >&2
        exec sleep 900
        ;;
esac
STUCK
    chmod +x "$tmp/stuck-qemu"
    start=$SECONDS
    CARGO_TARGET_DIR=$work/lane3 QEMU_SYSTEM_ARM=$tmp/stuck-qemu QEMU_TIMEOUT=600 \
        "$check" "$backend" >"$tmp/stuck" 2>&1 || rc=$?
    # The time includes the build; only a wait for the timeout gets this long.
    [ $((SECONDS - start)) -lt 600 ] || rc="$rc after the timeout"
    expect "lockup that does not end QEMU" "$rc" "$tmp/stuck" "$backend: Lockup"
}

# edit <label> <sed script for the target> <the same for the host> <text...>
edit() {
    local label=$1 rc=0
    sed "$2" "$tmp/target.txt" >"$tmp/target.edit"
    sed "$3" "$tmp/host.txt" >"$tmp/host.edit"
    shift 3
    "$check" --judge "$backend" "$tmp/target.edit" "$tmp/host.edit" >"$tmp/edit" 2>&1 || rc=$?
    if [ "$#" -gt 0 ]; then
        expect "$label" "$rc" "$tmp/edit" "$@"
    elif [ "$rc" -eq 0 ]; then
        echo "ok   $label: check.sh exit 0"
    else
        echo "FAIL $label: check.sh exit $rc"
    fi
}

edits() {
    local other=fixed-point n all s
    [ "$backend" != "$other" ] || other=libm-math
    n=$(grep -c '^RUN ' "$tmp/target.txt")
    all=$(grep -c '^RUN ' "$tmp/host.txt")
    edit "unchanged outputs" '' ''
    s="/ name=$name /s/lit=.*/lit=0/"
    edit "empty picture on both sides" "$s" "$s" "$backend: target drew an empty picture"
    s="/ name=$name /s/ok=1/ok=0/"
    edit "failed draw on both sides" "$s" "$s" "$name: failed on both sides"
    s="s/^BEGIN .*/BEGIN backend=$other/"
    edit "other backend on both sides" "$s" "$s" \
        "$backend: target output has no line" "$backend: host output has no line"
    s="/ name=$name /d;s/^END .*/END count="
    edit "scenario lost on both sides" "$s$((n - 1))/" "$s$((all - 1))/" \
        "$name: required, but not in the host output"
    edit "scenario that is not listed" "s/ name=$name / name=not_listed /" '' \
        "not_listed: not in the host output"
    edit "target output without END" '/^END /d' '' "target: no END line"
    edit "host output without END" '' '/^END /d' \
        "$backend: the output of the host program is not complete"
}

for lane in lane1 lane2 lane3; do
    "$lane" >"$tmp/$lane.log" 2>&1 &
    # A lane keeps more than one core busy while it builds.
    [ "$(nproc)" -ge 3 ] || wait
done
wait
cat "$tmp"/lane?.log

# A lane that died leaves lines out.
passed=$(cat "$tmp"/lane?.log | grep -c '^ok ' || true)
if grep -q '^FAIL ' "$tmp"/lane?.log || [ "$passed" -ne 16 ]; then
    echo "== the self-test failed: $passed of 16 cases ok"
    exit 1
fi
echo "== all $passed cases ok"
