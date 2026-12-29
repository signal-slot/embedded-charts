#!/usr/bin/env bash
# Runs the library's data and scale code and five charts on an emulated
# Cortex-M33 with FPU (QEMU mps2-an505, thumbv8m.main-none-eabihf) with each of
# the five maths backends, and compares every CASE line with a host build of
# the same source and backend. Nothing is stored.
#
#   tests/no-std-run/an505-fpu/check.sh             all five backends
#   tests/no-std-run/an505-fpu/check.sh <backend>…  only these
#   tests/no-std-run/an505-fpu/check.sh selftest    show that failures are noticed
#
# Prints MATCH or DIFF for each CASE line. INFO lines (known differences) are
# shown for both sides and not compared. Exit 0: all match; 1: a difference, a
# missing line, a failed case, a panic, a fault, a timeout, an unused FPU or a
# failed build; 2: the check could not be set up.
#
# Needs: qemu-system-arm, the Rust target thumbv8m.main-none-eabihf and
# llvm-objdump (rustup component add llvm-tools).
#
# Environment: QEMU_TIMEOUT (seconds per run, 60), BUILD_TIMEOUT (seconds per
# cargo build, 900), JOBS (builds and runs at once; default from cores and
# free memory).
set -euo pipefail

here=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
cd "$here"
qemu_timeout=${QEMU_TIMEOUT:-60}
build_timeout=${BUILD_TIMEOUT:-900}
triple=thumbv8m.main-none-eabihf
name=an505-fpu-check
all_backends=(floating-point libm-math fixed-point integer-math cordic-math)
# CASE lines the host must print. Raise this number when cases are added.
min_cases=32
lose="" prebuilt="" # set by `selftest` only

die() {
    echo "check.sh: $*" >&2
    exit 2
}

for tool in cargo rustc qemu-system-arm timeout; do
    command -v "$tool" >/dev/null || die "$tool not found"
done
host_triple=$(rustc -vV | sed -n 's/^host: //p')
objdump="$(rustc --print sysroot)/lib/rustlib/$host_triple/bin/llvm-objdump"
[ -x "$objdump" ] || objdump=$(command -v llvm-objdump) ||
    die "no llvm-objdump (rustup component add llvm-tools)"

# build <target directory> <features> <target triple>…
build() {
    local dir=$1 features=$2 t
    shift 2
    # Else an old program runs when the new one gets another name.
    for t in "$@"; do rm -f "$dir/$t/release/$name"; done
    timeout "$build_timeout" cargo build -q --locked --release -j "$cargo_jobs" \
        "${@/#/--target=}" --target-dir "$dir" --no-default-features --features "$features"
}

# Shows that the image has FPU instructions for f32: how many of each kind.
# (Without --mcpu llvm-objdump prints them as <unknown>.)
fpu_instructions() {
    local list
    list=$("$objdump" -d --mcpu=cortex-m33 "$1" |
        grep -oE '[[:space:]]v(add|sub|mul|n?ml[as]|div|sqrt|fn?m[as]|cmpe?|sel[a-z]{2}|minnm|maxnm|cvt[a-z]?|rint[a-z]|abs|neg)\.[a-z0-9.]*f32[a-z0-9.]*' |
        tr -d '[:blank:]' | sort | uniq -c | sort -rn) || return 1
    awk '{printf "%s%s %s", (NR > 1 ? ", " : "FPU instructions in the image: "), $1, $2} END {print ""}' \
        <<<"$list"
}

# fpu_enabled <image output>: both FPU lines report an FPU (MVFR0) and access
# to it (CP10 and CP11 in CPACR), and at the end it has been used (FPCA).
fpu_enabled() {
    local lines line
    mapfile -t lines < <(grep '^FPU ' <<<"$1")
    [ "${#lines[@]}" -eq 2 ] || return 1
    for line in "${lines[@]}"; do
        [[ $line =~ mvfr0=([0-9a-f]{8})\ cpacr=([0-9a-f]{8}) ]] || return 1
        [ $((16#${BASH_REMATCH[1]})) -ne 0 ] || return 1
        [ $((16#${BASH_REMATCH[2]} >> 20 & 15)) -eq 15 ] || return 1
    done
    [[ ${lines[1]} == *" fpca=1" ]]
}

# compare <host output> <image output>: MATCH or DIFF per CASE line, by name,
# so a missing line does not shift the rest. Fails on any difference, on
# ok=0, on repeated or additional lines, and on fewer than min_cases host
# cases.
compare() {
    awk -v min="$min_cases" '
        FNR == 1 { file++ }
        $1 != "CASE" && $1 != "DONE" { next }
        { key = $1 == "DONE" ? "DONE" : $2 }
        file == 1 { host[key] = $0; order[++n] = key; next }
        key in image || !(key in host) { print "DIFF additional line: " $0; bad = 1; next }
        { image[key] = $0 }
        END {
            for (i = 1; i <= n; i++) {
                key = order[i]
                # Before image[key] is read, which would create it.
                got = key in image ? image[key] : "<missing line>"
                if (got == host[key]) {
                    print "MATCH " host[key]
                    if (host[key] ~ / ok=0 /) { print "FAIL " key ": ok=0 on both"; bad = 1 }
                } else {
                    print "DIFF " key
                    print "     host:  " host[key]
                    print "     image: " got
                    bad = 1
                }
            }
            if (!("DONE" in host)) { print "FAIL incomplete host output"; bad = 1 }
            cases = n - ("DONE" in host)
            if (cases < min) { print "FAIL the host printed " cases " cases, at least " min " expected"; bad = 1 }
            exit bad
        }' <(printf '%s\n' "$1") <(printf '%s\n' "$2")
}

# run_backend <backend> [extra image feature]
run_backend() {
    local backend=$1 extra=${2:-} dir elf host host_out image_out rc=0 status=0
    dir="$here/target/$backend"
    # selftest has built both already. Its cases run at once and share them, and
    # build removes them first, so a case must not build them again.
    [ -n "$prebuilt" ] || build "$dir" "$backend" "$host_triple" "$triple" ||
        { echo "FAIL $backend: build failed or timed out"; return 1; }
    host="$dir/$host_triple/release/$name"
    if [ -n "$extra" ]; then
        dir="$dir-$extra"
        build "$dir" "$backend,$extra" "$triple" ||
            { echo "FAIL $backend: build with $extra failed or timed out"; return 1; }
    fi
    elf="$dir/$triple/release/$name"

    host_out=$(timeout "$qemu_timeout" "$host" </dev/null) ||
        { echo "FAIL $backend: host program failed or timed out"; return 1; }

    fpu_instructions "$elf" ||
        { echo "FAIL $backend: no FPU instructions in the image"; status=1; }

    image_out=$(timeout "$qemu_timeout" qemu-system-arm -machine mps2-an505 \
        -cpu cortex-m33 -nographic -semihosting-config enable=on,target=native \
        -kernel "$elf" </dev/null 2>&1) || rc=$?
    # A failed run is still compared, to show which lines are missing.
    if [ "$rc" -eq 124 ]; then
        echo "FAIL $backend: QEMU timed out after ${qemu_timeout}s"
        status=1
    elif [ "$rc" -ne 0 ]; then
        echo "FAIL $backend: QEMU exit $rc"
        status=1
    fi
    grep -vE '^(CASE|INFO|DONE) ' <<<"$image_out" || true
    if [ "$rc" -eq 0 ] && ! fpu_enabled "$image_out"; then
        echo "FAIL $backend: the emulated FPU is missing, off or unused"
        status=1
    fi

    # For `selftest`: a case that is lost on both sides.
    if [ -n "${lose:-}" ]; then
        host_out=$(grep -v "^CASE $lose " <<<"$host_out")
        image_out=$(grep -v "^CASE $lose " <<<"$image_out")
    fi
    compare "$host_out" "$image_out" || status=1
    # Known differences, for information only.
    sed -n 's/^INFO /INFO host:  /p' <<<"$host_out"
    sed -n 's/^INFO /INFO image: /p' <<<"$image_out"
    return "$status"
}

# in_parallel <function> <item>…: runs the function for each item, $jobs at a
# time, then prints the logs in order. Fails if one fails.
in_parallel() {
    local fn=$1 item status=0
    shift
    logs=$(mktemp -d)
    trap 'rm -rf "$logs"' EXIT
    for item in "$@"; do
        while [ "$(jobs -rp | wc -l)" -ge "$jobs" ]; do
            wait -n || true
        done
        {
            rc=0
            "$fn" "$item" >"$logs/$item.log" 2>&1 || rc=$?
            echo "$rc" >"$logs/$item.rc"
        } &
    done
    wait
    for item in "$@"; do
        echo "== $item"
        cat "$logs/$item.log"
        [ "$(cat "$logs/$item.rc" 2>/dev/null)" = 0 ] || status=1
    done
    rm -r "$logs"
    return "$status"
}

# selftest_case <name>: the image is broken on purpose (selftest-lost: a case is
# removed from both outputs); the check has to fail with the message for that
# failure.
selftest_case() {
    local want out rc=0 extra=$1 lose=""
    case $1 in
        selftest-change) want='^     image: CASE .* sum=' ;;
        selftest-missing) want='^     image: <missing line>' ;;
        selftest-panic) want='^PANIC ' ;;
        selftest-hang) want='QEMU timed out' qemu_timeout=5 ;;
        selftest-lost) want='^FAIL the host printed [0-9]+ cases' extra="" lose=lttb ;;
    esac
    out=$(run_backend floating-point "$extra" 2>&1) || rc=$?
    grep -E -m6 '^(FAIL|PANIC|DIFF|     (host|image): )' <<<"$out" || true
    if [ "$rc" -eq 1 ] && grep -qE "$want" <<<"$out"; then
        echo "SELFTEST PASS $1: exit $rc"
    else
        echo "SELFTEST FAIL $1: exit $rc, expected 1 and /$want/"
        return 1
    fi
}

# One job more than cores, so that the fifth backend does not wait for a slot
# on four cores (the long final step of a build uses one core), and 1.5 GB of
# available memory each.
cores=$(nproc)
mem_kb=$(awk '/^MemAvailable:/{print $2}' /proc/meminfo 2>/dev/null || true)
jobs=${JOBS:-$((${mem_kb:-0} / 1572864))}
[ "$jobs" -le $((cores + 1)) ] || jobs=$((cores + 1))
[ "$jobs" -ge 1 ] || jobs=1
cargo_jobs=$((cores > jobs ? cores / jobs : 1))

mkdir -p "$here/target"
# Two checks at once would overwrite each other's programs and logs.
exec 9>"$here/target/check.lock"
flock 9

if [ "${1:-}" = selftest ]; then
    [ $# -eq 1 ] || die "selftest takes no other arguments"
    cargo_jobs=$cores build "$here/target/floating-point" floating-point "$host_triple" "$triple" ||
        { echo "== selftest failed: build failed or timed out" >&2; exit 1; }
    prebuilt=1
    in_parallel selftest_case selftest-change selftest-missing selftest-panic selftest-hang selftest-lost ||
        { echo "== selftest failed" >&2; exit 1; }
    echo "== selftest passed"
    exit 0
fi

backends=("$@")
[ $# -gt 0 ] || backends=("${all_backends[@]}")
for b in "${backends[@]}"; do
    [[ " ${all_backends[*]} " == *" $b "* ]] || die "unknown backend '$b' (${all_backends[*]})"
done
if in_parallel run_backend "${backends[@]}"; then
    echo "== all backends match (${SECONDS}s)"
else
    echo "== differences or failures found (${SECONDS}s)" >&2
    exit 1
fi
