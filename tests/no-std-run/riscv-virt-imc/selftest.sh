#!/usr/bin/env bash
# Proves with real images that check.sh passes without a fault, that it fails on
# a panic, a trap, a hang, a changed checksum and a missing scenario and names
# each of them, and that it does not run a program of an earlier build.
#
# Usage: selftest.sh [<backend>]      (default: floating-point)
#
# Each fault is a crate feature of ../riscv-virt that is off by default. The
# cases with an earlier build are tried on a copy of the sources under target/.
#
# Everything this script writes itself is in target/selftest/<backend>/, so
# self-tests for different backends can be started side by side. check.sh holds
# one lock for this directory, so their checks here take turns. Do not start two
# for the same backend at once.
set -euo pipefail
export LC_ALL=C
unset CDPATH

here=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
backend=${1:-floating-point}
case $backend in
    floating-point | libm-math | fixed-point | integer-math | cordic-math) ;;
    *)
        echo "selftest.sh: unknown backend '$backend'" >&2
        exit 2
        ;;
esac
dir=$here/target/selftest/$backend
mkdir -p "$dir"
fails=0
check=$here/check.sh

# run <name> [<check.sh options>...]: runs $check and leaves its output and exit
# status in $dir/<name>.*
run() {
    local name=$1 rc=0
    shift
    bash "$check" "$@" "$backend" >"$dir/$name.out" 2>&1 || rc=$?
    echo "$rc" >"$dir/$name.rc"
}

fail() {
    echo "FAIL $1: $2"
    sed 's/^/     | /' "$dir/$1.out"
    fails=$((fails + 1))
}

# verdict <name>: the backend's line of the summary, without the name.
verdict() { sed -nE "s/^  $backend +//p" "$dir/$1.out"; }

# failed <name> <verdict, a regex>: the run ended with status 1 and this verdict.
# A build error has another verdict, so it does not count.
failed() {
    if [ "$(cat "$dir/$1.rc")" -ne 1 ]; then
        fail "$1" "check.sh exits $(cat "$dir/$1.rc"), wanted 1"
        return 1
    elif ! grep -qE "^  $backend +FAIL $2" "$dir/$1.out"; then
        fail "$1" "no verdict '$2'"
        return 1
    fi
}

# passed <name>
passed() {
    if [ "$(cat "$dir/$1.rc")" -ne 0 ] || [ "$(verdict "$1")" != PASS ]; then
        fail "$1" "check.sh exits $(cat "$dir/$1.rc"), wanted 0 and PASS"
        return 1
    fi
    echo "ok   $1: PASS"
}

# expect <fault> <verdict, a regex> <DIFF lines, a regex for all of them, sorted
# and joined with ';'> [<check.sh options>...]
expect() {
    local fault=$1 want_verdict=$2 want=$3 diff
    shift 3
    run "$fault" --fault "$fault" "$@"
    diff=$({ grep '^DIFF ' "$dir/$fault.out" || true; } | sort | paste -sd ';')
    failed "$fault" "$want_verdict" || return 0
    if ! [[ $diff =~ ^$want$ ]]; then
        fail "$fault" "DIFF lines '$diff', wanted '$want'"
    else
        echo "ok   $fault: $(verdict "$fault"): $diff"
    fi
}

run none
# Without a pass the image with a fault would prove nothing.
if ! passed none; then
    exit 1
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
# the repository and has its own tests/no-std-run, which these cases change.
root=$(cd "$here/../../.." && pwd)
tree=$dir/tree
lib=$tree/tests/no-std-run
virt=$lib/riscv-virt
imc=$lib/riscv-virt-imc
rm -rf "${tree:?}"
mkdir -p "$virt" "$imc"
for e in "$root"/* "$root"/tests/*; do
    case ${e#"$root"/} in
        target | tests | tests/no-std-run) ;;
        *) ln -s "$e" "$tree/${e#"$root"/}" ;;
    esac
done
for e in Cargo.toml Cargo.lock compare.sh scenarios.txt src; do
    cp -R "$here/../$e" "$lib/"
done
for e in "$here"/../riscv-virt/*; do
    [ "${e##*/}" = target ] || cp -R "$e" "$virt/"
done
for e in "$here"/*; do
    [ "${e##*/}" = target ] || cp -R "$e" "$imc/"
done

# QEMU stays where the runs above found or put it.
export CONNECTED_DEPS_DIR=${CONNECTED_DEPS_DIR:-$here/target}
check=$imc/check.sh

# Puts an image and a host program into the copy's target directory, with build
# settings of the caller that would move them or break the build.
CARGO_TARGET_DIR=$dir/elsewhere CARGO_BUILD_TARGET=no-such-target \
    RUSTFLAGS=--no-such-flag run caller-env
if ! passed caller-env; then
    exit 1
fi

# The image gets another name: the build succeeds, but there is no new image.
cp "$virt/Cargo.toml" "$dir/Cargo.toml.orig"
sed -i '/^\[\[bin\]\]/,/^path/s/^name = .*/name = "renamed"/' "$virt/Cargo.toml"
grep -qx 'name = "renamed"' "$virt/Cargo.toml"
run old-image
if failed old-image 'the build did not make both programs'; then
    echo "ok   old-image: $(verdict old-image)"
fi
cp "$dir/Cargo.toml.orig" "$virt/Cargo.toml"

# The host program now prints nothing, and a configuration sets build.target,
# which moves what is built without --target.
echo 'fn main() {}' >"$lib/src/bin/host.rs"
mkdir "$tree/.cargo"
printf '[build]\ntarget = "%s"\n' "$(cd "$here" && rustc -vV | sed -n 's/^host: //p')" \
    >"$tree/.cargo/config.toml"
run old-host
# An empty host.out: it was the new program that ran.
if failed old-host 'output differs'; then
    if [ -s "$imc/target/$backend/host.out" ]; then
        fail old-host "the host program of the earlier build ran"
    else
        echo "ok   old-host: $(verdict old-host)"
    fi
fi

if [ "$fails" -ne 0 ]; then
    echo "== $fails case(s) not as they should be"
    exit 1
fi
echo "== check.sh passes and fails as it should"
