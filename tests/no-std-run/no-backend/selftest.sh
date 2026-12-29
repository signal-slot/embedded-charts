#!/usr/bin/env bash
# Proves with real builds and QEMU that check.sh fails, each time for the right
# reason, on: a changed checksum, a missing scenario, a panic, a timeout and an
# image left from an earlier build.
#
#   tests/no-std-run/no-backend/selftest.sh
set -euo pipefail
export LC_ALL=C

here=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
mkdir -p "$here/target"
tmp=$(mktemp -d "${TMPDIR:-$here/target}/no-backend-selftest.XXXXXX")
trap 'rm -rf "$tmp"' EXIT
# check.sh turns Ctrl-C into a normal exit, so bash would go on without this.
trap 'exit 130' INT

# Two checks at once would overwrite each other's programs and logs.
exec 9>"$here/target/check.lock"
flock 9
export NOBACKEND_LOCKED=1

fails=0

# A clean run must pass, or the failures below would prove nothing.
if ! NOBACKEND_SELFTEST='' "$here/check.sh" >"$tmp/clean" 2>&1; then
    sed 's/^/     | /' "$tmp/clean"
    echo "FAIL the clean run does not pass"
    exit 1
fi
echo "ok   clean run passes"

# verdict <fault> <exit status> <text...>: check.sh must have exited with 1 and
# printed a line starting with each text.
verdict() {
    local fault=$1 rc=$2 text line found ok=1
    shift 2
    [ "$rc" -eq 1 ] || ok=0
    for text in "$@"; do
        found=0
        while IFS= read -r line; do
            [[ $line != "$text"* ]] || found=1
        done <"$tmp/out"
        if [ "$found" -eq 0 ]; then
            echo "     no line: $text"
            ok=0
        fi
    done
    if [ "$ok" -eq 1 ]; then
        echo "ok   $fault: check.sh exit 1, $1"
    else
        echo "FAIL $fault: check.sh exit $rc"
        sed 's/^/     | /' "$tmp/out"
        fails=$((fails + 1))
    fi
}

# inject <fault> <timeout> <text...>: a run with a faulty image.
inject() {
    local fault=$1 limit=$2 rc=0
    shift 2
    NOBACKEND_SELFTEST=$fault QEMU_TIMEOUT=$limit "$here/check.sh" >"$tmp/out" 2>&1 || rc=$?
    verdict "$fault" "$rc" "$@"
}

# The image puts each fault at its third scenario, `curve`.
inject checksum 120 "DIFF curve: target: ok=1 sum="
inject missing 120 "DIFF curve: missing in the target output"
inject panic 120 "DIFF target: panic: PANIC" "DIFF QEMU ended with exit status 1"
inject hang 5 "DIFF timeout: QEMU did not end within 5 s"

# An image from an earlier build: the clean run again leaves one, then a cargo
# that reports success for the image build without building anything.
NOBACKEND_SELFTEST='' "$here/check.sh" >"$tmp/clean" 2>&1
image=$here/target/thumbv6m-none-eabi/release/image
if [ ! -f "$image" ]; then
    echo "FAIL stale: there is no earlier image to leave behind"
    exit 1
fi
real_cargo=$(command -v cargo)
mkdir "$tmp/bin"
cat >"$tmp/bin/cargo" <<SHIM
#!/usr/bin/env bash
if [ "\$1" = build ] && [[ " \$* " == *" --bin image "* ]]; then
    exit 0
fi
exec "$real_cargo" "\$@"
SHIM
chmod +x "$tmp/bin/cargo"
rc=0
PATH="$tmp/bin:$PATH" NOBACKEND_SELFTEST='' "$here/check.sh" >"$tmp/out" 2>&1 || rc=$?
verdict stale "$rc" "DIFF the build left no $image"

if [ "$fails" -ne 0 ]; then
    echo "== $fails check(s) failed"
    exit 1
fi
echo "== all checks passed"
