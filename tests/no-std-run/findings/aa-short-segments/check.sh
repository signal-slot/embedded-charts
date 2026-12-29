#!/usr/bin/env bash
# Shows that anti-aliased lines have dimmed pixels where their segments are
# shorter than the line is wide, that the patch of this directory repairs it,
# and what the patch costs. The images are thumbv6m-none-eabi (Cortex-M0) code
# on QEMU mps2-an385, which is a Cortex-M3. That is not an on-board result.
#
#   check.sh [<commit>]
#
# <commit> is the library to check (default: the current files of the tree that
# holds this directory). It is copied twice, and one copy gets the patch that
# fits: aa-short-segments.patch or aa-short-segments.on-line-branch.patch. The
# tree itself is only read. The regression test always comes from the first
# patch, unless the library has it already.
#
# Scratch files go to a new directory under $TMPDIR, else (also if that is /tmp)
# under target/ here, which is removed at the end; two runs do not disturb each
# other. RUN_TIMEOUT: seconds for one program (default 120). QEMU_SYSTEM_ARM:
# another qemu-system-arm.
#
# Exit status:
#   0  the fix is already in src/: the regression test passes without a patch
#   1  the fault is there, and the patch repairs it
#   2  wrong usage, or a tool is missing
#   3  build error
#   4  a program timed out
#   5  unexpected result: no patch applies or it does not help, a picture
#      differs between host and emulator or is missing, instructions are not
#      counted right, or a step of this script failed
set -Eeuo pipefail
export LC_ALL=C CARGO_TERM_COLOR=never
trap 'echo "check.sh: line $LINENO failed" >&2; exit 5' ERR

here=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
crate=tests/no-std-run/findings/aa-short-segments
main_patch=aa-short-segments.patch
line_branch_patch=aa-short-segments.on-line-branch.patch
test_name=aa_short_segments
target=thumbv6m-none-eabi
# Pictures of each image
declare -A pictures=([line]=12 [curve]=3)

die() {
    echo "check.sh: $*" >&2
    exit 2
}
unexpected() {
    echo "check.sh: UNEXPECTED: $*" >&2
    exit 5
}

case ${1-} in
    -h | --help)
        sed -n '2,/^set /{/^set /d;s/^# \{0,1\}//;p}' "${BASH_SOURCE[0]}"
        exit 0
        ;;
    -*) die "unknown option '$1'" ;;
esac
[ $# -le 1 ] || die "only one commit"
limit=${RUN_TIMEOUT:-120}
[[ $limit =~ ^[1-9][0-9]*$ ]] || die "RUN_TIMEOUT is not a positive number"

# find_tool <name>: from the system, else from rustup's llvm-tools
find_tool() {
    local name
    for name in "$1" "llvm-$1" "rust-$1"; do
        if command -v "$name"; then return; fi
    done
    name=$(find "$(rustc --print sysroot)" -name "llvm-$1" -type f | sed -n 1p)
    [ -n "$name" ] || return 1
    echo "$name"
}
for tool in cargo git tar timeout; do
    command -v "$tool" >/dev/null || die "$tool not found"
done
size=$(find_tool size) || die "no size (binutils, or rustup component add llvm-tools)"
qemu=${QEMU_SYSTEM_ARM:-qemu-system-arm}
"$qemu" -machine help 2>/dev/null | grep '^mps2-an385 ' >/dev/null ||
    die "$qemu does not run or has no mps2-an385 machine (Debian/Ubuntu: qemu-system-arm)"
libdir=$(rustc --print target-libdir --target "$target") || die "rustc has no target $target"
[ -d "$libdir" ] || die "no Rust target $target (rustup target add $target)"
host=$(rustc -vV | sed -n 's/^host: //p')
root=$(cd "$here/../../../.." && pwd)
rev=
if [ $# -eq 1 ]; then
    rev=$(git -C "$root" rev-parse --verify --quiet "$1^{commit}") || die "no commit '$1'"
fi

base=${TMPDIR:-$here/target}
case $(realpath -m "$base") in
    /tmp | /tmp/* | /var/tmp | /var/tmp/*) base=$here/target ;;
esac
mkdir -p "$base"
work=$(mktemp -d "$base/aa-short-segments.XXXXXX")
# shellcheck disable=SC2317 # called by the trap
cleanup() {
    local pids
    pids=$(jobs -p)
    # shellcheck disable=SC2086 # one word per process
    [ -z "$pids" ] || kill $pids 2>/dev/null || true
    wait
    rm -rf "${work:?}"
}
trap cleanup EXIT
trap 'exit 5' INT TERM

# Settings from outside that would change what is built or where
unset CARGO_BUILD_TARGET CARGO_TARGET_DIR RUSTFLAGS CARGO_ENCODED_RUSTFLAGS \
    CARGO_BUILD_RUSTFLAGS "${!CARGO_PROFILE_@}"

# in_copy <tree> <git apply arguments>: git must not take the copy for a part of
# the repository around it, or it would skip the patch silently.
in_copy() {
    local tree=$1
    shift
    (cd "$work/$tree" && GIT_CEILING_DIRECTORIES=$work git apply "$@") 2>>"$work/apply.log"
}

# Another commit may have other dependencies than the lock files here.
locked=()
if [ -n "$rev" ]; then
    echo "Library: commit $rev"
else
    echo "Library: $root, $(git -C "$root" describe --always --dirty 2>/dev/null || echo 'no commit')"
    locked=(--locked)
fi
for tree in without with; do
    mkdir "$work/$tree"
    if [ -n "$rev" ]; then
        git -C "$root" archive "$rev" | tar -x -C "$work/$tree"
    else
        # Without the build directories: this one lies inside tests/.
        tar -C "$root" -c --exclude=target --exclude=.git . | tar -x -C "$work/$tree"
    fi
    rm -rf "${work:?}/$tree/$crate"
    mkdir -p "$work/$tree/$crate"
    cp -r "$here"/{Cargo.toml,Cargo.lock,build.rs,memory.x,src} "$work/$tree/$crate"
    if [ ! -e "$work/$tree/tests/$test_name.rs" ]; then
        in_copy "$tree" --include="tests/$test_name.rs" "$here/$main_patch" || true
        [ -e "$work/$tree/tests/$test_name.rs" ] ||
            unexpected "no regression test in $main_patch: $(<"$work/apply.log")"
    fi
done
trees=(without with)
if in_copy with --exclude="tests/$test_name.rs" "$here/$main_patch"; then
    echo "Patch: $main_patch"
elif in_copy with "$here/$line_branch_patch"; then
    echo "Patch: $line_branch_patch"
else
    echo "Patch: none applies; the regression test decides whether src/ is fixed"
    trees=(without)
fi

# build <log> <cargo arguments>
build() {
    local log=$1
    shift
    if ! cargo "$@" >"$log" 2>&1; then
        cat "$log" >&2
        echo "check.sh: build error (${log##*/})" >&2
        exit 3
    fi
}

# limited <what> <command>: exit status of the command, but not of a timeout.
# Its callers send stderr to a file, so the message goes to the script's own.
exec 3>&2
limited() {
    local what=$1 rc=0
    shift
    timeout -k 5 "$limit" "$@" </dev/null || rc=$?
    if [ "$rc" -eq 124 ] || [ "$rc" -eq 137 ]; then
        echo "check.sh: timeout after $limit s ($what)" >&3
        exit 4
    fi
    return "$rc"
}

# The two trees share their build directories, so that the dependencies are built
# once. Cargo takes the two libraries for the same one and would not build the
# second, so what was built from the first is removed in between.

# forget <build directory>: run in a tree or in the crate of one
forget() {
    [ ! -d "$1" ] || build "$1.clean" clean --target-dir "$1" -p embedded-charts "${@:2}"
}

# regression: leaves the output of the test in <tree>.test. It is built in the
# crate of this directory: the library's own dev-dependencies take minutes and
# need SDL.
regression() {
    local tree program pids=() built=$work/target-test
    # Line tables are not needed, and take time.
    export CARGO_PROFILE_DEV_DEBUG=0
    for tree in "${trees[@]}"; do
        cd "$work/$tree/$crate"
        mkdir tests
        cp "$work/$tree/tests/$test_name.rs" tests
        forget "$built" -p aa-short-segments
        build "$work/$tree.test-build" test "${locked[@]}" --features anti-aliasing \
            --test "$test_name" --target-dir "$built" --no-run
        # Cargo names the program: "Executable tests/... (<path>)"
        program=$(sed -n 's/^ *Executable .*(\(.*\))$/\1/p' "$work/$tree.test-build")
        [ -f "$program" ] || unexpected "cargo did not name the regression test's program"
        mv "$program" "$work/$tree.test.elf"
        limited "$tree, regression test" "$work/$tree.test.elf" >"$work/$tree.test" 2>&1 &
        pids+=("$!")
    done
    # A failed test is a result, not an error here; a timeout is one.
    wait_for 101 "${pids[@]}"
}

# wait_for <status> <pid>...: every status but 0 and <status> is passed on
wait_for() {
    local also=$1 pid rc
    shift
    for pid in "$@"; do
        rc=0
        wait "$pid" || rc=$?
        if [ "$rc" -ne 0 ] && [ "$rc" -ne "$also" ]; then exit "$rc"; fi
    done
}

# emulate <tree> <image>: leaves its lines in <tree>.<image>
emulate() {
    local out=$work/$1.$2 rc=0
    # An instruction takes 2^6 ns of the emulated time; see src/main.rs.
    limited "$1, image $2" "$qemu" -machine mps2-an385 -nographic -monitor none \
        -serial none -icount shift=6 -semihosting-config enable=on,target=native \
        -kernel "$out.elf" >"$out" 2>&1 || rc=$?
    if [ "$rc" -ne 0 ]; then
        cat "$out" >&2
        unexpected "$1, image $2: exit status $rc"
    fi
}

# program <tree> <name> <triple> <cargo arguments>: leaves it in <tree>.<name>.elf
program() {
    local tree=$1 name=$2 triple=$3
    shift 3
    cd "$work/$tree/$crate"
    forget "$work/target-$name" -p aa-short-segments --release --target "$triple"
    build "$work/$tree.$name-build" build "${locked[@]}" --release --target "$triple" \
        --target-dir "$work/target-$name" "$@"
    mv "$work/target-$name/$triple/release/aa-short-segments" "$work/$tree.$name.elf"
}

# draw_host: leaves the lines of the host program in <tree>.host
draw_host() {
    local tree
    for tree in "${trees[@]}"; do
        program "$tree" host "$host"
        limited "$tree, host" "$work/$tree.host.elf" >"$work/$tree.host" 2>&1 ||
            unexpected "$tree, host program: $(tail -n 2 "$work/$tree.host")"
    done
}

# draw_image <image>
draw_image() {
    local tree pids=()
    for tree in "${trees[@]}"; do
        program "$tree" "$1" "$target" --no-default-features --features "$1"
        emulate "$tree" "$1" &
        pids+=("$!")
    done
    wait_for 0 "${pids[@]}"
}

pids=()
regression &
pids+=("$!")
draw_host &
pids+=("$!")
for image in line curve; do
    draw_image "$image" &
    pids+=("$!")
done
wait_for 0 "${pids[@]}"

# result <tree> <status> <passed> <failed>
result() {
    grep -q "^test result: $2\. $3 passed; $4 failed;" "$work/$1.test"
}
fixed=false
if result without ok 3 0; then
    fixed=true
    echo "Regression test without the patch: 3 passed. THE FIX IS ALREADY IN src/."
elif result without FAILED 0 3; then
    echo "Regression test without the patch: 3 failed"
else
    tail -n 20 "$work/without.test" >&2
    unexpected "the regression test should fail 3 times without the patch"
fi
if [ "$fixed" = false ]; then
    if [ "${#trees[@]}" -eq 1 ]; then
        cat "$work/apply.log" >&2
        unexpected "the fault is there, but no patch applies"
    fi
    if ! result with ok 3 0; then
        tail -n 20 "$work/with.test" >&2
        unexpected "the regression test does not pass with the patch"
    fi
    echo "Regression test with the patch: 3 passed"
fi

for tree in "${trees[@]}"; do
    for image in line curve; do
        out=$work/$tree.$image
        for word in PICTURE COST; do
            [ "$(grep -c "^$word " "$out")" -eq "${pictures[$image]}" ] ||
                unexpected "$tree, image $image: not ${pictures[$image]} lines $word"
        done
        [ "$(tail -n 1 "$out")" = DONE ] || unexpected "$tree, image $image: no last line"
        # The two readings of the timer add a few.
        counted=$(sed -n 's/^COUNTED //p' "$out")
        [[ $counted =~ ^2000(0[0-9]|10)$ ]] ||
            unexpected "$tree, image $image: $counted instructions counted in a loop of 200000"
        "$size" "$out.elf" | awk 'NR == 2 { print $1 + $2 }' >"$out.flash"
    done
    if ! diff <(grep '^PICTURE ' "$work/$tree.host") \
        <(cat "$work/$tree.line" "$work/$tree.curve" | grep '^PICTURE '); then
        unexpected "$tree the patch: pictures differ (< host, > emulator)"
    fi
    echo "Pictures $tree the patch: 15 checksums equal on the host and on mps2-an385"
done

if [ "$fixed" = false ] && cmp -s "$work/without.host" "$work/with.host"; then
    unexpected "the patch changes no picture"
fi

first=${trees[0]} last=${trees[-1]}
echo
echo "Emulated Cortex-M0 code, $(rustc --version). Counts, not times on a board."
printf '%-11s %5s  %13s %13s %6s  %6s %6s  %8s %8s\n' picture width \
    instructions "$last" ratio stack "$last" fnv "$last"
paste -d ' ' \
    <(cat "$work/$first".{line,curve} | grep '^COST ') \
    <(cat "$work/$last".{line,curve} | grep '^COST ') \
    <(cat "$work/$first".{line,curve} | grep '^PICTURE ') \
    <(cat "$work/$last".{line,curve} | grep '^PICTURE ') |
    awk '{ printf "%-11s %5d  %13d %13d %6.2f  %6d %6d  %s %s\n", $2, $3, $4, $9,
        $9 / $4, $5, $10, substr($14, 5), substr($19, 5) }'
for image in line curve; do
    before=$(<"$work/$first.$image.flash") after=$(<"$work/$last.$image.flash")
    echo "Flash of the image '$image': $before -> $after bytes ($((after - before)))"
done
echo
if [ "$fixed" = true ]; then
    echo "FIXED in src/ ($SECONDS s)"
    exit 0
fi
echo "OPEN: the fault is in src/, and the patch repairs it ($SECONDS s)"
exit 1
