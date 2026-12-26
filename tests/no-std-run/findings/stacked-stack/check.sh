#!/usr/bin/env bash
# Runs animated and stacked charts in the real 16 KiB of RAM of QEMU's microbit
# machine (a Cortex-M0 model), compares the pictures with a host build of the
# same commit, and measures what the two patches of this directory save.
#
#   check.sh [backend...]      maths backends for the 16 KiB example
#                              (default: floating-point; "all" for all five)
#
# The other images use the floating-point backend. The library is only read; the
# patches are applied to copies under target/check. If a patch is already in the
# library, it is taken out of the copy that is measured without it.
#
# Environment: QEMU_TIMEOUT (seconds for one run, default 30), QEMU_SYSTEM_ARM.
#
# Exit status:
#   0  the example runs in 16 KiB, all pictures and values are the host's, the
#      trap image overflows, and each patch saves what README.md says
#   1  one of these is not so
#   2  wrong usage, or a tool is missing
#   3  build error, or a patch no longer applies
set -Eeuo pipefail
export LC_ALL=C CARGO_TERM_COLOR=never
trap 'echo "check.sh: line $LINENO failed" >&2; exit 1' ERR
# QEMU aborts on a locked-up processor; leave no core file.
ulimit -c 0

here=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
root=$(cd "$here/../../../.." && pwd)
target=thumbv6m-none-eabi
all=(floating-point libm-math fixed-point integer-math cordic-math)
declare -A types=(
    [floating-point]=FloatingPointBackend
    [libm-math]=LibmBackend
    [fixed-point]=FixedPointBackend
    [integer-math]=IntegerBackend
    [cordic-math]=CordicBackend
)
patch_a=01-series-clone-in-place.patch
patch_c=02-cumulative-in-place.patch
# Least saving in bytes that counts, a little below one series of 256 points
# and one layer of 256 values.
least_a=1900
least_c=900
# The runs that each image must print.
example_runs="fill_states animated_line_0 animated_line_40 animated_line_100 stacked_areas"
stacked_runs="fill_stack stacked_bars stacked_lines"
all_runs="$example_runs init_write init_insert insert_filled $stacked_runs series_value_at \
line_value_at stacked_bars_on_stack cumulative stacked_clone stacked_value_at"

die() {
    echo "check.sh: $*" >&2
    exit 2
}

backends=("$@")
[ $# -gt 0 ] || backends=(floating-point)
[ "$*" != all ] || backends=("${all[@]}")
for b in "${backends[@]}"; do
    [ -n "${types[$b]:-}" ] || die "unknown backend '$b' (${all[*]}, or all)"
done
limit=${QEMU_TIMEOUT:-30}
[[ $limit =~ ^[1-9][0-9]*$ ]] || die "QEMU_TIMEOUT is not a positive number"
for tool in cargo git flock; do
    command -v "$tool" >/dev/null || die "$tool not found"
done
arm=${QEMU_SYSTEM_ARM:-qemu-system-arm}
"$arm" -machine help 2>/dev/null | grep '^microbit ' >/dev/null ||
    die "$arm does not run or has no microbit machine (Debian/Ubuntu: qemu-system-arm)"

# Settings from outside that would change what is built.
unset CARGO_BUILD_TARGET CARGO_TARGET_DIR RUSTFLAGS CARGO_ENCODED_RUSTFLAGS \
    CARGO_BUILD_RUSTFLAGS CARGO_PROFILE_RELEASE_OPT_LEVEL CARGO_PROFILE_RELEASE_LTO

mkdir -p "$here/target"
exec 9>"$here/target/lock"
flock -n 9 || die "another check runs in this directory"
# No program or output of an earlier run is used; cargo's own trees are kept.
out=$here/target/check
rm -rf "${here:?}/target/check"
mkdir -p "$out"

# in_copy <tree> <git apply arguments>: git must not take the copy for a part of
# the repository around it, or it would skip the patch silently.
in_copy() {
    local tree=$1
    shift
    (cd "$out/$tree" && GIT_CEILING_DIRECTORIES=$out git apply "$@")
}

# The library without the patches, with the crate at its usual place in it.
mkdir -p "$out/plain/${here#"$root"/}"
# Cargo does not read a manifest whose benches are missing.
cp -r "$root/src" "$root/benches" "$root/Cargo.toml" "$out/plain"
cp -r "$here"/{Cargo.toml,Cargo.lock,build.rs,memory-*.x,src} "$out/plain/${here#"$root"/}"
for p in "$patch_a" "$patch_c"; do
    if in_copy plain --check "$here/$p" 2>"$out/apply.log"; then
        echo "PATCH $p: applies"
    elif in_copy plain --reverse "$here/$p" 2>/dev/null; then
        echo "PATCH $p: already in the library, taken out for the comparison"
    else
        cat "$out/apply.log"
        echo "check.sh: $p no longer applies" >&2
        exit 3
    fi
done
cp -r "$out/plain" "$out/A"
cp -r "$out/plain" "$out/C"
in_copy A "$here/$patch_a"
in_copy C "$here/$patch_c"

# build <name> <crate directory> <features> <cargo arguments>: leaves the
# program as $out/<name>.
build() {
    local name=$1 dir=$2 features=$3 tree program
    shift 3
    tree=$here/target/image program=$tree/$target/release/stacked-stack
    if [[ $name == host-* ]]; then
        tree=$here/target/host program=$tree/debug/stacked-stack
    fi
    if ! (cd "$dir" && cargo build --locked --no-default-features --features "$features" \
        --target-dir "$tree" "$@") >"$out/$name.log" 2>&1; then
        cat "$out/$name.log"
        echo "check.sh: build error ($name)" >&2
        return 3
    fi
    cp "$program" "$out/$name"
}

build_images() {
    local b v image=(--release --target "$target")
    for b in "${backends[@]}"; do
        build "example-$b" "$here" "$b" "${image[@]}" || return
    done
    build stacked "$here" floating-point,image-24k "${image[@]}" || return
    build trap "$here" floating-point,image-24k-trap "${image[@]}" || return
    for v in plain A C; do
        build "measure-$v" "$out/$v/${here#"$root"/}" floating-point,image-256k "${image[@]}" ||
            return
    done
}

build_hosts() {
    local b
    for b in floating-point "${backends[@]}"; do
        [ -e "$out/host-$b" ] || build "host-$b" "$here" "$b" || return
    done
}

trap - ERR
build_hosts &
hosts=$!
failed=0
build_images || failed=1
wait "$hosts" || failed=1
[ "$failed" -eq 0 ] || exit 3

# run <name> <RAM in bytes>: output in <name>.txt, how it ended in $ended. QEMU
# may stay alive after a stack overflow, so the text `Lockup` ends the run.
run() {
    local file=$out/$1.txt pid deadline
    : >"$file"
    "$arm" -machine microbit -global "nrf51-soc.sram-size=$2" \
        -display none -serial none -monitor none \
        -semihosting-config enable=on,target=native -kernel "$out/$1" \
        </dev/null >"$file" 2>&1 9>&- &
    pid=$!
    deadline=$((SECONDS + limit))
    ended=
    while [ -z "$ended" ]; do
        if grep -q Lockup "$file"; then
            ended="stack overflow (Lockup)"
            kill -KILL "$pid" 2>/dev/null || true
        elif ! kill -0 "$pid" 2>/dev/null; then
            ended=exited
        elif [ "$SECONDS" -ge "$deadline" ]; then
            ended="timeout after $limit s"
            kill -KILL "$pid" 2>/dev/null || true
        else
            sleep 0.1
        fi
    done
    if wait "$pid" 2>/dev/null; then
        [ "$ended" != exited ] || ended=ok
    elif grep -q Lockup "$file"; then
        ended="stack overflow (Lockup)"
    elif [ "$ended" = exited ]; then
        ended="QEMU or the image failed"
    fi
}

status=0
bad() {
    echo "DIFF $*"
    status=1
}

# field <file> <run> <field>
field() {
    sed -n "s/^RUN name=$2 .*$3=\([^ ]*\).*/\1/p" "$out/$1.txt"
}

# compare <image> <backend> <RAM> <runs>: runs the image; every run must be
# there, have succeeded and give the host's checksum and pixel count.
compare() {
    local name=$1 backend=$2 r q h
    run "$name" "$3"
    if [ "$ended" != ok ]; then
        cat "$out/$name.txt"
        bad "$name: $ended"
        return 0
    fi
    for r in $name host-$backend; do
        grep -qx "BACKEND ${types[$backend]}" "$out/$r.txt" || bad "$r: not built with $backend"
    done
    for r in $4; do
        q=$(sed -n "s/^RUN \(name=$r .*\) stack=.*/\1/p" "$out/$name.txt")
        h=$(sed -n "s/^RUN \(name=$r .*\) stack=.*/\1/p" "$out/host-$backend.txt")
        if [ -z "$q" ] || [ "$q" != "$h" ] || [[ $q != *" ok=1 "* ]]; then
            bad "$name: $r"
            echo "     qemu: ${q:-missing}"
            echo "     host: ${h:-missing}"
        else
            echo "MATCH $name $q stack=$(field "$name" "$r" stack)"
        fi
    done
    grep '^SIZE' "$out/$name.txt" | sed "s/ / $name /" || bad "$name: no SIZE line"
}

for f in "$out"/host-*.log; do
    f=${f%.log}
    timeout "$limit" "$f" >"$f.txt" 2>&1 || bad "${f##*/}: the host program failed"
done

echo "== The example in the machine's own 16 KiB"
for b in "${backends[@]}"; do
    compare "example-$b" "$b" 16384 "$example_runs"
done

echo "== The library's stacked charts, data in a static, 24 KiB"
compare stacked floating-point 24576 "$stacked_runs"

echo "== The initialisation trap, 24 KiB"
run trap 24576
if [ "$ended" = "stack overflow (Lockup)" ]; then
    echo "OVERFLOW trap: insert_filled needs more than the stack of the 24 KiB image"
else
    cat "$out/trap.txt"
    bad "trap: $ended, but a stack overflow was expected"
fi

echo "== Every case, enlarged RAM (256 KiB)"
for v in plain A C; do
    compare "measure-$v" floating-point 262144 "$all_runs" >"$out/compare-$v.txt"
    # Same results in all three; the stack is in the table below.
    grep -v '^MATCH\|^SIZE' "$out/compare-$v.txt" || true
    echo "MATCH measure-$v: $(grep -c '^MATCH' "$out/compare-$v.txt" || true) of $(wc -w <<<"$all_runs") runs"
done
echo
printf '%-22s %9s %9s %9s   (peak stack in bytes)\n' case unpatched "patch A" "patch C"
for r in $all_runs; do
    printf '%-22s %9s %9s %9s\n' "$r" "$(field measure-plain "$r" stack)" \
        "$(field measure-A "$r" stack)" "$(field measure-C "$r" stack)"
done
echo

# saving <patch> <measured tree> <run> <least>
saving() {
    local before after
    before=$(field measure-plain "$3" stack)
    after=$(field "measure-$2" "$3" stack)
    if [ -z "$before" ] || [ -z "$after" ]; then
        bad "patch $2: $3 was not measured"
    elif [ $((before - after)) -lt "$4" ]; then
        bad "patch $2: $3 needs $before B without and $after B with it; expected $4 B less"
    else
        echo "SAVING patch $2: $3 needs $before B without and $after B with it: $((before - after)) B less"
    fi
}
saving "$patch_a" A series_value_at "$least_a"
saving "$patch_c" C cumulative "$least_c"

if [ "$status" -eq 0 ]; then
    echo "== passed"
else
    echo "== failed" >&2
fi
exit "$status"
