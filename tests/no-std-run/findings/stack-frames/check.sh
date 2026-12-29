#!/usr/bin/env bash
# Measures what the two patches of this directory save in stack, on emulated
# thumbv6m and riscv32imac processors, and shows that they change no result.
#
#   check.sh [--tree <checkout>] [backend...]
#   check.sh --self-test
#
#   backend      maths backends to run (default: fixed-point; "all" for all five)
#   --tree       measure the library of another checkout, for example one with
#                further patches (default: the one that this script is in)
#   --self-test  damage the patches in four ways; each must be refused
#
# The library is only read. Everything is built in a new directory under $TMPDIR,
# which must be set, and removed at the end. A patch that is in the library
# already is taken out of the copy that is measured without it.
#
# Environment: RUN_TIMEOUT (seconds for one program, default 60),
# QEMU_SYSTEM_ARM, QEMU_SYSTEM_RISCV32. Without a riscv32 QEMU that part is
# skipped, and the script says so.
#
# Exit status:
#   0  each patch saves stack, costs at most 5 % more instructions and changes
#      no result
#   1  one of these is not so, or the measurement itself is wrong
#   2  wrong usage, or a tool is missing
#   3  build error, or a patch no longer applies
set -Eeuo pipefail
export LC_ALL=C CARGO_TERM_COLOR=never
trap 'echo "check.sh: line $LINENO failed" >&2; exit 1' ERR

here=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
tree=$(cd "$here/../../../.." && pwd)
crate=tests/no-std-run/findings/stack-frames
all=(floating-point libm-math fixed-point integer-math cordic-math)
declare -A types=(
    [floating-point]=FloatingPointBackend
    [libm-math]=LibmBackend
    [fixed-point]=FixedPointBackend
    [integer-math]=IntegerBackend
    [cordic-math]=CordicBackend
)
declare -A triple=([arm]=thumbv6m-none-eabi [riscv]=riscv32imac-unknown-none-elf)
declare -A patches=([A]=01-fixed-point-conversions.patch [B]=02-sort-rotation.patch)
# Least saving in percent that counts, about half of what README.md gives: the
# exact bytes depend on the compiler.
declare -A least=([A.arm]=4 [A.riscv]=8 [B.arm]=35 [B.riscv]=35)
# The operation that it is taken from.
declare -A judged=([A]=line_32 [B]=sort_256_random)
most_instructions=5
# The lines that every program must print.
sorts=
for n in 16 64 256; do sorts+=" sort_${n}_random sort_${n}_sorted sort_${n}_reversed"; done
ops="line_32 line_32_smoothed curve_16 gauge_3_zones scatter_32 error_bars_8$sorts sort_256_with_data"
sames="conversions line curve scatter gauge error_bars sort_i32 sort_total_nan sort_loose_nan"

die() {
    echo "check.sh: $*" >&2
    exit 2
}

backends=()
self_test=
# For --self-test: the directory of the patches, and which of them to try.
patch_dir=${STACK_FRAMES_PATCHES:-$here}
read -ra variants <<<"${STACK_FRAMES_VARIANTS:-A B}"
while [ $# -gt 0 ]; do
    case $1 in
        --self-test) self_test=1 ;;
        --tree)
            if [ $# -lt 2 ] || [ ! -d "$2/src" ]; then die "--tree needs a checkout of the library"; fi
            tree=$(cd "$2" && pwd)
            shift
            ;;
        all) backends=("${all[@]}") ;;
        *)
            [ -n "${types[$1]:-}" ] || die "unknown argument '$1' (${all[*]}, or all)"
            [[ " ${backends[*]} " == *" $1 "* ]] || backends+=("$1")
            ;;
    esac
    shift
done
[ "${#backends[@]}" -gt 0 ] || backends=(fixed-point)
limit=${RUN_TIMEOUT:-60}
[[ $limit =~ ^[1-9][0-9]*$ ]] || die "RUN_TIMEOUT is not a positive number"
[ -d "${TMPDIR:-}" ] || die "TMPDIR must name a directory; the builds go there"
for tool in cargo rustc git size timeout; do
    command -v "$tool" >/dev/null || die "$tool not found"
done
arm=${QEMU_SYSTEM_ARM:-qemu-system-arm}
riscv=${QEMU_SYSTEM_RISCV32:-qemu-system-riscv32}
"$arm" -machine help 2>/dev/null | grep '^mps2-an385 ' >/dev/null ||
    die "$arm does not run or has no mps2-an385 machine (Debian/Ubuntu: qemu-system-arm)"
machines=(arm)
skipped=
if "$riscv" -machine help 2>/dev/null | grep '^virt ' >/dev/null; then
    machines+=(riscv)
else
    skipped="SKIPPED riscv32imac: $riscv does not run or has no virt machine (Debian/Ubuntu: qemu-system-misc)"
    echo "$skipped"
fi

triple[host]=$(rustc -vV | sed -n 's/^host: //p')

# Settings from outside that would change what is built.
unset CARGO_BUILD_TARGET CARGO_TARGET_DIR RUSTFLAGS CARGO_ENCODED_RUSTFLAGS CARGO_BUILD_RUSTFLAGS
for v in OPT_LEVEL LTO CODEGEN_UNITS DEBUG PANIC; do unset "CARGO_PROFILE_RELEASE_$v"; done

work=$(mktemp -d "$TMPDIR/stack-frames.XXXXXX")
trap 'rm -rf "${work:?}"' EXIT

if [ -n "$self_test" ]; then
    # damage <name> <variant> <expected status> <expected text> <sed command>
    damage() {
        local name=$1 variant=$2 want=$3 text=$4 dir=$work/$1 got=0
        mkdir -p "$dir"
        cp "$here"/*.patch "$dir"
        sed -i "$5" "$dir/${patches[$variant]}"
        if cmp -s "$dir/${patches[$variant]}" "$here/${patches[$variant]}"; then
            echo "FAIL $name: the patch was not changed"
            return 1
        fi
        STACK_FRAMES_PATCHES=$dir STACK_FRAMES_VARIANTS=$variant \
            "$here/check.sh" --tree "$tree" fixed-point >"$dir/log" 2>&1 || got=$?
        if [ "$got" -eq "$want" ] && grep -q "$text" "$dir/log"; then
            echo "REFUSED $name: status $got, $(grep -m 1 "$text" "$dir/log")"
        else
            cat "$dir/log"
            echo "FAIL $name: status $got instead of $want, or no '$text'"
            return 1
        fi
    }
    pids=()
    damage conversions-other-context A 3 'no longer applies' 's/^ impl NumericConversion/ impl NumericConversions/' &
    pids+=($!)
    damage conversions-inlined A 1 '^DIFF .*saves' 's/inline(never)/inline/' &
    pids+=($!)
    damage rotation-inlined B 1 '^DIFF .*saves' 's/inline(never)/inline(always)/' &
    pids+=($!)
    damage rotation-wrong B 1 '^DIFF .*changes' 's/^+    data.rotate_left(mid)/+    data.rotate_right(mid)/' &
    pids+=($!)
    failed=0
    for p in "${pids[@]}"; do wait "$p" || failed=1; done
    [ "$failed" -eq 0 ] || exit 1
    echo "== self-test passed"
    exit 0
fi

# in_copy <git apply arguments>: git must not take the copy for a part of a
# repository around it, or it would skip the patch silently.
copy=$work/tree
in_copy() { (cd "$copy" && GIT_CEILING_DIRECTORIES=$work git apply "$@"); }

mkdir -p "$copy/$crate"
# Cargo does not read a manifest whose benches are missing.
cp -r "$tree/src" "$tree/benches" "$tree/Cargo.toml" "$copy"
cp -r "$here"/{Cargo.toml,Cargo.lock,build.rs,memory-arm.x,memory-riscv.x,src} "$copy/$crate"
for v in "${variants[@]}"; do
    p=${patches[$v]}
    if in_copy --check "$patch_dir/$p" 2>"$work/apply.log"; then
        echo "PATCH $v $p: applies"
    elif in_copy --reverse "$patch_dir/$p" 2>/dev/null; then
        echo "PATCH $v $p: already in the library, taken out for the comparison"
    else
        cat "$work/apply.log"
        echo "check.sh: $p no longer applies" >&2
        exit 3
    fi
done

cores=$(nproc)
jobs=$cores
[ "$jobs" -le "${#backends[@]}" ] || jobs=${#backends[@]}
cargo_jobs=$(((cores + jobs - 1) / jobs))

# program <machine> <file>: runs a program. -icount shift=0 makes every
# instruction take 1 ns, so that SysTick counts instructions.
program() {
    if [ "$1" = host ]; then
        timeout -k 5 "$limit" "$2" </dev/null
    elif [ "$1" = arm ]; then
        timeout -k 5 "$limit" "$arm" -machine mps2-an385 -icount shift=0 \
            -display none -monitor none -serial none \
            -semihosting-config enable=on,target=native -kernel "$2" </dev/null
    else
        timeout -k 5 "$limit" "$riscv" -machine virt -bios none -nodefaults \
            -display none -monitor none -serial stdio -kernel "$2" </dev/null
    fi
}

# one <variant> <backend>: builds and runs everything. The copy has the same path
# for every variant, because the path has an influence on the image. Leaves the
# outputs in $work/<variant>/<backend>; returns 3 after a build error.
one() {
    local dir=$work/$1/$2 target=$work/target/$2 m b built args=()
    mkdir -p "$dir"
    for m in host "${machines[@]}"; do args+=(--target "${triple[$m]}"); done
    cargo build --release --locked --jobs "$cargo_jobs" --target-dir "$target" "${args[@]}" \
        --manifest-path "$copy/$crate/Cargo.toml" --no-default-features --features "$2" \
        >"$dir/build.log" 2>&1 || return 3
    for m in host "${machines[@]}"; do
        for b in measure same; do
            built=$target/${triple[$m]}/release/$b
            cp "$built" "$dir/$m.$b"
            if [ "$1" != plain ] && cmp -s "$built" "$work/plain/$2/$m.$b"; then
                cp "$work/plain/$2/$m.$b.txt" "$dir"
            else
                program "$m" "$built" >"$dir/$m.$b.txt" 2>&1 ||
                    echo "PANIC or timeout: status $?" >>"$dir/$m.$b.txt" &
            fi
        done
    done
    wait
    for m in host "${machines[@]}"; do
        cat "$dir/$m.measure.txt" "$dir/$m.same.txt" >"$dir/$m.txt"
        for b in size_line size_sort; do
            # Bytes of code, constants and initialised data.
            size "$target/${triple[$m]}/release/$b" | awk 'NR == 2 { print $1 + $2 }' >"$dir/$m.$b"
        done
    done
}

# variant <name>: all backends in the copy as it is now.
variant() {
    local b rc failed=0 pids=() i
    for b in "${backends[@]}"; do
        while [ "$(jobs -pr | wc -l)" -ge "$jobs" ]; do sleep 0.2; done
        one "$1" "$b" &
        pids+=($!)
    done
    for i in "${!pids[@]}"; do
        rc=0
        wait "${pids[$i]}" || rc=$?
        if [ "$rc" -ne 0 ]; then
            cat "$work/$1/${backends[$i]}/build.log"
            echo "check.sh: build error ($1, ${backends[$i]})" >&2
            failed=1
        fi
    done
    [ "$failed" -eq 0 ] || exit 3
}

variant plain
for v in "${variants[@]}"; do
    in_copy "$patch_dir/${patches[$v]}"
    variant "$v"
    in_copy --reverse "$patch_dir/${patches[$v]}"
done

status=0
bad() {
    echo "DIFF $*"
    status=1
}

# results <variant> <backend> <file>: what must be the same everywhere.
results() {
    sed -n -e 's/ stack=.*//' -e '/^\(OP\|SAME\) /p' "$work/$1/$2/$3.txt"
}

# check_run <variant> <backend> <file>: complete and without a failure.
check_run() {
    local f=$work/$1/$2/$3.txt at="$1 $2 $3" name got
    if grep 'PANIC' "$f"; then bad "$at: panic, fault or timeout"; fi
    [ "$(grep -cx "BACKEND ${types[$2]}" "$f")" -eq 2 ] || bad "$at: not built with $2"
    for name in $ops; do
        got=$(grep -c "^OP $name ok=1 sum=[0-9a-f]\{8\} lit=\(-\|[1-9][0-9]*\) stack=" "$f") || true
        [ "$got" -eq 1 ] || bad "$at: $name is missing or failed"
    done
    for name in $sames; do
        got=$(grep -c "^SAME $name count=[1-9][0-9]* .*sum=[0-9a-f]\{8\}$" "$f") || true
        [ "$got" -eq 1 ] || bad "$at: $name is missing"
    done
    if grep 'wrong=[1-9]' "$f"; then bad "$at: a series is not in the order of a stable sort"; fi
}

# check_method <variant> <backend> <machine>: calls with a known use of stack,
# and loops of known length.
check_method() {
    local f=$work/$1/$2/$3.txt known used lines=0
    while read -r known used; do
        lines=$((lines + 1))
        case $known in
            array=1024)
                if [ "$used" -lt 1024 ] || [ "$used" -gt 1152 ]; then bad "$1 $2 $3: 1 KiB array: $used B"; fi
                ;;
            poke=*) [ "$used" = "${known#poke=}" ] || bad "$1 $2 $3: $known: $used B" ;;
        esac
    done < <(sed -n 's/^PROBE \(.*\) stack=/\1 /p' "$f")
    [ "$lines" -eq 6 ] || bad "$1 $2 $3: a probe is missing"
    [ "$3" = arm ] || return 0
    lines=0
    while read -r known used; do
        lines=$((lines + 1))
        # The timer ticks every 40 instructions.
        if [ "$((used - known))" -lt -40 ] || [ "$((used - known))" -gt 80 ]; then
            bad "$1 $2: a loop of $known instructions was counted as $used"
        fi
    done < <(sed -n 's/^LOOP instructions=\(.*\) counted=/\1 /p' "$f")
    [ "$lines" -eq 3 ] || bad "$1 $2: a counted loop is missing"
}

# field <variant> <backend> <machine> <operation> <stack|instructions>
field() {
    sed -n "s/^OP $4 .* $5=\([0-9]*\).*/\1/p" "$work/$1/$2/$3.txt"
}

for b in "${backends[@]}"; do
    results plain "$b" host >"$work/expected"
    for v in plain "${variants[@]}"; do
        for f in host "${machines[@]}"; do
            check_run "$v" "$b" "$f"
            results "$v" "$b" "$f" >"$work/got"
            if ! diff "$work/expected" "$work/got"; then
                bad "$v $b $f: changes a result (<: the host without a patch)"
            fi
            [ "$f" = host ] || check_method "$v" "$b" "$f"
        done
        [ "$v" != plain ] || continue
        for m in "${machines[@]}"; do
            if cmp -s "$work/plain/$b/$m.measure" "$work/$v/$b/$m.measure" &&
                cmp -s "$work/plain/$b/$m.same" "$work/$v/$b/$m.same"; then
                echo "IDENTICAL patch $v, $b, $m: the images are the same byte for byte"
            fi
        done
    done
    echo "CHECKED $b: $(wc -l <"$work/expected") result lines, host and ${machines[*]}, plain and with ${variants[*]}"
done
if [ "$status" -ne 0 ]; then
    echo "== failed: a run is wrong, so nothing is compared" >&2
    exit 1
fi

late=()
for b in "${backends[@]}"; do
    for m in "${machines[@]}"; do
        echo
        printf '%-20s' "$b, $m"
        printf '%9s' plain "${variants[@]}"
        echo "   (peak stack in bytes)"
        for o in $ops; do
            printf '%-20s' "$o"
            for v in plain "${variants[@]}"; do printf '%9s' "$(field "$v" "$b" "$m" "$o" stack)"; done
            echo
        done
    done
    echo
    printf '%-20s%12s' "$b, arm" plain
    printf '%22s' "${variants[@]}"
    echo "   (instructions of the draw or sort call)"
    for o in $ops; do
        before=$(field plain "$b" arm "$o" instructions)
        printf '%-20s%12s' "$o" "$before"
        for v in "${variants[@]}"; do
            after=$(field "$v" "$b" arm "$o" instructions)
            printf '%22s' "$after ($(awk "BEGIN { printf \"%+.1f\", 100 * ($after / $before - 1) }") %)"
            # Two ticks of the timer, 80 instructions, are no difference.
            [ $((100 * (after - before - 80))) -le $((most_instructions * before)) ] ||
                late+=("patch $v, $b: $o takes $after instructions instead of $before")
        done
        echo
    done
    for m in "${machines[@]}"; do
        echo
        printf '%-20s' "$b, $m"
        printf '%9s' plain "${variants[@]}"
        echo "   (flash in bytes)"
        for o in size_line size_sort; do
            printf '%-20s' "$o"
            for v in plain "${variants[@]}"; do printf '%9s' "$(cat "$work/$v/$b/$m.$o")"; done
            echo
        done
    done
done
echo
for l in "${late[@]}"; do bad "$l"; done

for b in "${backends[@]}"; do
    for v in "${variants[@]}"; do
        # Patch A is active with fixed-point only.
        [ "$v" != A ] || [ "$b" = fixed-point ] || continue
        for m in "${machines[@]}"; do
            o=${judged[$v]}
            before=$(field plain "$b" "$m" "$o" stack)
            after=$(field "$v" "$b" "$m" "$o" stack)
            text="patch $v, $b, $m: $o needs $before B without and $after B with it"
            if [ $((100 * (before - after))) -ge $((least[$v.$m] * before)) ]; then
                echo "SAVING $text"
            else
                bad "$text; it saves less than ${least[$v.$m]} %"
            fi
        done
    done
done
[ -z "$skipped" ] || echo "$skipped"

if [ "$status" -eq 0 ]; then
    echo "== passed"
else
    echo "== failed" >&2
fi
exit "$status"
