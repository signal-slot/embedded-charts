#!/usr/bin/env bash
# Measures the peak stack of every operation in src/ops.rs on two emulated
# processors and compares it with budgets.txt, and the operation's picture or
# data with a host program built from the same sources with the same backend.
#
# Usage: check.sh [--budgets <file>] [--jobs <n>] [--timeout <seconds>]
#                 [--fault <kind>] [<backend>...]
#
#   <backend>    floating-point, integer-math, fixed-point, libm-math or
#                cordic-math; the first three if none is named
#   --budgets    another budget file (default: budgets.txt next to this script)
#   --jobs       backends at the same time (default: by cores and memory)
#   --timeout    limit in seconds for one QEMU run (default: 60)
#   --fault      build a deliberate fault into the images, for selftest.sh:
#                panic, hang, checksum or missing
#
# With all five backends named, a "note:" line names every budget that is above
# what the rule of README.md gives for the measured peaks. With fewer backends
# the largest peak is not known, so only a budget far above it is named. A note
# does not change the exit status.
#
# Exit status: 0 everything is within its budget and equals the host; 1 anything
# else that was found; 2 wrong usage, a malformed budget file or no usable QEMU.
#
# QEMU is $QEMU_SYSTEM_ARM and $QEMU_SYSTEM_RISCV32, else the one on PATH, else
# a copy unpacked from the distribution's packages (Debian/Ubuntu, no root
# needed) into $CONNECTED_DEPS_DIR, or target/ without that variable.
set -euo pipefail
export LC_ALL=C

ARM=thumbv6m-none-eabi
RISCV=riscv32imac-unknown-none-elf
TARGETS=("$ARM" "$RISCV")
# The library's type for each backend, which the programs print.
declare -A TYPE=([floating-point]=FloatingPointBackend [libm-math]=LibmBackend
    [fixed-point]=FixedPointBackend [integer-math]=IntegerBackend
    [cordic-math]=CordicBackend)
# Available memory wanted per backend built at the same time.
MIB_PER_JOB=1024

here=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
out=$here/target

die() {
    echo "check.sh: $*" >&2
    exit 2
}

budgets=$here/budgets.txt jobs='' limit=60 fault=''
backends=()
while [ "$#" -gt 0 ]; do
    case $1 in
        --budgets | --jobs | --timeout | --fault)
            [ "$#" -ge 2 ] || die "$1 needs a value"
            case $1 in
                --budgets) budgets=$2 ;;
                --jobs) jobs=$2 ;;
                --timeout) limit=$2 ;;
                --fault) fault=$2 ;;
            esac
            shift
            ;;
        -h | --help)
            sed -n '2,/^set /{/^set /d;s/^# \{0,1\}//;p}' "${BASH_SOURCE[0]}"
            exit 0
            ;;
        *)
            [[ -n $1 && -n ${TYPE[$1]:-} ]] || die "unknown option or backend '$1' (${!TYPE[*]})"
            # Twice the same one would share a directory.
            [[ " ${backends[*]} " == *" $1 "* ]] || backends+=("$1")
            ;;
    esac
    shift
done
[ "${#backends[@]}" -gt 0 ] || backends=(floating-point integer-math fixed-point)
[[ $limit =~ ^[1-9][0-9]*$ ]] || die "--timeout: not a positive number: $limit"
[[ -z $jobs || $jobs =~ ^[1-9][0-9]*$ ]] || die "--jobs: not a positive number: $jobs"
case $fault in
    '' | panic | hang | checksum | missing) ;;
    *) die "unknown fault '$fault'" ;;
esac
if [ ! -f "$budgets" ] || [ ! -r "$budgets" ]; then die "cannot read the budget file $budgets"; fi
awk '{ sub(/#.*/, "") } NF == 0 { next }
    NF != 2 || $1 !~ /^[a-z0-9_]+$/ || $2 !~ /^[1-9][0-9]*$/ {
        print FILENAME ":" FNR ": not \"<operation> <bytes>\": " $0; bad = 1; next }
    seen[$1]++ { print FILENAME ":" FNR ": " $1 " is named twice"; bad = 1 }
    { n++ }
    END { if (!n) { print "no budgets"; bad = 1 } exit bad }' "$budgets" >&2 ||
    die "malformed budget file"

# --------------------------------------------------------------------- QEMU

has_machine() { # <machine> <command...>
    local machine=$1 list
    shift
    list=$("$@" -machine help 2>/dev/null) && grep -q "^$machine " <<<"$list"
}

# Unpacks packages into a new directory and puts it in place only when it is
# complete.
unpack() { # <directory> <package...>
    local dir=$1 new deb
    shift
    mkdir -p "$(dirname "$dir")" && new=$(mktemp -d "$dir.XXXXXX") &&
        mkdir "$new/debs" "$new/root" || return 1
    echo "Fetching $1 and $(($# - 1)) libraries into $dir (no root needed)..." >&2
    if ! (cd "$new/debs" && apt-get download "$@") >&2; then
        rm -rf "${new:?}"
        return 1
    fi
    for deb in "$new"/debs/*.deb; do dpkg -x "$deb" "$new/root" || return 1; done
    if [ -e "$dir" ]; then mv -T "$dir" "$new/replaced" || return 1; fi
    mv -T "$new" "$dir"
}

missing_libraries() { # <package>
    local p
    apt-cache depends --recurse --no-recommends --no-suggests --no-conflicts \
        --no-breaks --no-replaces --no-enhances "$1" 2>/dev/null |
        grep '^lib' | sort -u | while read -r p; do
        dpkg-query -W -f='${Status}' "$p" 2>/dev/null | grep 'install ok installed' >/dev/null ||
            echo "$p"
    done
}

# Sets QEMU to the command, or ends the script: nothing passes without QEMU.
# The packages are tried in the order given, until one has the program.
find_qemu() { # <program> <machine> <packages> <directory> <variable>
    local program=$1 machine=$2 packages=$3 dir=$4 variable=$5 path arch package libs
    if [ -n "${!variable:-}" ]; then
        QEMU=("${!variable}")
        has_machine "$machine" "${QEMU[@]}" ||
            die "\$$variable (${!variable}) does not run or has no machine $machine"
        return
    fi
    QEMU=("$program")
    if has_machine "$machine" "${QEMU[@]}"; then return; fi
    arch=$(uname -m)
    path=$dir/root/usr/lib/$arch-linux-gnu:$dir/root/lib/$arch-linux-gnu
    QEMU=(env "LD_LIBRARY_PATH=$path${LD_LIBRARY_PATH:+:$LD_LIBRARY_PATH}"
        "$dir/root/usr/bin/$program")
    if has_machine "$machine" "${QEMU[@]}"; then return; fi
    if command -v apt-get >/dev/null && command -v dpkg >/dev/null; then
        for package in $packages; do
            if unpack "$dir" "$package" && has_machine "$machine" "${QEMU[@]}"; then return; fi
            mapfile -t libs < <(missing_libraries "$package")
            if [ "${#libs[@]}" -gt 0 ] && unpack "$dir" "$package" "${libs[@]}" &&
                has_machine "$machine" "${QEMU[@]}"; then return; fi
        done
    fi
    die "no usable $program with $machine; install ${packages// / or } or set $variable." \
        "Nothing was run."
}

# -------------------------------------------------------------- one backend

now() { date +%s%3N; }
seconds() { printf '%d.%03d s' $(($1 / 1000)) $(($1 % 1000)); }

# Compares one target's output with the host's and the budgets. Prints a FAIL
# line per finding and writes "<operation> <peak>" lines to <values>.
judge() { # <backend> <target> <host output> <target output> <values>
    awk -v backend="$1" -v target="$2" -v type="${TYPE[$1]}" -v values="$5" '
        function fail(text) { print "FAIL " target " " backend ": " text; bad = 1 }
        function read_fields(   i, eq) {
            split("", f)
            for (i = 2; i <= NF; i++) if ((eq = index($i, "=")))
                f[substr($i, 1, eq - 1)] = substr($i, eq + 1)
        }
        FNR == 1 { file++ }
        file == 1 { sub(/#.*/, ""); if (NF) budget[$1] = $2; next }
        /PANIC/ { fail("panic: " $0); next }
        $1 == "BEGIN" {
            read_fields(); begins[file]++
            if (f["backend"] != type)
                fail((file == 2 ? "host" : "target") " uses " f["backend"] ", not " type)
        }
        $1 == "END" { read_fields(); ends[file]++; count[file] = f["count"] }
        $1 == "PROBE" { read_fields(); probe[f["name"]] = f["peak"] }
        $1 == "OP" {
            read_fields(); name = f["name"]
            result = "ok=" f["ok"] " sum=" f["sum"] " lit=" f["lit"]
            if (file == 2) { host[name] = result; hosts++; next }
            if (name in got) fail(name ": printed twice")
            got[name] = result; peak[name] = f["peak"]; ops++
            if (f["ok"] != "1") fail(name ": the operation failed (" result ")")
            if (f["lit"] == "0") fail(name ": drew nothing")
        }
        END {
            if (begins[2] != 1 || ends[2] != 1 || count[2] != hosts)
                fail("the host output is not complete")
            if (begins[3] != 1 || ends[3] != 1 || count[3] != ops)
                fail("the target output is not complete")
            # The known depths of src/measure.rs.
            n = split("4 8 16 64 1000 4096 40000 400000", depth, " ")
            for (i = 1; i <= n; i++) if (probe["write_" depth[i]] != depth[i])
                fail("probe write_" depth[i] " measured \"" probe["write_" depth[i]] "\"")
            if (probe["write_523776"] != "overflow")
                fail("probe write_523776 did not report a used-up region")
            extra = probe["array_1024"] - 1024
            if (extra < 0 || extra > 128)
                fail("probe array_1024 measured \"" probe["array_1024"] "\"")
            for (name in budget) if (!(name in host))
                fail(name ": has a budget, but the host program does not run it")
            for (name in host) if (!(name in got)) fail(name ": missing from the target output")
            for (name in got) {
                if (!(name in host)) fail(name ": missing from the host output")
                else if (got[name] != host[name])
                    fail(name ": differs from the host: target " got[name] ", host " host[name])
                if (peak[name] !~ /^[1-9][0-9]*$/) {
                    fail(name ": no peak: \"" peak[name] "\"")
                    continue
                }
                print name, peak[name] > values
                if (!(name in budget))
                    fail(name ": measured " peak[name] " bytes, but has no budget")
                else if (peak[name] + 0 > budget[name] + 0)
                    fail(name ": measured " peak[name] " bytes, budget " budget[name])
            }
            exit bad
        }' "$budgets" "$3" "$4" | sort
    return "${PIPESTATUS[0]}"
}

# Runs an image once.
run_image() { # <target> <image> <output>
    local command
    if [ "$1" = "$ARM" ]; then
        command=("${QEMU_ARM[@]}" -machine mps2-an385 -serial none
            -semihosting-config "enable=on,target=native")
    else
        command=("${QEMU_RISCV[@]}" -machine virt -bios none -nodefaults -serial stdio)
    fi
    timeout -k 5 "$limit" "${command[@]}" -display none -monitor none \
        -kernel "$2" </dev/null >"$3" 2>"$3.err"
}

# The library must be built with the wanted maths backend and neither another one
# nor std: a second one of lower precedence computes the same values, so no line
# of the output would show it. Prints a FAIL line and returns 1 otherwise.
one_backend() { # <backend> <cargo tree arguments>...
    local backend=$1 tree features f found=0 extra='' where=host
    shift
    [[ " $* " =~ " --target "([^ ]+) ]] && where=${BASH_REMATCH[1]}
    if ! tree=$(cargo tree --quiet --locked -e normal --prefix none -f '{lib} {f}' "$@"); then
        echo "FAIL $where $backend: cargo tree failed"
        return 1
    fi
    features=$(awk '$1 == "embedded_charts" { print $2; exit }' <<<"$tree")
    for f in ${features//,/ }; do
        if [ "$f" = "$backend" ]; then
            found=1
        elif [[ $f =~ ^(std|[a-z]+-(math|point))$ ]]; then
            extra+=" $f"
        fi
    done
    if [ "$found" -ne 1 ] || [ -n "$extra" ]; then
        echo "FAIL $where $backend: embedded-charts is not built with this maths backend alone" \
            "(features: ${features:-none found})"
        return 1
    fi
}

# Builds, runs and judges one target. Prints the findings; returns 1 for any.
check_target() { # <backend> <target> <directory>
    local backend=$1 target=$2 dir=$3 rc=0 failed=0 start
    local image=$dir/$target/release/stack-check
    start=$(now)
    if ! "${CARGO[@]}" --target "$target" --target-dir "$dir" \
        --features "$backend${fault:+,fault-$fault}" 2>&1; then
        echo "FAIL $target $backend: the build failed"
        return 1
    fi
    if [ ! -f "$image" ]; then
        echo "FAIL $target $backend: the build left no image"
        return 1
    fi
    echo "time $target $backend: build $(seconds $(($(now) - start)))"
    one_backend "$backend" --manifest-path "$here/Cargo.toml" --no-default-features \
        --features "$backend" --target "$target" 2>&1 || failed=1
    start=$(now)
    run_image "$target" "$image" "$dir/$target.txt" || rc=$?
    # A second run must print the same; after a failed one it says nothing.
    if [ "$rc" -eq 0 ]; then
        run_image "$target" "$image" "$dir/$target.again.txt" || rc=$?
        if ! cmp "$dir/$target.txt" "$dir/$target.again.txt" 2>&1; then
            echo "FAIL $target $backend: two runs of one image differ"
            failed=1
        fi
    fi
    echo "time $target $backend: QEMU $(seconds $(($(now) - start)))"
    case $rc in
        0) ;;
        124 | 137)
            echo "FAIL $target $backend: timeout after $limit s"
            failed=1
            ;;
        *)
            echo "FAIL $target $backend: QEMU ended with exit status $rc"
            sed 's/^/     | /' "$dir/$target.txt.err"
            failed=1
            ;;
    esac
    judge "$backend" "$target" "$dir/host.txt" "$dir/$target.txt" "$dir/$target.values" || failed=1
    return "$failed"
}

# Writes "0" or "1" to $dir/status last: without it the job died.
check_backend() { # <backend> <directory>
    local backend=$1 dir=$2 failed=0 t
    # A refused build still runs: its figures and lines may help to say why.
    one_backend "$backend" --manifest-path "$here/Cargo.toml" --no-default-features \
        --features "$backend" 2>&1 || failed=1
    if ! "${CARGO[@]}" --target-dir "$dir" --features "$backend" 2>&1 ||
        ! "$dir/release/stack-check" >"$dir/host.txt"; then
        echo "FAIL host $backend: the host program was not built or failed"
        failed=1
    else
        for t in "${TARGETS[@]}"; do
            check_target "$backend" "$t" "$dir" || failed=1
        done
    fi
    echo "$failed" >"$dir/status"
}

# --------------------------------------------------------------------- main

begin=$(now)
mkdir -p "$out"
# Two checks at once would overwrite each other's images.
exec 9>"$out/check.lock"
flock 9

deps=${CONNECTED_DEPS_DIR:-$out}
find_qemu qemu-system-arm mps2-an385 qemu-system-arm "$deps/qemu-arm" QEMU_SYSTEM_ARM
QEMU_ARM=("${QEMU[@]}")
# Ubuntu 26.04 has this emulator in qemu-system-riscv, older releases have it in
# qemu-system-misc.
find_qemu qemu-system-riscv32 virt "qemu-system-riscv qemu-system-misc" "$deps/qemu-riscv32" \
    QEMU_SYSTEM_RISCV32
QEMU_RISCV=("${QEMU[@]}")
if command -v rustup >/dev/null; then
    for t in "${TARGETS[@]}"; do
        rustup target list --installed | grep -x "$t" >/dev/null || rustup target add "$t" >&2
    done
fi

# The profile in Cargo.toml is part of the measurement: nothing may override it,
# nor move the programs.
unset CARGO_BUILD_TARGET RUSTFLAGS CARGO_ENCODED_RUSTFLAGS CARGO_BUILD_RUSTFLAGS
for v in $(compgen -e); do
    case $v in CARGO_PROFILE_* | CARGO_TARGET_*_RUSTFLAGS) unset "$v" ;; esac
done

cores=$(nproc)
if [ -z "$jobs" ]; then
    mib=$(awk '/^MemAvailable:/ { print int($2 / 1024) }' /proc/meminfo)
    jobs=$((mib / MIB_PER_JOB))
    [ "$jobs" -le "$cores" ] || jobs=$cores
    [ "$jobs" -ge 1 ] || jobs=1
fi
[ "$jobs" -le "${#backends[@]}" ] || jobs=${#backends[@]}
CARGO=(cargo build --quiet --release --locked --jobs "$(((cores + jobs - 1) / jobs))"
    --manifest-path "$here/Cargo.toml" --no-default-features)

echo "$ARM: $("${QEMU_ARM[@]}" --version | sed -n 1p), mps2-an385 (a Cortex-M3 that runs Cortex-M0 code)"
echo "$RISCV: $("${QEMU_RISCV[@]}" --version | sed -n 1p), virt"
echo "$(rustc --version); $jobs backend(s) at a time${fault:+; deliberate fault: $fault}"
echo

for b in "${backends[@]}"; do
    dir=${out:?}/${b:?}
    mkdir -p "$dir"
    # Nothing of an earlier run may be judged, above all no old program.
    rm -f "${dir:?}/status" "${dir:?}/report" "${dir:?}/host.txt" "${dir:?}/release/stack-check"
    for t in "${TARGETS[@]}"; do
        rm -f "${dir:?}/${t:?}.txt" "${dir:?}/${t:?}.again.txt" "${dir:?}/${t:?}/release/stack-check"
        : >"$dir/$t.values"
    done
    while [ "$(jobs -pr | wc -l)" -ge "$jobs" ]; do wait -n || true; done
    check_backend "$b" "$dir" >"$dir/report" 2>&1 9>&- &
done
wait

failed=0
columns=()
for b in "${backends[@]}"; do
    cat "$out/$b/report"
    status=$(cat "$out/$b/status" 2>/dev/null || echo died)
    [ "$status" != died ] || echo "FAIL $b: the check of this backend died"
    [ "$status" = 0 ] || failed=1
    for t in "${TARGETS[@]}"; do columns+=("$out/$b/$t.values"); done
done

# One row per operation in the order of the budget file, then those without a
# budget. A missing value is "?".
echo
echo "Peak stack in bytes, thumbv6m / riscv32imac:"
echo
awk -v backends="${backends[*]}" '
    # The rule of README.md: 10 percent or 128 bytes above the peak, whichever
    # is more, rounded up to a multiple of 8.
    function rule_for(peak,   b) {
        b = int((peak * 11 + 9) / 10)
        if (b < peak + 128) b = peak + 128
        return int((b + 7) / 8) * 8
    }
    function row(name,   i, arm, riscv, max, line, found) {
        line = sprintf("| %-21s |", name)
        for (i = 1; i <= n; i++) {
            found += ((2 * i, name) in value) + ((2 * i + 1, name) in value)
            arm = ((2 * i, name) in value) ? value[2 * i, name] : "?"
            riscv = ((2 * i + 1, name) in value) ? value[2 * i + 1, name] : "?"
            if (arm + 0 > max + 0) max = arm + 0
            if (riscv + 0 > max + 0) max = riscv + 0
            line = line sprintf(" %14s |", arm " / " riscv)
        }
        printf "%s %7s | %6s |\n", line, max ? max : "?", (name in budget) ? budget[name] : "none"
        # The budgets follow from all five backends (there are no others), on
        # both targets: only then is the rule known.
        if (n == 5 && found == 2 * n) {
            if (budget[name] + 0 > rule_for(max))
                notes = notes "note: " name ": the budget of " budget[name] \
                    " bytes is above the " rule_for(max) \
                    " that the rule gives for the largest value, " max "\n"
        } else if (max && budget[name] > max * 1.25 + 256)
            notes = notes "note: " name ": the budget of " budget[name] \
                " bytes is far above the largest value of this run, " max "\n"
    }
    BEGIN {
        n = split(backends, b, " ")
        head = sprintf("| %-21s |", "operation")
        rule = "| --- |"
        for (i = 1; i <= n; i++) {
            head = head sprintf(" %-14s |", b[i])
            rule = rule " --: |"
        }
        print head " largest | budget |"
        print rule " --: | --: |"
    }
    # Some files can be empty, so the position comes from the argument list.
    FNR == 1 { for (i = 1; i < ARGC; i++) if (ARGV[i] == FILENAME) file = i }
    file == 1 { sub(/#.*/, ""); if (NF) { budget[$1] = $2; order[++ops] = $1 } next }
    { value[file, $1] = $2; if (!($1 in budget) && !extra[$1]++) order[++ops] = $1 }
    END { for (i = 1; i <= ops; i++) row(order[i]); printf "%s", (notes ? "\n" notes : "") }
' "$budgets" "${columns[@]}"

echo
echo "Wall time: $(seconds $(($(now) - begin)))"
if [ "$failed" -ne 0 ]; then
    echo "FAIL (see the FAIL lines above)"
else
    echo "PASS: ${#backends[@]} backend(s) on ${#TARGETS[@]} targets"
fi
exit "$failed"
