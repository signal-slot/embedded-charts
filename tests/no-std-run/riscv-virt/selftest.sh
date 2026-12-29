#!/usr/bin/env bash
# Proves with real images that check.sh fails on a panic, a trap, a hang, a
# changed checksum and a missing scenario, and that it names each of them; and
# that it does not run an image or a host program of an earlier build.
#
# Usage: selftest.sh [<backend>]      (default: floating-point)
#
# Each fault is a crate feature that is off by default (src/fault.rs). The run
# without a fault comes first: every fault must add its own DIFF lines to those
# of that run, and nothing else, so a real difference does not disturb the test.
# The old build products are tried on a copy of the sources under target/.
set -euo pipefail
export LC_ALL=C
unset CDPATH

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

# ------------------------------------------------------- old build products

# A build can succeed and put the new program elsewhere. The program of the
# build before is then still in target/ and must not be run. The copy links to
# the library and has its own tests/no-std-run, which these cases change.
root=$(cd "$here/../../.." && pwd)
tree=$dir/tree
lib=$tree/tests/no-std-run
virt=$lib/riscv-virt
rm -rf "${tree:?}"
mkdir -p "$virt"
for e in "$root"/* "$root"/tests/*; do
    case ${e#"$root"/} in
        target | tests | tests/no-std-run) ;;
        *) ln -s "$e" "$tree/${e#"$root"/}" ;;
    esac
done
# No target/ tree of the library or of a sibling: they are large, and another
# check may be deleting files in them.
tar -C "$here/.." --exclude=target --exclude=./riscv-virt -cf - . | tar -C "$lib" -xf -
for e in "$here"/*; do
    [ "${e##*/}" = target ] || cp -R "$e" "$virt/"
done

# run_copy <name>: like run, with the copy's check.sh. QEMU stays where the
# runs above found or put it.
run_copy() {
    local rc=0
    CONNECTED_DEPS_DIR=${CONNECTED_DEPS_DIR:-$here/target} \
        bash "$virt/check.sh" "$backend" >"$dir/$1.out" 2>&1 || rc=$?
    echo "$rc" >"$dir/$1.rc"
}

# expect_copy <name> <verdict, a regex> [<command that must succeed>...]
expect_copy() {
    local name=$1 verdict=$2
    shift 2
    run_copy "$name"
    if [ "$(cat "$dir/$name.rc")" -ne 1 ]; then
        fail "$name" "check.sh exits $(cat "$dir/$name.rc"), wanted 1"
    elif ! grep -qE "^  $backend +FAIL $verdict" "$dir/$name.out"; then
        fail "$name" "no verdict '$verdict'"
    elif [ "$#" -gt 0 ] && ! "$@"; then
        fail "$name" "not true: $*"
    else
        echo "ok   $name: $(sed -nE "s/^  $backend +//p" "$dir/$name.out")"
    fi
}

# Puts an image and a host program into the copy's target directory.
run_copy copy
if ! grep -qE "^  $backend +(PASS|FAIL output differs from the host's)$" "$dir/copy.out"; then
    fail copy "the copy does not run to its end"
    exit 1
fi

# The image gets another name: there is none to run.
cp "$virt/Cargo.toml" "$dir/Cargo.toml.orig"
sed -i '/^\[\[bin\]\]/,/^path/s/^name = .*/name = "renamed"/' "$virt/Cargo.toml"
grep -qx 'name = "renamed"' "$virt/Cargo.toml"
expect_copy old-image 'QEMU error'
cp "$dir/Cargo.toml.orig" "$virt/Cargo.toml"

# The host program now prints nothing, and a configuration sets build.target,
# which moves what is built without --target.
echo 'fn main() {}' >"$lib/src/bin/host.rs"
mkdir "$tree/.cargo"
printf '[build]\ntarget = "%s"\n' "$(cd "$here" && rustc -vV | sed -n 's/^host: //p')" \
    >"$tree/.cargo/config.toml"
# An empty host.out: it was the new program that ran.
expect_copy old-host 'output differs' test ! -s "$virt/target/$backend/host.out"

if [ "$fails" -ne 0 ]; then
    echo "== $fails fault(s) not found as they should be"
    exit 1
fi
echo "== check.sh finds every fault"
