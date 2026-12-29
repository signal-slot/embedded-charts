#!/usr/bin/env bash
# Proves with real ARMv7-M images on QEMU that check.sh fails on a panic, a
# hang, a changed checksum, a missing scenario, a host program left from an
# earlier build and an image left from before its binary was renamed, each for
# the right reason.
#
#   tests/no-std-run/an385-v7m/selftest.sh [backend]      (default: integer-math)
#
# The faults are those of the ../an385 image (its selftest-* features).
# A clean run comes first. It must pass, and what a faulty image is expected to
# print must not be in it already. The two old-program cases change a copy of
# the sources under target/, never the checked-out files.
set -euo pipefail
export LC_ALL=C
unset CDPATH

here=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
backend=${1:-integer-math}
repo=$(cd "$here/../../.." && pwd)
tmp=$(mktemp -d "${TMPDIR:-/tmp}/an385-v7m-selftest.XXXXXX")
# The copy gets builds of its own, so it lives under target/, not in $tmp.
mkdir -p "$here/target"
copy=$(mktemp -d "$here/target/selftest-copy.XXXXXX")
trap 'rm -rf "$tmp" "$copy"' EXIT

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
AN385_SELFTEST='' "$here/check.sh" "$backend" >"$tmp/clean" 2>&1 || rc=$?
if [ "$rc" -ne 0 ] || ! grep -q '^END count=' "$clean"; then
    sed 's/^/     | /' "$tmp/clean"
    echo "FAIL the clean image did not pass (check.sh exit $rc)"
    exit 1
fi
echo "ok   clean image passes"

# The first scenario, which the checksum and missing images change.
first=$(grep -m 1 '^RUN ' "$clean")
name=${first#RUN name=}
name=${name%% *}
sum=${first#* sum=}
sum=${sum%% *}
if [ "${sum:0:1}" = 0 ]; then bad=1${sum:1}; else bad=0${sum:1}; fi

# expect <fault> <timeout> <text...>: check.sh must exit with 1 and print a DIFF
# line that starts with each text, which the clean run did not print. $script is
# the check.sh that runs, and $label names the case if it is not an image fault.
script=$here/check.sh
label=
expect() {
    local fault=$1 limit=$2 rc=0 text ok=1
    shift 2
    AN385_SELFTEST=$fault QEMU_TIMEOUT=$limit "$script" "$backend" >"$tmp/out" 2>&1 || rc=$?
    [ "$rc" -eq 1 ] || ok=0
    for text in "$@"; do
        if ! has "$text" "$tmp/out" || has "$text" "$tmp/clean"; then
            echo "     no new line: DIFF $text"
            ok=0
        fi
    done
    if [ "$ok" -eq 1 ]; then
        echo "ok   ${label:-$fault}: check.sh exit 1, DIFF $1"
    else
        fail "${label:-$fault}: check.sh exit $rc"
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

# A copy of what the builds read, without any target/ directory, and one run in
# it so that an image and a host program are there to be left over.
(cd "$repo" && tar -cf - --exclude=target Cargo.toml src examples benches tests/no-std-run) |
    tar -xf - -C "$copy"
script=$copy/tests/no-std-run/an385-v7m/check.sh
# If QEMU had to be unpacked into target/deps, the copy uses the same one.
export CONNECTED_DEPS_DIR=${CONNECTED_DEPS_DIR:-$here/../an385/target/deps}
rc=0
AN385_SELFTEST='' "$script" "$backend" >"$tmp/copy" 2>&1 || rc=$?
copy_log=$copy/tests/no-std-run/an385-v7m/target/$backend/target.txt
if [ "$rc" -ne 0 ] || ! grep -q '^END count=' "$copy_log"; then
    sed 's/^/     | /' "$tmp/copy"
    echo "FAIL the clean run in the copy did not pass"
    exit 1
fi

# A cargo that succeeds but puts the new host program elsewhere.
mkdir "$tmp/bin"
cat >"$tmp/bin/cargo" <<'EOF'
#!/usr/bin/env bash
args=("$@")
if [[ " $* " == *" --bin host "* ]]; then
    for i in "${!args[@]}"; do
        [ "${args[i]}" != --target-dir ] || args[i + 1]=$SELFTEST_ELSEWHERE
    done
fi
exec "$SELFTEST_CARGO" "${args[@]}"
EOF
chmod +x "$tmp/bin/cargo"
real_cargo=$(command -v cargo)
label='old host program'
PATH=$tmp/bin:$PATH SELFTEST_CARGO=$real_cargo SELFTEST_ELSEWHERE=$copy/elsewhere \
    expect '' 60 "$backend: the build did not make the host program"

# The binary gets another name, so the build no longer writes the old image.
printf '\n[[bin]]\nname = "renamed"\npath = "src/main.rs"\n' >>"$copy/tests/no-std-run/an385/Cargo.toml"
label='old image, renamed binary'
expect '' 60 "$backend: the build did not make the image"
# check.sh removes the log of the run before, so a log means that QEMU ran.
if [ -e "$copy_log" ]; then
    fail "old image, renamed binary: QEMU ran"
fi

if [ "$fails" -ne 0 ]; then
    echo "== $fails check(s) failed"
    exit 1
fi
echo "== all checks passed"
