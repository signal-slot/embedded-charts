#!/usr/bin/env bash
# Runs the four seeded sweeps (sweep-charts, sweep-aa, sweep-data, sweep-view)
# on an ESP32 emulated by Espressif's QEMU and compares every line with the
# sweep's host program of the same source tree and maths backend.
#
#   check.sh [backend...]    default: all five
#
# Backends: floating-point libm-math fixed-point integer-math cordic-math.
#
# Needs the esp Rust toolchain with xtensa-esp32-elf-gcc on PATH
# (. ~/export-esp.sh), espflash and Espressif's qemu-system-xtensa; README.md
# says how to get them.
#
# Environment:
#   QEMU_XTENSA         the QEMU to use. Else
#                       $CONNECTED_DEPS_DIR/qemu-esp/x/qemu/bin/qemu-system-xtensa,
#                       else qemu-system-xtensa on PATH
#   QEMU_TIMEOUT        seconds one QEMU run may take (default 120)
#   JOBS                QEMU runs at the same time (default: one per core)
#   ESP32_SWEEPS_FAULT  for selftest.sh only: sum, missing, panic or hang builds
#                       images with that fault
#
# Exit status: 0 every line is equal; 1 a value differs, a case is missing or
# extra, a family is lost or mostly useless, a second maths backend, a panic, a
# timeout or a failed build; 2 the check cannot run; 3 the only differences are
# values that are NaN on both sides.
set -euo pipefail
export LC_ALL=C
# CDPATH changes where a relative `cd` goes; the others change what is built.
unset CDPATH CARGO_BUILD_TARGET CARGO_TARGET_DIR RUSTFLAGS CARGO_ENCODED_RUSTFLAGS

here=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
sweeps=(charts aa data view)
# The library's name of each backend, which a sweep prints first.
declare -A types=(
    [floating-point]=FloatingPointBackend
    [libm-math]=LibmBackend
    [fixed-point]=FixedPointBackend
    [integer-math]=IntegerBackend
    [cordic-math]=CordicBackend
)
all_backends=(floating-point libm-math fixed-point integer-math cordic-math)
# Cargo locks a target directory, so each queue of image builds has its own.
declare -A queues=([charts]=image-1 [data]=image-1 [aa]=image-2 [view]=image-2)
# Fewer cases than this mean that a sweep itself is broken.
min_cases=200
# The least cases of each family of a sweep: a family that is lost in the image
# and in the host program shows nowhere else. At least half of its cases must be
# ok and, if the line has a lit count, light a pixel. SWEEP_CASES sets the count
# of the charts and aa sweeps.
each=${SWEEP_CASES:-40}
declare -A families=(
    [charts]="line=$each smoothed_line=$each curve=$each bar=$each
        stacked_bars=$each stacked_lines=$each pie=$each donut=$each scatter=$each
        gauge=$each heatmap=$each box_plot=$each error_bars=$each"
    [aa]="fill_linear=$each fill_linear_blend=$each fill_radial=$each
        fill_radial_blend=$each fill_pattern=$each fill_palette=$each"
    [data]="ring=120 mean=60 median=60 min-max=60 first=60 last=60 max=60 min=60 group-stats=60
        lttb=120 uniform=60 stream-buffer=60 pipeline=60 bounds=120 log-scale=180 linear-scale=120"
    [view]="axis_f32=96 axis_i32=48 ticks_log=32 nice_range=48 grid=80 grid_axes=48 legend=96
        dashboard=80 cells=48 interact=112"
)
# These need the library's anti-aliasing, which only floating-point has.
marks="aa_line=$each aa_polyline=$each aa_polyline_iter=$each aa_circle=$each
    aa_ring=$each aa_sector=$each aa_line_chart=$each aa_smoothed_chart=$each
    aa_animated_chart=$each aa_pie_chart=$each aa_donut_chart=$each aa_scatter_chart=$each"

die() {
    echo "check.sh: $*" >&2
    exit 2
}

backends=()
for arg in "$@"; do
    case $arg in
        -h | --help)
            sed -n '2,/^set /{/^#/s/^# \{0,1\}//p}' "${BASH_SOURCE[0]}"
            exit 0
            ;;
    esac
    if [ -z "$arg" ] || [ -z "${types[$arg]:-}" ]; then
        die "unknown backend '$arg' (${all_backends[*]})"
    fi
    # Twice the same one would share its files.
    [[ " ${backends[*]} " == *" $arg "* ]] || backends+=("$arg")
done
[ "${#backends[@]}" -gt 0 ] || backends=("${all_backends[@]}")
limit=${QEMU_TIMEOUT:-120}
[[ $limit =~ ^[1-9][0-9]*$ ]] || die "QEMU_TIMEOUT must be whole seconds"
jobs=${JOBS:-$(nproc)}
[[ $jobs =~ ^[1-9][0-9]*$ ]] || die "JOBS must be a positive number"
fault=${ESP32_SWEEPS_FAULT:-}
case $fault in
    "" | sum | missing | panic | hang) ;;
    *) die "unknown ESP32_SWEEPS_FAULT '$fault'" ;;
esac

# --------------------------------------------------------------------- tools

for tool in cargo rustup flock timeout; do
    command -v "$tool" >/dev/null || die "$tool is missing"
done
rustup run esp rustc -V >/dev/null 2>&1 ||
    die "the esp Rust toolchain is missing; install it with 'espup install' (README.md)"
command -v xtensa-esp32-elf-gcc >/dev/null ||
    die "xtensa-esp32-elf-gcc is not on PATH; run '. ~/export-esp.sh' (README.md)"
command -v espflash >/dev/null || die "espflash is missing (README.md)"
qemu=${QEMU_XTENSA:-}
if [ -z "$qemu" ]; then
    qemu=${CONNECTED_DEPS_DIR:-/nonexistent}/qemu-esp/x/qemu/bin/qemu-system-xtensa
    [ -x "$qemu" ] || qemu=$(command -v qemu-system-xtensa) ||
        die "Espressif's qemu-system-xtensa is missing; set QEMU_XTENSA (README.md)"
fi
# Upstream QEMU has no esp32 machine.
machines=$("$qemu" -machine help 2>/dev/null || true)
grep -q '^esp32 ' <<<"$machines" ||
    die "qemu-system-xtensa: $qemu does not run or has no esp32 machine; set QEMU_XTENSA (README.md)"
host_triple=$(cd "$here/../sweep-data" && rustc -vV | sed -n 's/^host: //p')
[ -n "$host_triple" ] || die "rustc -vV names no host target"

# --------------------------------------------------------------------- locks

# packages LOCKFILE: name and version of embedded-charts and of all it depends on.
packages() {
    awk '
        /^\[\[package\]\]/ { name = ""; listing = 0 }
        /^name = / { name = $3; gsub(/"/, "", name) }
        /^version = / && name != "" {
            version = $3; gsub(/"/, "", version)
            id = name " " version; ids[id] = 1; only[name] = id
        }
        /^dependencies = \[/ { listing = 1; next }
        /^\]/ { listing = 0 }
        listing { gsub(/[",]/, ""); deps[id] = deps[id] $1 " " $2 "\n" }
        END {
            todo[n = 1] = only["embedded-charts"]
            for (i = 1; i <= n; i++) {
                id = todo[i]
                if (id in seen) continue
                seen[id] = 1; print id
                count = split(deps[id], list, "\n")
                for (k = 1; k < count; k++) {
                    # A version is given only if the file has several.
                    split(list[k], part, " ")
                    todo[++n] = (part[2] != "") ? part[1] " " part[2] : only[part[1]]
                }
            }
        }' "$1" | sort
}

# The image and the host program must contain the same code.
check_locks() {
    local sweep image other line status=0
    image=$(packages "$here/Cargo.lock")
    for sweep in "${sweeps[@]}"; do
        other=$(packages "$here/../sweep-$sweep/Cargo.lock")
        if [ "$(wc -l <<<"$other")" -lt 2 ]; then
            echo "FAILED lock files: no dependencies found in sweep-$sweep/Cargo.lock"
            status=1
        fi
        while read -r line; do
            echo "FAILED lock files: sweep-$sweep has $line, the image does not"
            status=1
        done < <(comm -23 <(echo "$other") <(echo "$image"))
    done
    [ "$status" -ne 0 ] || echo "lock files: the shared crates have the same versions"
    return "$status"
}

# -------------------------------------------------------------------- builds

mkdir -p "$here/target"
exec 9>"$here/target/check.lock"
flock 9 # two checks at once would overwrite each other's files
# Nothing of an earlier run may be used: neither its programs nor its logs.
results=$here/target/results
rm -rf "$results"
mkdir "$results"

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

# build_image BACKEND SWEEP DIR [FEATURE]: DIR/flash.bin
build_image() {
    local features="$2 $1 ${4:-} ${fault:+fault-$fault}" dir=$3
    local queue=${queues[$2]}
    local elf=$here/target/$queue/xtensa-esp32-none-elf/release/esp32-sweeps
    rm -f "$elf" || return 1
    # The directory selects the toolchain and .cargo/config.toml.
    (cd "$here" && env -u RUSTUP_TOOLCHAIN cargo build --quiet --release --locked \
        --target-dir "target/$queue" --no-default-features --features "$features") || return 1
    [ -s "$elf" ] || { echo "no new program $elf"; return 1; }
    (cd "$here" && unset RUSTUP_TOOLCHAIN && one_backend "$1" --target xtensa-esp32-none-elf \
        --no-default-features --features "$features") || return 1
    cp "$elf" "$dir/image.elf" || return 1
    ESPFLASH_SKIP_UPDATE_CHECK=true espflash save-image --chip esp32 \
        --flash-size 4mb --merge "$dir/image.elf" "$dir/flash.bin" || return 1
    [ -s "$dir/flash.bin" ] || { echo "no new flash image $dir/flash.bin"; return 1; }
    # The eFuses: all zero except the chip revision, v3.0.
    { head -c 13 /dev/zero && printf '\x80' && head -c 8 /dev/zero &&
        printf '\x10' && head -c 101 /dev/zero; } >"$dir/efuse.bin"
}

# build_host BACKEND SWEEP DIR [FEATURE]: DIR/host
build_host() {
    local program=$here/target/host/$host_triple/release/sweep-$2
    rm -f "$program" || return 1
    (cd "$here/../sweep-$2" && cargo build --quiet --release --locked \
        --target-dir "$here/target/host" --target "$host_triple" \
        --no-default-features --features "$1 ${4:-}") || return 1
    [ -s "$program" ] || { echo "no new program $program"; return 1; }
    (cd "$here/../sweep-$2" && one_backend "$1" --target "$host_triple" \
        --no-default-features --features "$1 ${4:-}") || return 1
    cp "$program" "$3/host"
}

# build KIND ARGUMENT...
build() {
    case $1 in
        image) build_image "${@:2}" ;;
        host) build_host "${@:2}" ;;
    esac
}

# build_all FEATURE BACKEND/SWEEP...: two queues for the images and one for the
# host programs at the same time. DIR/built-<kind> marks a success.
build_all() {
    local feature=$1 queue kind id dir
    shift
    for queue in image-1 image-2 host; do
        kind=${queue%-*}
        for id in "$@"; do
            [ "$kind" = host ] || [ "${queues[${id#*/}]}" = "$queue" ] || continue
            dir=$results/$id${feature:+-$feature}
            mkdir -p "$dir"
            if build "$kind" "${id%/*}" "${id#*/}" "$dir" "$feature" >"$dir/build-$kind.txt" 2>&1; then
                touch "$dir/built-$kind"
            fi
        done 9>&- &
    done
    wait
}

# ---------------------------------------------------------------------- runs

# run DIR: the outputs DIR/target.txt and DIR/host.txt. The image never ends, so
# QEMU is stopped after its line DONE or a panic. DIR/ended says how it ended.
run() {
    local dir=$1 pid code=0
    "$dir/host" >"$dir/host.txt" 2>"$dir/host-stderr.txt" </dev/null || code=$?
    echo "$code" >"$dir/host-status"
    rm -f "$dir/serial.txt" || return 1
    # -serial file: (with stdio and no terminal QEMU printed nothing).
    timeout --kill-after=5 "$limit" "$qemu" -display none -monitor none \
        -serial "file:$dir/serial.txt" -machine esp32 \
        -drive "file=$dir/flash.bin,if=mtd,format=raw" \
        -drive "file=$dir/efuse.bin,if=none,format=raw,id=efuse" \
        -global driver=nvram.esp32.efuse,property=drive,value=efuse \
        </dev/null >"$dir/qemu.txt" 2>&1 &
    pid=$!
    while kill -0 "$pid" 2>/dev/null; do
        if grep -qsE $'^(DONE\r?$|PANIC )' "$dir/serial.txt"; then
            # Time for the rest of a panic message.
            ! grep -qs '^PANIC ' "$dir/serial.txt" || sleep 1
            kill "$pid" 2>/dev/null || true
            break
        fi
        sleep 0.2
    done
    code=0
    wait "$pid" || code=$?
    touch "$dir/serial.txt"
    # Without the boot output.
    tr -d '\r' <"$dir/serial.txt" | sed '1,/^IMAGE$/d' >"$dir/target.txt"
    if grep -q '^PANIC ' "$dir/serial.txt"; then
        echo panic
    elif grep -qx DONE "$dir/target.txt"; then
        echo "done"
    elif [ "$code" -eq 124 ] || [ "$code" -eq 137 ]; then
        echo timeout
    else
        echo "exit status $code"
    fi >"$dir/ended"
}

# run_all DIR...: $jobs at a time
run_all() {
    local dir running=0
    for dir in "$@"; do
        if [ "$running" -ge "$jobs" ]; then
            wait -n || true
            running=$((running - 1))
        fi
        run "$dir" 9>&- &
        running=$((running + 1))
    done
    wait
}

# ------------------------------------------------------------------- compare

# complete LABEL BACKEND DIR TRACE: fails unless both programs were built, ended
# well and printed a complete sweep, the host with useful cases of every family.
complete() {
    local label=$1 type=${types[$2]} dir=$3 trace=$4 kind side ended message status=0
    local wanted=${families[${1%% *}]}
    [ "${1%% *}:$2" != aa:floating-point ] || wanted+=" $marks"
    for kind in image host; do
        if [ ! -e "$dir/built-$kind" ]; then
            echo "FAILED $label: build ($kind)"
            tail -n 20 "$dir/build-$kind.txt" | sed 's/^/    /'
            status=1
        fi
    done
    [ "$status" -eq 0 ] || return 1
    ended=$(cat "$dir/ended" 2>/dev/null || echo "without a result")
    case $ended in
        done) ;;
        panic)
            message=$(tr -d '\r' <"$dir/serial.txt" | sed -n '/^PANIC /,$p' | head -n 2 | paste -sd ' ')
            echo "PANIC $label: ${message#PANIC }"
            return 1
            ;;
        timeout)
            echo "TIMEOUT $label: no end within $limit s, last line '$(tail -n 1 "$dir/target.txt")'"
            return 1
            ;;
        *)
            echo "FAILED $label: QEMU ended by itself ($ended)"
            tail -n 5 "$dir/qemu.txt" | sed 's/^/    /'
            return 1
            ;;
    esac
    if [ "$(cat "$dir/host-status")" != 0 ]; then
        echo "FAILED $label: the host program ended with exit status $(cat "$dir/host-status")"
        return 1
    fi
    sed -i '/^DONE$/d' "$dir/target.txt"
    for side in host target; do
        awk -v label="$label" -v side="$side" -v type="$type" -v trace="$trace" \
            -v min="$min_cases" -v families="${wanted//$'\n'/ }" '
            function fail(text) { print "FAILED " label ": " side ": " text; bad = 1; exit 1 }
            NR == 1 {
                name = $0; sub(/.*[ :=]/, "", name)
                if (name != type || !/^(BEGIN|BACKEND) /) fail("wrong backend: " $0)
                next
            }
            ended { fail("a line after END: " $0) }
            /^END / {
                for (i = 2; i <= NF; i++) { split($i, part, "="); sum += part[2] }
                ended = 1; next
            }
            trace && /^(TRACE |  )/ { next }
            $1 == "CASE" ? $3 ~ /^[0-9]+$/ && NF >= 5 : $2 ~ /^[0-9]+$/ && NF == 5 {
                cases++
                name = $1 == "CASE" ? $2 : $1
                n[name]++
                if (($1 == "CASE" ? $4 : $3) == "ok" && $NF != "lit=0") useful[name]++
                next
            }
            { fail("not a case: " $0) }
            END {
                if (bad) exit 1
                if (!NR) fail("no output")
                if (!ended) fail("no END line")
                if (sum != cases) fail(cases + 0 " cases, but " sum + 0 " in the END line")
                if (cases < min) fail("only " cases " cases")
                # compare() holds the target to the lines of the host.
                if (side != "host") exit 0
                count = split(families, wanted, " ")
                for (i = 1; i <= count; i++) {
                    split(wanted[i], want, "=")
                    name = want[1]
                    if (n[name] + 0 < want[2] + 0) {
                        print "FAILED " label ": host: " n[name] + 0 " cases of " name ", fewer than " want[2]; bad = 1
                    } else if (2 * useful[name] < n[name]) {
                        print "FAILED " label ": host: only " useful[name] + 0 " useful cases of " n[name] " of " name; bad = 1
                    }
                }
                exit bad
            }' "$dir/$side.txt" || status=1
    done
    return "$status"
}

# compare LABEL DIR: every line. Returns 0 if all are equal, 4 if lines differ
# but no case is missing, extra or doubled, else 1.
compare() {
    awk -v label="$1" '
        # The seed is in the first line, the numbers of cases are in the last.
        FNR == 1 || $1 == "END" { frame[NR != FNR] = frame[NR != FNR] $0 "; "; next }
        { key = ($1 == "CASE") ? $2 " " $3 : $1 " " $2 }
        NR == FNR {
            if (key in host) { print "TWICE " label ": host: " key; bad = 1 }
            host[key] = $0; order[++n] = key; next
        }
        key in target { print "TWICE " label ": " key; bad = 1 }
        { target[key] = $0 }
        !(key in host) { print "EXTRA " label ": " key; bad = 1 }
        END {
            for (i = 1; i <= n; i++) {
                key = order[i]
                if (!(key in target)) {
                    print "MISSING " label ": " key; bad = 1
                } else if (target[key] != host[key]) {
                    print "DIFF " label ": " key ": " target[key] " | host " host[key]
                    differ++
                } else equal++
            }
            if (!bad && frame[0] != frame[1]) {
                print "DIFF " label ": " frame[1] "| host " frame[0]; bad = 1
            }
            print (bad || differ ? "FAILED " : "MATCH ") label ": " equal + 0 " of " n " cases equal"
            exit bad ? 1 : differ ? 4 : 0
        }' "$2/host.txt" "$2/target.txt"
}

# explain LABEL PLAIN TRACE: the same comparison on every value the cases
# returned. PLAIN and TRACE are the directories of the two builds. Returns 3 if
# all differing values are NaN on both sides, else 1.
explain() {
    local label=$1 side
    # The trace must describe the run that is judged.
    for side in host target; do
        if ! grep -vE '^(TRACE |  )' "$3/$side.txt" | cmp -s - "$2/$side.txt"; then
            echo "FAILED $label: $side: the traced build gives other results than the plain one"
            return 1
        fi
    done
    awk -v label="$label" '
        # A returned f32: "  <label> <bits> <value>".
        function is_nan(line,   f, n) {
            n = split(line, f, " ")
            return line ~ /^  / && f[n] == "NaN" && length(f[n - 1]) == 8 &&
                f[n - 1] ~ /^[7f]f[89a-f][0-9a-f]*$/
        }
        # The line without the bits of a NaN, or of a case without its checksums.
        function rest(line,   f, n, i, text) {
            n = split(line, f, " ")
            for (i = 1; i <= n; i++)
                if (!(line ~ /^CASE / ? length(f[i]) == 16 && f[i] ~ /^[0-9a-f]*$/ : i == n - 1))
                    text = text " " f[i]
            return text
        }
        function report(kind, text) { print kind " " label ": " text }
        NR == FNR { host[FNR] = $0; hosts = FNR; next }
        FNR == 1 || $1 == "END" { next }
        # Both sides print the same labels in the same order, or they differ.
        /^TRACE / { key = $2 " " $3; nans = other = 0 }
        /^CASE / {
            cases++
            if (other) {
                report("DIFF", key ": " other " value(s) differ, first: " first); bad = 1
            } else if ($0 == host[FNR]) {
                if (nans) { report("DIFF", key ": values differ but not the checksum"); bad = 1 }
                else equal++
            } else if (!nans || rest($0) != rest(host[FNR])) {
                report("DIFF", key ": " $0 " | host " host[FNR] ", not explained by NaN"); bad = 1
            } else {
                report("NAN", key ": all " nans " differing value(s) are NaN on both sides")
                if (!($2 in family)) names[++m] = $2
                family[$2]++; nancases++; values += nans
            }
            next
        }
        $0 != host[FNR] {
            if (is_nan($0) && is_nan(host[FNR]) && rest($0) == rest(host[FNR])) nans++
            else if (!other++) first = $0 " | host " host[FNR]
        }
        END {
            if (FNR != hosts) { report("DIFF", "the traces have " FNR " and " hosts " lines"); bad = 1 }
            text = equal + 0 " of " cases " cases equal, " nancases + 0 " differ only in the bits of NaN"
            for (i = 1; i <= m; i++)
                list = list (i > 1 ? ", " : "") names[i] " " family[names[i]]
            if (m) text = text " (" list "; " values " values)"
            if (!bad && !nancases) bad = 1
            report(bad ? "FAILED" : "NAN-ONLY", text)
            exit bad ? 1 : 3
        }' "$3/host.txt" "$3/target.txt"
}

# ---------------------------------------------------------------------- main

began=$SECONDS
echo "== $("$qemu" --version | head -n 1), machine esp32; $(cd "$here" && env -u RUSTUP_TOOLCHAIN rustc -V)"
status=0
check_locks || status=1

ids=()
for backend in "${backends[@]}"; do
    for sweep in "${sweeps[@]}"; do ids+=("$backend/$sweep"); done
done

# built SUFFIX ID...: the directories in which both programs exist
built() {
    local suffix=$1 id
    shift
    for id in "$@"; do
        [ ! -e "$results/$id$suffix/built-image" ] ||
            [ ! -e "$results/$id$suffix/built-host" ] || echo "$results/$id$suffix"
    done
}

build_all "" "${ids[@]}"
mapfile -t dirs < <(built "" "${ids[@]}")
run_all "${dirs[@]}"

declare -A verdict=()
traced=()
for id in "${ids[@]}"; do
    dir=$results/$id label="${id#*/} ${id%/*}"
    code=1
    if complete "$label" "${id%/*}" "$dir" "" >"$dir/verdict.txt"; then
        code=0
        compare "$label" "$dir" >"$dir/verdict.txt" || code=$?
    fi
    # Only the data sweep has a trace.
    if [ "$code" -eq 4 ] && [ "${id#*/}" = data ]; then
        traced+=("$id")
        continue
    fi
    verdict[$id]=$code
    cat "$dir/verdict.txt"
done

if [ "${#traced[@]}" -gt 0 ]; then
    build_all trace "${traced[@]}"
    mapfile -t dirs < <(built -trace "${traced[@]}")
    run_all "${dirs[@]}"
    for id in "${traced[@]}"; do
        dir=$results/$id label="${id#*/} ${id%/*}"
        code=1
        if complete "$label" "${id%/*}" "$dir-trace" 1 >"$dir/explained.txt"; then
            code=0
            explain "$label" "$dir" "$dir-trace" >"$dir/explained.txt" || code=$?
        else
            echo "the trace run failed; the differences are:"
            cat "$dir/verdict.txt"
        fi
        verdict[$id]=$code
        cat "$dir/explained.txt"
    done
fi

echo
printf '%-16s' backend "${sweeps[@]}"
echo
for backend in "${backends[@]}"; do
    printf '%-16s' "$backend"
    for sweep in "${sweeps[@]}"; do
        case ${verdict[$backend/$sweep]:-none} in
            0) word=equal ;;
            3)
                word=NaN-only
                [ "$status" -eq 1 ] || status=3
                ;;
            *)
                word=FAILED
                status=1
                ;;
        esac
        printf '%-16s' "$word"
    done
    echo
done
case $status in
    0) text="passed: every line is equal" ;;
    3) text="only values that are NaN on both sides differ" ;;
    *) text=FAILED ;;
esac
echo "== $text, $((SECONDS - began)) s (outputs: $results)"
exit "$status"
