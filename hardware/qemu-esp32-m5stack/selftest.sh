#!/usr/bin/env bash
# Proves that check.sh fails when it should.
#
#   QEMU_XTENSA=<qemu-system-xtensa> selftest.sh
#   selftest.sh --no-build
#
# Logs: the host reference of this commit, unchanged (must pass) and edited.
# Serial session: a stand-in for QEMU that prints those logs, or stops, so no
# emulator is needed for these cases.
# Build: check.sh without the patch, in the real QEMU, must fail because READY
# is missing while the firmware has the start-up fault; if it passes, the crate
# was fixed and the case is reported as SKIP. --no-build leaves this case out
# (no esp toolchain or QEMU needed then).
set -euo pipefail

here=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
root=$(cd "$here/../.." && pwd)

build_case=1
case ${1:-} in
'') ;;
--no-build) build_case=0 ;;
*)
    echo "usage: selftest.sh [--no-build]" >&2
    exit 2
    ;;
esac
if [ "$build_case" = 1 ] && [ -z "${QEMU_XTENSA:-}" ]; then
    echo "selftest.sh: set QEMU_XTENSA, or pass --no-build" >&2
    exit 2
fi

mkdir -p "$here/target"
tmp=$(mktemp -d "$here/target/selftest.XXXXXX")
trap 'rm -rf "$tmp"' EXIT

failures=0

# expect <name> <exit status> <pattern in the output> <command...>
expect() {
    local name=$1 want=$2 pattern=$3 rc=0
    shift 3
    "$@" >"$tmp/out" 2>&1 || rc=$?
    if [ "$rc" = "$want" ] && grep -q -- "$pattern" "$tmp/out"; then
        echo "ok   $name"
    else
        echo "FAIL $name: exit $rc (want $want), pattern '$pattern'"
        sed 's/^/     | /' "$tmp/out"
        failures=$((failures + 1))
    fi
}

cargo run -q --manifest-path "$root/hardware/chart-bench/Cargo.toml" \
    --example reference -- m5stack-core-basic >"$tmp/good"
[ "$(grep -c '^RUN ' "$tmp/good")" -ge 3 ] || {
    echo "selftest.sh: the host reference has fewer than 3 RUN lines" >&2
    exit 2
}

# ----------------------------------------------------------------- edited logs

check=$here/check.sh

# edited <name> <sed script>: writes $tmp/<name> and requires a change.
edited() {
    sed "$2" "$tmp/good" >"$tmp/$1"
    if cmp -s "$tmp/good" "$tmp/$1"; then
        echo "selftest.sh: the edit '$1' changed nothing" >&2
        exit 2
    fi
}

edited checksum '0,/^RUN /s/ draw=[0-9a-f]*/ draw=00000000/'
edited not-ok '0,/^RUN /s/ ok=1/ ok=0/'
edited missing-line '0,/^RUN /{/^RUN /d}'
edited no-runs '/^RUN /d'
edited panic '0,/^RUN /s/^RUN .*/PANIC src\/main.rs:1/'
edited no-ready '/^READY /d'
edited no-end '/^END$/d'

expect "host reference passes" 0 '^PASS' "$check" --log "$tmp/good"
expect "changed checksum" 1 '^DIFF .* draw=00000000/' "$check" --log "$tmp/checksum"
expect "draw not ok" 1 '^DIFF .* ok=0/1' "$check" --log "$tmp/not-ok"
expect "missing RUN line" 1 '^MISSING ' "$check" --log "$tmp/missing-line"
expect "no RUN line" 1 'ERROR the log has no RUN line' "$check" --log "$tmp/no-runs"
expect "PANIC line" 1 '^FAIL: PANIC' "$check" --log "$tmp/panic"
expect "no READY" 1 '^FAIL: READY is missing' "$check" --log "$tmp/no-ready"
expect "no END" 1 '^FAIL: END is missing' "$check" --log "$tmp/no-end"

# -------------------------------------------------------------- serial session

# Prints $FAKE_BOOT, waits for one command, prints $FAKE_REPLY, then idles.
cat >"$tmp/fake-qemu" <<'EOF'
#!/usr/bin/env bash
if [ "${1:-}" = --version ]; then
    echo "stand-in for QEMU"
    exit 0
fi
cat "$FAKE_BOOT"
[ -n "${FAKE_EXIT:-}" ] && exit 1
read -r cmd
[ "$cmd" = std ] && cat "$FAKE_REPLY"
exec sleep 60
EOF
chmod +x "$tmp/fake-qemu"
: >"$tmp/image"
grep '^READY ' "$tmp/good" | sed 's/$/\r/' >"$tmp/boot"
grep -v '^READY ' "$tmp/good" | sed 's/$/\r/' >"$tmp/reply"
grep -v '^END' "$tmp/reply" >"$tmp/reply-cut"
: >"$tmp/silent"
printf 'PANIC src/main.rs:1\r\n' >"$tmp/boot-panic"

# session <boot file> <reply file> [<exit early>]
session() {
    env QEMU_XTENSA="$tmp/fake-qemu" FAKE_BOOT="$tmp/$1" FAKE_REPLY="$tmp/$2" FAKE_EXIT="${3:-}" \
        BOOT_TIMEOUT=3 CMD_TIMEOUT=3 "$check" --image "$tmp/image"
}

expect "session passes" 0 '^PASS' session boot reply
expect "timeout before READY" 1 'timeout: nothing after 3s' session silent reply
expect "no READY in a session" 1 '^FAIL: READY is missing' session silent reply
expect "timeout before END" 1 'timeout: nothing after 3s' session boot reply-cut
expect "no END in a session" 1 '^FAIL: END is missing' session boot silent
expect "PANIC at boot" 1 '^FAIL: PANIC' session boot-panic reply
expect "QEMU ends early" 1 'QEMU ended early' session silent reply early

# ----------------------------------------------------------- unpatched build

if [ "$build_case" = 1 ]; then
    rc=0
    "$check" >"$tmp/out" 2>&1 || rc=$?
    if [ "$rc" = 1 ] && grep -q '^FAIL: READY is missing' "$tmp/out"; then
        echo "ok   unpatched firmware: READY is missing"
    elif [ "$rc" = 0 ]; then
        echo "SKIP unpatched firmware starts: the crate or toolchain no longer has the fault"
    else
        echo "FAIL unpatched firmware: exit $rc, expected 'READY is missing' or a pass"
        sed 's/^/     | /' "$tmp/out"
        failures=$((failures + 1))
    fi
else
    echo "SKIP unpatched firmware (--no-build)"
fi

if [ "$failures" != 0 ]; then
    echo "selftest.sh: $failures case(s) failed" >&2
    exit 1
fi
echo "selftest.sh: all cases passed"
