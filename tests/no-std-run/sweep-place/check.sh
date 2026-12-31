#!/usr/bin/env bash
# Draws generated charts at unusual places on the host and on two emulated
# processors and compares every line; then tests on the host that translated()
# and clipped() draw targets show the same picture. Nothing is stored: all sides
# are built from this tree.
#
#   check.sh [<backend>...]      default: all five maths backends
#   check.sh --self-test         proves that the check can fail
#
# Targets: thumbv6m-none-eabi on QEMU mps2-an385 (a Cortex-M3 that runs
# Cortex-M0 code) and riscv32imac-unknown-none-elf on QEMU's riscv32 virt.
#
# Environment:
#   SWEEP_SEED, SWEEP_CASES   other cases (default: seed 595, 40 per chart type)
#   QEMU_TIMEOUT              seconds for one run of a program (default 120)
#   QEMU_SYSTEM_ARM, QEMU_SYSTEM_RISCV32   the emulators to use
#
# Exit status: 0 all lines match and no property fails but for the findings
# listed below, with no more wrong pixels than stored; 1 a difference, missing
# case, failed property, grown or unreadable count, panic, timeout or failed
# build; 2 wrong usage or an emulator is missing.
set -euo pipefail
export LC_ALL=C

# Properties that fail because of a fault in the library, for the default seed.
# Each is explained in ../findings/sweep-place.md; any other failure fails the
# check, and so does a listed case with more wrong pixels than stored here.
# Line: <finding> <backend or *> <property> <chart type> <case> <wrong pixels>.
# A line that names a backend goes before a line with * for the same case.
# The counts describe faults, not correct pictures: no checksum or other expected
# picture is stored, those are still computed from this tree in every run.
known='
1 * clipped scatter 12 14
3 * moved curve 9 2
3 * moved curve 28 46
4 floating-point moved line 8 13
4 floating-point moved line 16 25
4 floating-point moved smoothed_line 0 17
4 floating-point moved smoothed_line 2 1
4 floating-point moved smoothed_line 16 25
'

here=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
all=(floating-point libm-math fixed-point integer-math cordic-math)
declare -A types=(
    [floating-point]=FloatingPointBackend
    [libm-math]=LibmBackend
    [fixed-point]=FixedPointBackend
    [integer-math]=IntegerBackend
    [cordic-math]=CordicBackend
)
families=(line smoothed_line curve bar stacked_bars stacked_lines pie donut scatter gauge
    heatmap box_plot error_bars axes_grid legend)
properties=(translated moved clipped)
# The places and adapters of src/place.rs; the first have a period of 8 cases, the
# second one of 5.
places=(Inside Edge Outside Far Cover Narrow Low Tiny)
adapters=(direct translated clipped cropped clipped+translated)
limit=${QEMU_TIMEOUT:-120}
out=$here/target/check
min_cases=400
seed=${SWEEP_SEED:-595}
per_family=${SWEEP_CASES:-40}

die() {
    echo "check.sh: $*" >&2
    exit 2
}

self_test=0
backends=()
for arg in "$@"; do
    case $arg in
        --self-test) self_test=1 ;;
        -h | --help)
            sed -n '2,/^set /{/^set /d;s/^# \{0,1\}//;p}' "${BASH_SOURCE[0]}"
            exit 0
            ;;
        *)
            [[ " ${all[*]} " == *" $arg "* ]] || die "unknown backend '$arg' (${all[*]})"
            [[ " ${backends[*]} " == *" $arg "* ]] || backends+=("$arg")
            ;;
    esac
done
[ "${#backends[@]}" -gt 0 ] || backends=("${all[@]}")
[[ $limit =~ ^[1-9][0-9]*$ ]] || die "QEMU_TIMEOUT is not a positive number"
[[ $seed =~ ^(0|[1-9][0-9]*)$ ]] || die "SWEEP_SEED is not a decimal number"
[[ $per_family =~ ^[1-9][0-9]*$ ]] || die "SWEEP_CASES is not a positive number"
# The names in the list are cases of the default seed.
[ "$seed" = 595 ] || known=

# ---------------------------------------------------------------- emulators

arm=${QEMU_SYSTEM_ARM:-qemu-system-arm}
"$arm" -machine help 2>/dev/null | grep '^mps2-an385 ' >/dev/null ||
    die "$arm does not run or has no mps2-an385 machine (Debian/Ubuntu: qemu-system-arm)"

# qemu-system-riscv32 is looked for in the same way by every check: the
# variable, then PATH, then a copy unpacked under $CONNECTED_DEPS_DIR (target/
# without it). One counts only if it runs and has the virt machine.
qemu_works() { "$@" -machine help 2>/dev/null | grep '^virt ' >/dev/null; }

# use_unpacked <root>: QEMU_RISCV runs the program that was unpacked there.
use_unpacked() {
    local root=$1 libs
    [ -x "$root/usr/bin/qemu-system-riscv32" ] || return 1
    libs=$root/usr/lib/$(uname -m)-linux-gnu:$root/lib/$(uname -m)-linux-gnu
    QEMU_RISCV=(env "LD_LIBRARY_PATH=$libs${LD_LIBRARY_PATH:+:$LD_LIBRARY_PATH}"
        "$root/usr/bin/qemu-system-riscv32")
    qemu_works "${QEMU_RISCV[@]}"
}

find_riscv() {
    local deps=${CONNECTED_DEPS_DIR:-$here/target} root
    local name=QEMU_SYSTEM_RISCV32 other=QEMU_RISCV32
    [ -n "${!name:-}" ] || name=$other
    if [ -n "${!name:-}" ]; then
        QEMU_RISCV=("${!name}")
        qemu_works "${QEMU_RISCV[@]}" ||
            die "\$$name (${!name}) does not run or has no virt machine"
        return
    fi
    QEMU_RISCV=(qemu-system-riscv32)
    if qemu_works "${QEMU_RISCV[@]}"; then return; fi
    # qemu-riscv32 is where checks unpack it; the others are older places.
    for root in "$deps"/{qemu-riscv32/root,qemu-riscv/root,qemu-system-misc,qemu-system-misc/root}; do
        if use_unpacked "$root"; then return; fi
    done
    die "no usable qemu-system-riscv32. Install it (Debian/Ubuntu: qemu-system-riscv," \
        "before 26.04 qemu-system-misc) or set QEMU_SYSTEM_RISCV32; see README.md"
}
find_riscv

# -------------------------------------------------------------- one backend

now() { date +%s%3N; }
seconds() { printf '%d.%d s' $((($2 - $1) / 1000)) $((($2 - $1) % 1000 / 100)); }

# one_backend <backend> <cargo tree argument>...: the library is built with that
# maths backend and no other one, and without std.
one_backend() {
    local want=$1 features others
    shift
    features=$(cargo tree --quiet --locked -e normal --prefix none -f '{lib} {f}' "$@" |
        sed -n 's/^embedded_charts \([^ ]*\).*/\1/p' | tr ',' '\n' | sort -u) || return 1
    others=$(grep -xE 'std|[a-z]+-(math|point)' <<<"$features" | grep -vx "$want" || true)
    if [ -n "$others" ] || ! grep -qx "$want" <<<"$features"; then
        echo "FAIL $want: the library is built with ${features//$'\n'/,}, not with $want only"
        return 1
    fi
}

# one_backends <backend>: the same for the host program and both images.
one_backends() {
    local t
    for t in "$host" "${targets[@]}"; do
        (cd "$here" && one_backend "$1" --target "$t" --no-default-features --features "$1") || return 1
    done
}

# build <directory> <features> <target>...: the programs go to
# <directory>/<target>. All builds share one cargo directory and so the
# dependencies; cargo runs the targets of one build in parallel.
build() {
    local dir=$1 features=$2 t flags=()
    shift 2
    for t in "$@"; do
        flags+=(--target "$t")
        # Else an old program is copied when the new one gets another name.
        rm -f "$out/cargo/$t/release/sweep-place"
    done
    (cd "$here" && cargo build --quiet --release --locked --no-default-features \
        --features "$features" --target-dir "$out/cargo" "${flags[@]}") || return 1
    for t in "$@"; do cp "$out/cargo/$t/release/sweep-place" "$dir/$t" || return 1; done
}

# status <label> <exit status> <output file>: prints a timeout, a failed run or a
# panic; the status is 1 if there is one.
status() {
    local label=$1 rc=$2 bad=0
    case $rc in
        0) ;;
        124 | 137) echo "FAIL $label: timeout after $limit s" && bad=1 ;;
        *) echo "FAIL $label: the program ended with status $rc" && bad=1 ;;
    esac
    if grep '^PANIC' "$3" | sed "s/^/FAIL $label: /" | grep .; then bad=1; fi
    return "$bad"
}

# compare <label> <host file> <target file>: prints every line that differs, is
# missing or is unexpected; the status is 1 if there is one.
compare() {
    # Lines are matched by chart type and case number, so that a missing one
    # does not shift the others.
    awk -v label="$1" '
        { key = $1 ~ /^(BEGIN|END)$/ ? $1 : $1 " " $2 }
        FILENAME == ARGV[1] { want[key] = $0; order[++n] = key; next }
        key in seen || !(key in want) {
            if ($0 != "" && $1 != "PANIC") { print "DIFF " label ": unexpected line: " $0; bad = 1 }
            next
        }
        { seen[key] = $0 }
        END {
            for (i = 1; i <= n; i++) {
                key = order[i]
                if (!(key in seen)) { missing++; if (missing <= 5) print "DIFF " label ": missing: " key }
                else if (seen[key] != want[key]) {
                    print "DIFF " label ": host   " want[key]
                    print "DIFF " label ": target " seen[key]
                    bad = 1
                }
            }
            if (missing) print "DIFF " label ": " missing " of " n " lines missing"
            exit (bad || missing || !n) ? 1 : 0
        }' "$2" "$3"
}

# complete <backend> <host file>: the host used that backend and seed, ran every
# case of every chart type, and at least a fifth of each drew something: many
# cases are outside the frame on purpose. Every chart type needs its share of cases
# at every place and through every adapter. The targets are compared with the host
# line by line, so this holds for them too.
complete() {
    awk -v label="$1" -v begin="BEGIN seed=$seed backend=${types[$1]}" \
        -v cases="$per_family" -v least="$min_cases" -v list="${families[*]}" \
        -v places="${places[*]}" -v adapters="${adapters[*]}" '
        $1 == "BEGIN" { right = $0 == begin; next }
        $1 == "END" { next }
        { at[$1, $3]++; through[$1, $4]++ }
        !(($1, $2) in seen) { seen[$1, $2]; n[$1]++; total++ }
        $5 == "ok" && $NF != "lit=0" { drawn[$1]++ }
        END {
            if (!right) { print "FAIL " label ": the host output does not start with " begin; bad = 1 }
            if (total < least) { print "FAIL " label ": " total + 0 " cases, fewer than " least; bad = 1 }
            count = split(list, names, " ")
            for (i = 1; i <= count; i++) {
                name = names[i]
                if (n[name] + 0 != cases + 0) {
                    print "FAIL " label ": " n[name] + 0 " of " cases " cases of " name; bad = 1
                } else if (5 * drawn[name] < cases) {
                    print "FAIL " label ": only " drawn[name] + 0 " of " cases " cases of " name " drew something"; bad = 1
                }
                m = split(places, place, " ")
                for (j = 1; j <= m; j++) if (at[name, place[j]] < int(cases / m)) {
                    print "FAIL " label ": " at[name, place[j]] + 0 " cases of " name " at the place " place[j]; bad = 1
                }
                m = split(adapters, adapter, " ")
                for (j = 1; j <= m; j++) if (through[name, adapter[j]] < int(cases / m)) {
                    print "FAIL " label ": " through[name, adapter[j]] + 0 " cases of " name " drawn " adapter[j]; bad = 1
                }
            }
            exit bad
        }' "$2"
}

# judge <backend> <file>: every property was tested for every chart type, with a
# picture to compare in at least a quarter of the cases, and fails only where
# the list allows it, with no more wrong pixels than the list stores.
judge() {
    awk -v label="$1" -v begin="BEGIN seed=$seed backend=${types[$1]}" \
        -v cases="$per_family" -v known="$known" -v kinds="${properties[*]}" \
        -v list="${families[*]}" '
        BEGIN {
            lines = split(known, line, "\n")
            for (i = 1; i <= lines; i++) {
                fields = split(line[i], f, " ")
                if (!fields) continue
                if (fields != 6 || f[6] !~ /^(0|[1-9][0-9]*)$/) {
                    print "FAIL " label ": no readable count of wrong pixels in the list: " line[i]; bad = 1
                    continue
                }
                if ((f[2] != "*" && f[2] != label) || f[5] + 0 >= cases + 0) continue
                key = f[3] " " f[4] " " f[5]
                if (f[2] == "*" && key in named) continue
                if (f[2] == label) named[key]
                finding[key] = f[1]
                stored[key] = f[6] + 0
            }
        }
        $1 == "BEGIN" { right = $0 == begin; next }
        $1 == "END" { ended = 1; next }
        $1 == "OUTSIDE" { print "outside " label ": " $2 " " $3 " " $4 " " $5; next }
        $1 == "FAILED" {
            key = $2 " " $3 " " $4
            failures[$2 " " $3]++
            failed[key]
            if (!(key in finding)) { print "FAIL " label ": property " substr($0, 8); bad = 1 }
            else if ($5 !~ /^[0-9]+$/ || $6 != "pixels,") {
                print "FAIL " label ": finding " finding[key] ": no count of wrong pixels for " substr($0, 8); bad = 1
            } else if ($5 + 0 > stored[key]) {
                print "FAIL " label ": finding " finding[key] ": " key " got worse: stored " \
                    stored[key] " wrong pixels, now " $5 ": " substr($0, 8); bad = 1
            } else {
                print "known " label ": finding " finding[key] ": " substr($0, 8)
                if ($5 + 0 < stored[key]) {
                    print "note " label ": " key " has " $5 " wrong pixels, fewer than the stored " \
                        stored[key] ": lower the count in the list"
                }
            }
            next
        }
        $1 == "PROPERTY" {
            split($4 "=" $5 "=" $6, v, "=")
            key = $2 " " $3
            done[key]
            if (v[2] + 0 != cases + 0 || 4 * v[4] < cases || v[6] + 0 != failures[key] + 0) {
                print "FAIL " label ": not enough was tested: " $0; bad = 1
            }
            next
        }
        { print "FAIL " label ": unexpected line: " $0; bad = 1 }
        END {
            if (!right || !ended) { print "FAIL " label ": the properties do not start with " begin " or do not end"; bad = 1 }
            m = split(kinds, kind, " ")
            n = split(list, name, " ")
            for (i = 1; i <= m; i++) for (j = 1; j <= n; j++) {
                if (!((kind[i] " " name[j]) in done)) {
                    print "FAIL " label ": property " kind[i] " was not tested for " name[j]; bad = 1
                }
            }
            for (key in finding) {
                if (!(key in failed)) print "note " label ": " key " passes now: remove it from the list"
            }
            exit bad
        }' "$2"
}

# run <backend> <directory>: runs the built programs and prints a report;
# leaves the verdict in <directory>/verdict.
run() {
    local backend=$1 dir=$2 bad=0 rc=0 arm_rc=0 riscv_rc=0 start end arm_pid
    start=$(now)
    timeout -k 5 "$limit" "$dir/$host" >"$dir/host.txt" || rc=$?
    status "$backend host" "$rc" "$dir/host.txt" || bad=1
    complete "$backend" "$dir/host.txt" || bad=1
    rc=0
    timeout -k 5 "$limit" "$dir/$host" properties >"$dir/properties.txt" || rc=$?
    status "$backend properties" "$rc" "$dir/properties.txt" || bad=1
    judge "$backend" "$dir/properties.txt" || bad=1
    timeout -k 5 "$limit" "$arm" -machine mps2-an385 -nographic -monitor none -serial none \
        -semihosting-config enable=on,target=native -kernel "$dir/thumbv6m-none-eabi" \
        </dev/null >"$dir/arm.txt" 2>"$dir/arm.err" &
    arm_pid=$!
    timeout -k 5 "$limit" "${QEMU_RISCV[@]}" -M virt -bios none -nodefaults -display none \
        -monitor none -serial stdio -kernel "$dir/riscv32imac-unknown-none-elf" \
        </dev/null >"$dir/riscv.txt" 2>"$dir/riscv.err" || riscv_rc=$?
    wait "$arm_pid" || arm_rc=$?
    end=$(now)
    sed 's/^/qemu: /' "$dir/arm.err" "$dir/riscv.err"
    status "$backend thumbv6m" "$arm_rc" "$dir/arm.txt" || bad=1
    compare "$backend thumbv6m" "$dir/host.txt" "$dir/arm.txt" || bad=1
    status "$backend riscv32imac" "$riscv_rc" "$dir/riscv.txt" || bad=1
    compare "$backend riscv32imac" "$dir/host.txt" "$dir/riscv.txt" || bad=1
    echo "$backend: $(sed -n 's/^END cases=//p' "$dir/host.txt") cases on each target," \
        "all runs $(seconds "$start" "$end")"
    if [ "$bad" -eq 0 ]; then echo PASS; else echo FAIL; fi >"$dir/verdict"
}

mkdir -p "$out"
exec 9>"$out/lock"
flock -n 9 || die "another check runs in this tree"
begin=$(now)

host=$(rustc -vV | sed -n 's/^host: //p')
targets=(thumbv6m-none-eabi riscv32imac-unknown-none-elf)
# They would change the settings or the place of the programs.
unset CARGO_BUILD_TARGET CARGO_TARGET_DIR

# prepare <name>: an empty $out/<name>
prepare() {
    rm -rf "${out:?}/${1:?}"
    mkdir -p "$out/$1"
}

# --------------------------------------------------------------- self-test

# expect <name> <pattern>...: the verdict of the run must be FAIL, and its report
# must have a line for each pattern: the reason that the fault gives.
expect() {
    local name=$1 pattern
    if [ "$(cat "$out/$name/verdict" 2>/dev/null)" != FAIL ]; then
        echo "not ok $name: the check did not fail"
        failed=1
        return
    fi
    shift
    for pattern in "$@"; do
        if ! grep -E "$pattern" "$out/$name/report" | sed "s/^/ok $name: /" | head -n 1 | grep .; then
            echo "not ok $name: no line '$pattern'"
            cat "$out/$name/report"
            failed=1
        fi
    done
}

# recount <name> <file> <line>...: judges that file of properties again, with
# these lines added to the list; leaves report and verdict in $out/<name>.
recount() {
    local name=$1 file=$2 line known=$known
    shift 2
    for line in "$@"; do known+=$'\n'$line; done
    prepare "$name"
    if judge "$b" "$file" >"$out/$name/report"; then echo PASS; else echo FAIL; fi >"$out/$name/verdict"
}

# passes <name> [<pattern>]: the verdict must be PASS, with a note that matches
# the pattern, or with no note about the case if there is none.
passes() {
    local name=$1 note
    note=$(grep "^note $b: clipped line 1 " "$out/$name/report") || note=
    if [ "$(cat "$out/$name/verdict")" = PASS ] &&
        if [ -n "${2:-}" ]; then grep -qE "$2" <<<"$note"; else [ -z "$note" ]; fi; then
        echo "ok $name: passes${note:+: $note}"
    else
        echo "not ok $name"
        cat "$out/$name/report"
        failed=1
    fi
}

failed=0
if [ "$self_test" -eq 1 ]; then
    # One backend is enough: the faults are in the sweep, not in the maths.
    b=${backends[0]}
    prepare none
    build "$out/none" "$b" "$host" "${targets[@]}" || die "the sweep does not build"
    run "$b" "$out/none" >"$out/none/report" 2>&1 9>&- &
    for fault in checksum missing panic hang property; do
        prepare "$fault"
        changed=("${targets[@]}")
        # The properties are tested on the host only.
        [ "$fault" != property ] || changed=("$host")
        cp "$out/none"/*-* "$out/$fault/"
        build "$out/$fault" "$b,fault-$fault" "${changed[@]}" || die "the fault does not build"
        # Only the hanging image gets the short limit: a busy machine can need
        # more for a run that should reach its end.
        (
            [ "$fault" != hang ] || [ -n "${QEMU_TIMEOUT:-}" ] || limit=10
            run "$b" "$out/$fault"
        ) >"$out/$fault/report" 2>&1 9>&- &
    done
    wait
    # Without a fault everything must pass, or the rest proves nothing.
    echo "no fault: $(cat "$out/none/verdict")"
    [ "$(cat "$out/none/verdict")" = PASS ] || { cat "$out/none/report" && failed=1; }
    for t in thumbv6m riscv32imac; do
        expect checksum "$t: target line 1 "
        expect missing "$t: missing: line 1$"
        expect panic "$t: PANIC .*deliberate fault"
        expect hang "$t: timeout after"
    done
    expect property 'property clipped line 1 '

    # The counts of the list, tried on the case that the property fault breaks,
    # so that this does not depend on the faults of the library.
    file=$out/property/properties.txt
    real=$(awk '$1 == "FAILED" && $2 " " $3 " " $4 == "clipped line 1" { print $5 }' "$file")
    [[ $real =~ ^[1-9][0-9]*$ ]] || die "the property fault gives no count of wrong pixels"
    entry="0 * clipped line 1"
    recount same "$file" "$entry $real"
    passes same
    recount worse "$file" "$entry $((real - 1))"
    expect worse "$b: .*clipped line 1 got worse: stored $((real - 1)) wrong pixels, now $real:"
    recount fewer "$file" "$entry $((real + 1))"
    passes fewer "has $real wrong pixels, fewer than the stored $((real + 1))"
    recount own "$file" "0 $b clipped line 1 $real" "$entry $((real - 1))"
    passes own
    recount uncounted "$file" "$entry"
    expect uncounted "no readable count of wrong pixels in the list: ${entry/\*/\\*}\$"
    recount unreadable "$file" "$entry ${real}x"
    expect unreadable "no readable count of wrong pixels in the list: ${entry/\*/\\*} ${real}x"
    sed 's/^\(FAILED clipped line 1 \).*/\1result Err instead of Ok/' "$file" >"$out/none/silent.txt"
    recount silent "$out/none/silent.txt" "$entry $real"
    expect silent 'no count of wrong pixels for clipped line 1 '

    # A chart type that is lost everywhere: programs that leave out every pie.
    prepare lost
    cp "$out/none"/*-* "$out/lost/"
    # shellcheck disable=SC2016 # $0 and $@ are for the written script
    printf '#!/bin/sh\n"${0%%/*}/../none/%s" "$@" | grep -v "^pie \\|^PROPERTY clipped pie "\n' \
        "$host" >"$out/lost/$host"
    run "$b" "$out/lost" >"$out/lost/report" 2>&1 9>&-
    expect lost "0 of $per_family cases of pie" 'property clipped was not tested for pie'

    # The programs of this backend under the name of another one.
    other=fixed-point
    [ "$b" != "$other" ] || other=libm-math
    prepare backend
    cp "$out/none"/*-* "$out/backend/"
    run "$other" "$out/backend" >"$out/backend/report" 2>&1 9>&-
    expect backend "the host output does not start with .*${types[$other]}"

    # A build that fails must not leave the programs of an earlier one.
    prepare old
    if (export SWEEP_CASES=none && build "$out/old" "$b" "$host" "${targets[@]}") 2>/dev/null ||
        [ -n "$(ls "$out/old")" ]; then
        echo "not ok old: a failed build gave programs" && failed=1
    else
        echo "ok old: a failed build gives no program"
    fi
else
    for b in "${backends[@]}"; do
        prepare "$b"
        if one_backends "$b" >"$out/$b/build.err" 2>&1 &&
            build "$out/$b" "$b" "$host" "${targets[@]}" 2>>"$out/$b/build.err"; then
            run "$b" "$out/$b" >"$out/$b/report" 2>&1 9>&- &
        else
            cat "$out/$b/build.err" >"$out/$b/report"
            echo "FAIL build error" >"$out/$b/verdict"
        fi
    done
    built=$(now)
    wait
    for b in "${backends[@]}"; do
        cat "$out/$b/report"
        verdict=$(cat "$out/$b/verdict" 2>/dev/null || echo "FAIL did not finish")
        echo "$b: $verdict"
        [ "$verdict" = PASS ] || failed=1
    done
    echo "Build $(seconds "$begin" "$built")"
fi
echo "Wall time $(seconds "$begin" "$(now)")"
exit "$failed"
