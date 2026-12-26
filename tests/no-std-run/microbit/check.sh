#!/usr/bin/env bash
# Runs chart-bench's frdm-mcxa153 commands (commands.txt) on QEMU's microbit
# machine, a Cortex-M0 model, once per maths backend, and compares each RUN
# line with the host reference built from the same commit and backend.
#
#   tests/no-std-run/microbit/check.sh [backend...]    default: all five
#   tests/no-std-run/microbit/check.sh --self-test     proves that it fails
#
# Prints MATCH or DIFF per line, then flash, static RAM and stack of each
# image. Exits 1 on a difference, a missing or failed line, a panic, a fault,
# a timeout or a build failure (also when a backend does not fit), and 2 when
# it cannot run. Nothing expected is stored.
#
# QEMU_TIMEOUT  seconds one QEMU run may take (default 60)
# JOBS          compilers or runs at a time (default: from cores and free memory)
#
# Needs: qemu-system-arm, the Rust target thumbv6m-none-eabi.
set -euo pipefail

here=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
bench=$(cd "$here/../../../hardware/chart-bench" && pwd)
all_backends=(floating-point libm-math fixed-point cordic-math integer-math)
# READY and RUN fields that are compared; cycles, us and stack are measured on
# a board only.
fields=(name kind n radius ok draw fnv lit)
target=thumbv6m-none-eabi
qemu_timeout=${QEMU_TIMEOUT:-60}
# Build trees, images and outputs of the runs.
work=${CARGO_TARGET_DIR:-$here/target}/check
# QEMU aborts on a locked-up processor; leave no core file.
ulimit -c 0

die() {
    echo "check.sh: $*" >&2
    exit 2
}

# The compared fields of a RUN line, space separated, in the order of $fields.
pick() {
    local line=$1 f tok val out=""
    for f in "${fields[@]}"; do
        val="?"
        for tok in $line; do
            if [ "${tok%%=*}" = "$f" ]; then
                val=${tok#*=}
            fi
        done
        out+="$f=$val "
    done
    printf '%s' "${out% }"
}

# compare <backend> <qemu output> <host output>: MATCH or DIFF per line.
compare() {
    local backend=$1 status=0 i q h ends ready count
    local -a qemu_runs host_runs
    mapfile -t qemu_runs < <(grep '^RUN ' "$2" || true)
    mapfile -t host_runs < <(grep '^RUN ' "$3" || true)

    ready="READY board=frdm-mcxa153 backend=$backend"
    for f in "$2" "$3"; do
        if ! grep -qxF "$ready" "$f"; then
            echo "DIFF $backend: no line '$ready' in ${f##*/}"
            status=1
        fi
    done
    ends=$(grep -cx END "$2" || true)
    if [ "$ends" -ne "${#commands[@]}" ]; then
        echo "DIFF $backend: $ends END lines for ${#commands[@]} commands"
        status=1
    fi
    if [ "${#host_runs[@]}" -lt "${#commands[@]}" ]; then
        echo "DIFF $backend: the host printed ${#host_runs[@]} RUN lines"
        status=1
    fi

    count=${#host_runs[@]}
    if [ "${#qemu_runs[@]}" -gt "$count" ]; then
        count=${#qemu_runs[@]}
    fi
    for ((i = 0; i < count; i++)); do
        q="missing" h="missing"
        [ -z "${qemu_runs[i]:-}" ] || q=$(pick "${qemu_runs[i]}")
        [ -z "${host_runs[i]:-}" ] || h=$(pick "${host_runs[i]}")
        if [ "$q" != "$h" ]; then
            echo "DIFF $backend"
            echo "     qemu: $q"
            echo "     host: $h"
            status=1
        elif [[ " $q " != *" ok=1 "* ]]; then
            echo "DIFF $backend: the draw failed on both sides: $q"
            status=1
        else
            echo "MATCH $backend $q"
        fi
    done
    return "$status"
}

# build_images <name=features...>: builds the image once per argument and keeps
# it as <name>/image. One build tree and one build after the other, because the
# backends share nearly all dependencies. A failure is kept in
# <name>/image-failed: a failed link names the overflowed region and the number
# of bytes.
build_images() {
    local arg dir
    for arg in "$@"; do
        dir=$work/${arg%%=*}
        if (cd "$here" && cargo build -q --release --target "$target" --no-default-features \
            --features "${arg#*=}" --target-dir "$work/image-tree") >"$dir/image.txt" 2>&1; then
            cp "$work/image-tree/$target/release/microbit-check" "$dir/image"
        else
            mv "$dir/image.txt" "$dir/image-failed"
        fi
    done
}

# build_hosts <backend...>: the same for the host reference, as <backend>/host.
build_hosts() {
    local backend dir
    for backend in "$@"; do
        dir=$work/$backend
        if (cd "$bench" && CARGO_PROFILE_DEV_DEBUG=0 cargo build -q --example reference \
            --no-default-features --features "$backend" \
            --target-dir "$work/host-tree") >"$dir/host.log" 2>&1; then
            cp "$work/host-tree/debug/examples/reference" "$dir/host"
        else
            mv "$dir/host.log" "$dir/host-failed"
        fi
    done
}

# build <backends> <extra name=features...>: images and host references. The
# two cargo runs work at the same time, each with half of the jobs.
build() {
    local backends=$1 b
    local -a images=()
    shift
    for b in $backends; do
        images+=("$b=$b")
    done
    images+=("$@")
    for b in "${images[@]}"; do
        # Nothing of an earlier run may be compared.
        rm -rf "${work:?}/${b%%=*}"
        mkdir -p "$work/${b%%=*}"
    done
    export CARGO_BUILD_JOBS=$(((jobs + 1) / 2))
    build_images "${images[@]}" &
    [ "$jobs" -gt 1 ] || wait
    # shellcheck disable=SC2086
    build_hosts $backends
    wait
}

# run_image <name>: runs <name>/image; its output goes to <name>/qemu.txt.
run_image() {
    local dir=$work/$1 rc=0
    if [ ! -e "$dir/image" ]; then
        cat "$dir/image-failed"
        echo "DIFF $1: the image does not build"
        return 1
    fi
    timeout -k 5 "$qemu_timeout" qemu-system-arm -machine microbit \
        -display none -serial none -monitor none \
        -semihosting-config enable=on,target=native \
        -kernel "$dir/image" \
        </dev/null >"$dir/qemu.txt" 2>"$dir/qemu-err.txt" || rc=$?
    if [ "$rc" -ne 0 ]; then
        cat "$dir/qemu.txt" "$dir/qemu-err.txt"
        if [ "$rc" -eq 124 ] || [ "$rc" -eq 137 ]; then
            echo "DIFF $1: QEMU timed out after $qemu_timeout s"
        else
            echo "DIFF $1: QEMU ended with exit code $rc"
        fi
        return 1
    fi
}

# run_host <backend>: the host reference's lines, in <backend>/host.txt.
run_host() {
    local dir=$work/$1 cmd
    if [ ! -e "$dir/host" ]; then
        cat "$dir/host-failed"
        echo "DIFF $1: the host reference does not build"
        return 1
    fi
    for cmd in "${commands[@]}"; do
        # The command is passed as separate words; the reference joins them.
        # shellcheck disable=SC2086
        if ! timeout -k 5 "$qemu_timeout" "$dir/host" frdm-mcxa153 $cmd \
            >>"$dir/host.txt" 2>&1; then
            cat "$dir/host.txt"
            echo "DIFF $1: the host reference failed"
            return 1
        fi
    done
}

check_backend() {
    run_image "$1" || return 1
    run_host "$1" || return 1
    compare "$1" "$work/$1/qemu.txt" "$work/$1/host.txt" || return 1
    if ! grep '^SIZE ' "$work/$1/qemu.txt" | sed "s/^SIZE/SIZE $1/"; then
        echo "DIFF $1: no SIZE line"
        return 1
    fi
}

# parallel <function> <argument...>: runs the function once per argument, at
# most $jobs at a time, prints the outputs in order and fails if one failed.
parallel() {
    local fn=$1 arg failed=0
    shift
    for arg in "$@"; do
        while [ "$(jobs -rp | wc -l)" -ge "$jobs" ]; do
            wait -n || true
        done
        { "$fn" "$arg" && : >"$work/$arg/ok"; } >"$work/$arg/log" 2>&1 &
    done
    wait || true
    for arg in "$@"; do
        cat "$work/$arg/log"
        [ -e "$work/$arg/ok" ] || failed=1
    done
    return "$failed"
}

# expect_text <name> <text> <log>: the check has failed; was it for the
# expected reason?
expect_text() {
    if grep -qF -- "$2" "$3"; then
        echo "ok   $1: fails with '$(grep -m1 -F -- "$2" "$3")'"
    else
        cat "$3"
        echo "FAIL $1: failed without '$2'"
        return 1
    fi
}

# An image with an injected fault must fail, and for the right reason.
self_test_image() {
    local name=$1 text log=$work/$1/check.txt
    case $name in
        inject-panic) text="PANIC " ;;
        inject-fault) text="HARDFAULT " ;;
        inject-overflow) text="Lockup" ;;
        inject-hang) text="QEMU timed out" qemu_timeout=5 ;;
    esac
    if run_image "$name" >"$log" 2>&1; then
        echo "FAIL $name: the check passed"
        return 1
    fi
    expect_text "$name" "$text" "$log"
}

# self_test_lines <name> <text> <sed script>: the comparison must fail when the
# image's real output is edited with the script.
self_test_lines() {
    local dir=$work/floating-point
    local log=$dir/edited.log
    sed "$3" "$dir/qemu.txt" >"$dir/edited.txt"
    if cmp -s "$dir/qemu.txt" "$dir/edited.txt"; then
        echo "FAIL $1: the edit changed nothing"
        return 1
    fi
    if compare floating-point "$dir/edited.txt" "$dir/host.txt" >"$log"; then
        echo "FAIL $1: the check passed"
        return 1
    fi
    expect_text "$1" "$2" "$log"
}

self_test() {
    local failed=0 f i
    local -a faults=(inject-panic inject-fault inject-overflow inject-hang) images=()
    for i in "${faults[@]}"; do
        images+=("$i=floating-point,$i")
    done
    build floating-point "${images[@]}"
    parallel check_backend floating-point || return 1
    parallel self_test_image "${faults[@]}" || failed=1
    for f in "${fields[@]}"; do
        self_test_lines "changed $f" "DIFF floating-point" \
            "/name=bar6 /s/ $f=[^ ]*/ $f=0bad/" || failed=1
    done
    self_test_lines "missing RUN line" "qemu: missing" '/name=pie7r20 /d' || failed=1
    # shellcheck disable=SC2016
    self_test_lines "missing END" "1 END lines for 2 commands" '/^CMD run/,${/^END$/d}' || failed=1
    self_test_lines "other backend" "no line 'READY" 's/backend=.*/backend=none/' || failed=1
    self_test_lines "no output" "0 END lines" d || failed=1
    if [ "$failed" -ne 0 ]; then
        echo "== self-test failed" >&2
        return 1
    fi
    echo "== self-test passed"
}

command -v qemu-system-arm >/dev/null || die "qemu-system-arm not found"
mapfile -t commands <"$here/commands.txt"
[ "${#commands[@]}" -gt 0 ] || die "commands.txt is empty"

# At most one job per core and per 1.5 GB of available memory.
cores=$(nproc)
jobs=${JOBS:-}
if [ -z "$jobs" ]; then
    jobs=$cores
    by_memory=$(awk '/^MemAvailable:/ { print int($2 / 1500000) }' /proc/meminfo 2>/dev/null || true)
    if [ -n "$by_memory" ] && [ "$by_memory" -lt "$jobs" ]; then
        jobs=$by_memory
    fi
fi
[[ $jobs =~ ^[0-9]+$ ]] || die "JOBS must be a number"
[ "$jobs" -ge 1 ] || jobs=1

if [ "${1:-}" = "--self-test" ]; then
    [ $# -eq 1 ] || die "--self-test takes no arguments"
    self_test
    exit
fi

backends=("$@")
[ $# -gt 0 ] || backends=("${all_backends[@]}")
for b in "${backends[@]}"; do
    [[ " ${all_backends[*]} " == *" $b "* ]] || die "unknown backend '$b' (${all_backends[*]})"
done
echo "== QEMU microbit (Cortex-M0) against the host, $jobs jobs at a time"
build "${backends[*]}"
if parallel check_backend "${backends[@]}"; then
    echo "== all lines match"
else
    echo "== differences or failures found" >&2
    exit 1
fi
