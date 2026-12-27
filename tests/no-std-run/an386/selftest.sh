#!/usr/bin/env bash
# The part of `check.sh selftest` that the image's selftest-* features cannot
# reach: faults in the tree, in the build and in the caller's surroundings.
# Each case runs check.sh, floating-point only, on a copy of the tree and
# compares its exit status and output. `check.sh selftest` runs this; it can
# also be run by itself.
#
# Environment: AN386_TARGET_DIR (as for check.sh; the copy and its builds go
# below it), CHECK (the check.sh to test, default the one beside this file).
# Other variables are passed on to check.sh.
set -euo pipefail

unset CARGO_BUILD_TARGET RUSTFLAGS CARGO_ENCODED_RUSTFLAGS CDPATH

here=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
root=$(cd "$here/../../.." && pwd)
work=${AN386_TARGET_DIR:-$here/target}
[[ $work == /* ]] || work="$PWD/$work"
script=${CHECK:-$here/check.sh}
[[ $script == /* ]] || script="$PWD/$script"

tree="$work/selftest-tree"
dir=tests/no-std-run/an386
image_main=$dir/src/main.rs
reference=hardware/chart-bench/examples/reference.rs
host_triple=$(cd "$here" && rustc -vV | sed -n 's/^host: //p')

# A fresh copy. Fresh file times make cargo rebuild what a case had changed.
copy_tree() {
    rm -rf "$tree"
    mkdir -p "$tree"
    (cd "$root" && tar -cf - --exclude=target Cargo.toml src examples benches \
        hardware/chart-bench hardware/frdm-mcxa153/.cargo "$dir") |
        tar -xmf - -C "$tree"
    cp "$script" "$tree/$dir/check.sh"
}

# Every case shares one build directory, so what an earlier case built is
# still there for a later one, as in a directory that is used again.
export AN386_TARGET_DIR="$work/selftest-build"

status=0
# expect <name> <exit status> <pattern> <directory> <command>...
expect() {
    local name=$1 want_rc=$2 want=$3 from=$4 out rc=0
    shift 4
    out=$(cd "$from" && "$@" 2>&1) || rc=$?
    if [ "$rc" -eq "$want_rc" ] && grep -qE "$want" <<<"$out"; then
        echo "SELFTEST PASS $name"
    else
        echo "SELFTEST FAIL $name: expected exit $want_rc and /$want/, got exit $rc"
        grep -E -m7 '^(check\.sh|error|FAIL|DIFF |     (qemu|host): |== )|No such file' <<<"$out" || true
        status=1
    fi
}

check=(bash "$tree/$dir/check.sh" floating-point)
ok='== all backends match'

# The tree as it is, from several places and environments. The first case also
# leaves the image and host program that the later cases must not reuse.
copy_tree
expect "started from /" 0 "$ok" / "${check[@]}"
expect "started from hardware/frdm-mcxa153" 0 "$ok" "$tree/hardware/frdm-mcxa153" "${check[@]}"
expect "RUSTFLAGS is ignored" 0 "$ok" / env RUSTFLAGS=--selftest-bogus "${check[@]}"
expect "CARGO_ENCODED_RUSTFLAGS is ignored" 0 "$ok" / \
    env CARGO_ENCODED_RUSTFLAGS=--selftest-bogus "${check[@]}"
expect "CDPATH is ignored" 0 "$ok" "$tree" env CDPATH="$tree" bash "$dir/check.sh" floating-point

# The build succeeds but puts the image under another name.
sed -i '/^\[\[bin\]\]$/,/^path = /s/^name = .*/name = "renamed"/' "$tree/$dir/Cargo.toml"
expect "old image, new one built elsewhere" 1 'the image build left no' / "${check[@]}"

# A host program that now prints nothing, with each way of moving Cargo's
# output away from where an earlier build left the working one.
copy_tree
echo 'fn main() {}' >"$tree/$reference"
expect "old host program, CARGO_BUILD_TARGET set" 1 'host: <missing line>' / \
    env CARGO_BUILD_TARGET="$host_triple" "${check[@]}"
mkdir -p "$tree/.cargo"
printf '[build]\ntarget = "%s"\n' "$host_triple" >"$tree/.cargo/config.toml"
# From the copy's root, so that cargo reads this file from there too.
expect "old host program, build.target configured" 1 'host: <missing line>' "$tree" "${check[@]}"

# Commands gone from the image's list: neither side draws them.
copy_tree
sed -i '/b"run kind=pie/d' "$tree/$image_main"
expect "commands deleted" 1 'RUN lines compared, at least' / "${check[@]}"

# Every draw fails, in the image and on the host alike.
copy_tree
sed -i 's/if ok { b" ok=1" }/if ok \&\& false { b" ok=1" }/' "$tree/hardware/chart-bench/src/run.rs"
if grep -q 'ok && false' "$tree/hardware/chart-bench/src/run.rs"; then
    expect "every draw reports ok=0" 1 'the draw failed on both sides' / "${check[@]}"
else
    echo "SELFTEST FAIL every draw reports ok=0: chart-bench's src/run.rs no longer has the line to break"
    status=1
fi

rm -rf "$tree"
exit "$status"
