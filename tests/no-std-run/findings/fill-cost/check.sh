#!/usr/bin/env bash
# Shows that line-area-fill-one-pass.patch fills the area under a line with one
# pass over its points, and that it changes no picture.
#
#   check.sh [--host-only] [--backend <name>]... [--patch <file>] [<library tree>]
#   check.sh --self-test
#
# <library tree> is a checkout of embedded-charts (default: the one that holds
# this directory). It is only read: two copies under $TMPDIR are built, one
# without and one with the patch, for the host and for thumbv6m-none-eabi. The
# images run on QEMU mps2-an385, a Cortex-M3 running Cortex-M0 code. All expected
# values come from the copy without the patch. If the tree has the patch
# already, the copy without it is made by taking the patch out.
#
#   --host-only  no images: neither QEMU, sizes nor instruction counts
#   --backend    a maths backend; may be repeated (default: all five)
#   --patch      try another patch file
#   --self-test  damage the patch in several ways and expect status 1 each time
#
# Environment: TMPDIR (required), RUN_TIMEOUT (seconds for one program, default
# 300), QEMU_SYSTEM_ARM.
#
# Exit status:
#   0  same pictures, and the patch reads the points less often
#   1  the patch does not apply, changes a picture or does not lower the calls
#   2  wrong usage, or a tool is missing
#   3  build error
#   4  a program timed out
#   5  a program or a step of this script failed
set -Eeuo pipefail
export LC_ALL=C
trap 'echo "check.sh: line $LINENO failed" >&2; exit 5' ERR

here=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
patch=$here/line-area-fill-one-pass.patch
all_backends=(floating-point libm-math fixed-point integer-math cordic-math)
target=thumbv6m-none-eabi

die() {
    echo "check.sh: $*" >&2
    exit 2
}

backends=()
images=yes
self_test=no
tree=
while [ $# -gt 0 ]; do
    case $1 in
        --host-only) images=no ;;
        --self-test) self_test=yes ;;
        --backend)
            [ $# -gt 1 ] || die "--backend needs a name"
            [[ " ${all_backends[*]} " == *" $2 "* ]] || die "unknown backend '$2'"
            backends+=("$2")
            shift
            ;;
        --patch)
            [ -f "${2:-}" ] || die "--patch needs a file"
            patch=$(realpath "$2")
            shift
            ;;
        -h | --help)
            sed -n '2,/^set /{/^set /d;s/^# \{0,1\}//;p}' "${BASH_SOURCE[0]}"
            exit 0
            ;;
        -*) die "unknown option '$1'" ;;
        *)
            [ -z "$tree" ] || die "only one library tree"
            tree=$1
            ;;
    esac
    shift
done
[ "${#backends[@]}" -gt 0 ] || backends=("${all_backends[@]}")
[ -n "${TMPDIR:-}" ] || die "TMPDIR is not set; the copies and builds go there"
[ -d "$TMPDIR" ] || die "TMPDIR is not a directory"
limit=${RUN_TIMEOUT:-300}
[[ $limit =~ ^[1-9][0-9]*$ ]] || die "RUN_TIMEOUT is not a positive number"
tree=${tree:-$here/../../../..}
grep -qx 'name = "embedded-charts"' "$tree/Cargo.toml" 2>/dev/null ||
    die "$tree is not a checkout of embedded-charts"
tree=$(cd "$tree" && pwd)
for tool in cargo git; do
    command -v "$tool" >/dev/null || die "$tool not found"
done

work=$(mktemp -d "$TMPDIR/fill-cost.XXXXXX")
trap 'rm -rf "$work"' EXIT
mkdir "$work/out"

if [ "$self_test" = yes ]; then
    # damage <name> <sed command>: a copy of the patch with one line changed
    names=()
    damage() {
        sed "$2" "$patch" >"$work/$1.patch"
        ! cmp -s "$patch" "$work/$1.patch" || die "self-test: '$1' changes nothing in the patch"
        names+=("$1")
    }
    damage cut-off '/^+            start = /,$d'
    damage fills-again 's/^+            start = start\.min(left);/+            start = left;/'
    damage loses-columns 's/^\(+ *for x in end.max(area_left)\.\.\)=/\1/'
    damage reads-twice 's/^+        let mut points = screen_points();/+        let mut points = { screen_points().for_each(drop); screen_points() };/'
    declare -A pid_of
    for name in "${names[@]}"; do
        "${BASH_SOURCE[0]}" --host-only --backend floating-point --patch "$work/$name.patch" "$tree" \
            >"$work/out/$name" 2>&1 &
        pid_of[$name]=$!
    done
    bad=0
    for name in "${names[@]}"; do
        rc=0
        wait "${pid_of[$name]}" || rc=$?
        reason=$(grep '^FAIL' "$work/out/$name" | head -n 1) || true
        if [ "$rc" = 1 ] && [ -n "$reason" ]; then
            echo "ok    $name: refused: ${reason#FAIL  }"
        else
            echo "FAIL  $name: status $rc instead of 1"
            tail -n 5 "$work/out/$name"
            bad=1
        fi
    done
    exit "$bad"
fi

host=$(rustc -vV | sed -n 's/^host: //p')
triples=("$host")
if [ "$images" = yes ]; then
    arm=${QEMU_SYSTEM_ARM:-qemu-system-arm}
    "$arm" -machine help 2>/dev/null | grep '^mps2-an385 ' >/dev/null ||
        die "$arm does not run or has no mps2-an385 machine (or use --host-only)"
    command -v size >/dev/null || die "size not found (binutils; or use --host-only)"
    triples+=("$target")
fi
# Settings from outside that would change what is built.
unset CARGO_BUILD_TARGET RUSTFLAGS CARGO_ENCODED_RUSTFLAGS CARGO_BUILD_RUSTFLAGS CARGO_TARGET_DIR
export CARGO_TERM_COLOR=never CARGO_INCREMENTAL=0

failed=0
bad() {
    echo "FAIL  $*"
    failed=1
}

# make_copy <name>: the library in <name>/lib, this program in <name>/program
make_copy() {
    mkdir -p "$work/$1/lib" "$work/$1/program"
    (cd "$tree" && tar -c Cargo.toml Cargo.lock README.md src tests/*.rs benches examples) |
        tar -x -C "$work/$1/lib"
    cp -r "$here"/{Cargo.lock,build.rs,memory.x,src} "$work/$1/program"
    awk '{ sub(/path = "\.\.\/\.\.\/\.\.\/\.\."/, "path = \"../lib\"") } 1' \
        "$here/Cargo.toml" >"$work/$1/program/Cargo.toml"
    grep -q 'path = "../lib"' "$work/$1/program/Cargo.toml"
}

# apply <copy> [git apply options]. The ceiling keeps git from taking the copy
# for a part of a repository around it.
apply() {
    (cd "$work/$1/lib" && GIT_CEILING_DIRECTORIES=$work git apply "${@:2}" "$patch") 2>>"$work/out/apply.log"
}

make_copy before
make_copy after
if apply after; then
    echo "Patch: applies to $tree"
elif apply before --reverse; then
    echo "Patch: already in $tree; compared with the tree without it"
else
    cat "$work/out/apply.log"
    bad "the patch does not apply to $tree"
    exit 1
fi

# count_in <copy>: lets the library call the counters of src/lib.rs on the host.
# The images do not contain these lines.
count_in() {
    local src=$work/$1/lib/src hook
    hook='#[cfg(not(target_os = "none"))] #[allow(unsafe_code)] { extern "Rust" { fn NAME(); } unsafe { NAME() } }'
    awk -v hook="${hook//NAME/fill_cost_curve}" '{ print }
        /^impl Iterator for InterpolationIter/ { here = 1 }
        here && /fn next\(&mut self\)/ { print hook; here = 0; n++ }
        END { exit n != 1 }' "$src/math/interpolation.rs" >"$work/$1/edited"
    mv "$work/$1/edited" "$src/math/interpolation.rs"
    awk -v hook="${hook//NAME/fill_cost_placed}" '{ print }
        /^    pub\(super\) fn transform_point<P>\(/ { here = 1 }
        here && !n && /^    \{$/ { print hook; n++ }
        END { exit n != 1 }' "$src/chart/line.rs" >"$work/$1/edited"
    mv "$work/$1/edited" "$src/chart/line.rs"
}
count_in before
count_in after

# build <copy> <target triple>: every program with every backend
build() {
    local copy=$1 triple=$2 b p lto=true programs=(fill-cost cost size)
    # Only the images need link-time optimisation.
    if [ "$triple" = "$host" ]; then
        lto=off
        programs=(fill-cost)
    fi
    for b in "${backends[@]}"; do
        (cd "$work/$copy/program" && CARGO_PROFILE_RELEASE_LTO=$lto cargo build --release --locked \
            --no-default-features --features "$b" --target "$triple" "${programs[@]/#/--bin=}" \
            --target-dir "$work/target-$triple") || return 1
        for p in "${programs[@]}"; do
            mv "$work/target-$triple/$triple/release/$p" "$work/out/$copy-$b-$triple-$p" || return 1
        done
    done
}

# The two platforms side by side, each with a target directory of its own. The
# copies share it, because the dependencies take most of the time. Cargo keeps
# them apart by their paths, and each program is moved away before the next build.
declare -A pids
export CARGO_BUILD_JOBS=2
for triple in "${triples[@]}"; do
    { build before "$triple" && build after "$triple"; } >"$work/out/build-$triple.log" 2>&1 &
    pids[$triple]=$!
done
for name in "${!pids[@]}"; do
    if ! wait "${pids[$name]}"; then
        tail -n 40 "$work/out/build-$name.log" >&2
        echo "check.sh: build error ($name)" >&2
        exit 3
    fi
done

# start <name> <command>...: output to out/<name>, exit status to out/<name>.rc;
# as many at a time as there are processors
start() {
    local name=$1
    shift
    while [ "$(jobs -rp | wc -l)" -ge "$(nproc)" ]; do wait -n || true; done
    {
        rc=0
        timeout -k 5 "$limit" "$@" >"$work/out/$name" 2>&1 </dev/null || rc=$?
        echo "$rc" >"$work/out/$name.rc"
    } &
}
machine=(-machine mps2-an385 -nographic -monitor none -serial none -semihosting-config "enable=on,target=native")
for b in "${backends[@]}"; do
    for copy in before after; do
        for command in pictures calls gaps; do
            start "$copy-$b.$command" "$work/out/$copy-$b-$host-fill-cost" "$command"
        done
        [ "$images" = yes ] || continue
        start "$copy-$b.target" "$arm" "${machine[@]}" -kernel "$work/out/$copy-$b-$target-fill-cost"
        start "$copy-$b.cost" "$arm" "${machine[@]}" -icount shift=0 -kernel "$work/out/$copy-$b-$target-cost"
    done
done
wait

broken=0
timeouts=0
for rc in "$work"/out/*.rc; do
    name=$(basename "$rc" .rc)
    case $(<"$rc") in
        0) ;;
        124 | 137)
            echo "TIMEOUT $name after $limit s"
            timeouts=1
            ;;
        *)
            echo "ERROR $name: exit status $(<"$rc"): $(tail -n 2 "$work/out/$name")"
            broken=1
            ;;
    esac
done
[ "$timeouts" = 0 ] || exit 4
[ "$broken" = 0 ] || exit 5

provider() {
    case $1 in
        floating-point) echo FloatingPointBackend ;;
        libm-math) echo LibmBackend ;;
        fixed-point) echo FixedPointBackend ;;
        integer-math) echo IntegerBackend ;;
        cordic-math) echo CordicBackend ;;
    esac
}

# same_pictures <backend> <pictures|target>
same_pictures() {
    local before=$work/out/before-$1.$2 after=$work/out/after-$1.$2 total random filled changed place=host
    [ "$2" = pictures ] || place=mps2-an385
    if ! grep -q "^backend .*::$(provider "$1")\$" "$before" || ! grep -q "^backend .*::$(provider "$1")\$" "$after"; then
        echo "check.sh: $1 on $place: another maths backend" >&2
        exit 5
    fi
    total=$(grep -c '^picture ' "$before") || true
    random=$(grep -c '^picture random/' "$before") || true
    filled=$(grep -c '^picture .* fill=[1-9]' "$before") || true
    if [ "$random" -lt 500 ] || [ "$filled" -lt 500 ]; then
        echo "check.sh: $1 on $place: only $random random and $filled filled pictures" >&2
        exit 5
    fi
    changed=$(diff "$before" "$after" | grep -c '^<') || true
    if cmp -s "$before" "$after"; then
        echo "ok    $1 on $place: $total pictures the same, $random of them random, $filled with a visible fill"
    else
        bad "$1 on $place: $changed of $total pictures changed, the first: $(diff "$before" "$after" | sed -n 2p)"
    fi
}

for b in "${backends[@]}"; do
    same_pictures "$b" pictures
    if [ "$images" = yes ]; then
        same_pictures "$b" target
        differ=$(diff "$work/out/before-$b.pictures" "$work/out/before-$b.target" | grep -c '^<') || true
        [ "$differ" = 0 ] || echo "note  $b: $differ pictures differ between host and mps2-an385, without the patch too"
    fi

    # Every picture with a visible fill must read fewer points than before, and
    # no other one more. Where nothing is filled, one pass was enough before too.
    # More than two passes before means one search per column.
    grep '^picture ' "$work/out/before-$b.pictures" |
        paste -d ' ' "$work/out/before-$b.calls" "$work/out/after-$b.calls" - | awk -v b="$b" '
        function value(field) { sub(/.*=/, "", field); return field + 0 }
        $2 != $6 || $2 != $10 { print "FAIL  " b ": the call lists differ at " $2; bad = 1; exit }
        {
            before = value($4); after = value($8)
            sum_before += before; sum_after += after; curve_before += value($3); curve_after += value($7)
            if (after > before || after == before && value($12) > 0) {
                if (!bad) print "FAIL  " b ": " $2 " reads " after " points, before " before
                bad = 1
            }
            if (before > 2 * after) slow++
        }
        END {
            if (!bad && !slow) { print "FAIL  " b ": no picture took the slow path"; bad = 1 }
            if (!bad) printf "ok    %s: fewer calls in all filled pictures (%d took the slow path): curve iterator %d -> %d, points read %d -> %d\n",
                b, slow, curve_before, curve_after, sum_before, sum_after
            exit bad
        }' || failed=1
done

echo
echo "Curve iterator calls of the fill, points at x = 0, 1 and 1 + gap, 128 pixels wide"
for b in "${backends[@]}"; do
    paste -d ' ' "$work/out/before-$b.gaps" "$work/out/after-$b.gaps" | awk -v b="$b" '
        { for (i = 3; i <= 4; i++) if ($i > 2 * $(i + 4) && !(i in first)) {
            first[i] = 1
            printf "  %s, %d subdivisions: slow from gap %d on: %d -> %d (gap %d: %d -> %d)\n",
                b, i == 3 ? 8 : 16, $2, $i, $(i + 4), $2 - 1, last[i], last[i + 4]
          }
          for (i = 3; i <= 8; i++) last[i] = $i }'
done
b=${backends[0]}
echo "Calls of the fill in some of the pictures, $b"
for name in two-points-falling/full/0 three-uneven/full/8 sorted-uneven/full/8 sorted-even/full/8 sorted-uneven/wide/8; do
    printf '  %-28s %s -> %s\n' "$name" \
        "$(sed -n "s|^calls $name ||p" "$work/out/before-$b.calls")" \
        "$(sed -n "s|^calls $name ||p" "$work/out/after-$b.calls")"
done

if [ "$images" = yes ]; then
    echo
    echo "thumbv6m-none-eabi, emulated, not measured: instructions, peak stack and image size in bytes"
    for b in "${backends[@]}"; do
        bytes() { size "$work/out/$1-$b-$target-size" | awk 'NR == 2 { print $1 + $2 }'; }
        echo "  $b: image $(bytes before) -> $(bytes after)"
        paste -d ' ' "$work/out/before-$b.cost" "$work/out/after-$b.cost" | awk '{
            sub(/.*=/, "", $3); sub(/.*=/, "", $4); sub(/.*=/, "", $7); sub(/.*=/, "", $8)
            printf "    %-26s %9d -> %8d instructions, stack %d -> %d\n", $2, $3, $7, $4, $8 }'
    done
fi

echo
if [ "$failed" = 0 ]; then
    echo "Result: the patch changes no picture and lowers the calls ($SECONDS s)"
else
    echo "Result: the patch must not be used ($SECONDS s)"
fi
exit "$failed"
