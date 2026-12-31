#!/usr/bin/env bash
# Builds the image of ../riscv-virt for riscv32imc-unknown-none-elf (no atomic
# instructions, as on the ESP32-C3), runs it on QEMU's riscv32 `virt` machine
# with the atomic extension switched off, and compares every line with a host
# program built from the same sources with the same maths backend. It also fails
# if a scenario of ../scenarios.txt is missing or the host drew an empty frame.
#
# Usage: check.sh [--timeout <seconds>] [--fault <kind>] [--compare] [<backend>...]
#
#   <backend>    floating-point, libm-math, fixed-point, integer-math or
#                cordic-math; all five if none is named
#   --timeout    limit for one QEMU run (default: 120)
#   --fault      build a deliberate fault of riscv-virt into the image, so that
#                the check must fail: panic, trap, hang, sum or missing
#   --compare    build and run nothing; compare the outputs that the last run
#                left in target/<backend>/ again
#
# Exit status: 0 every line of every backend matches and no image contains an
# atomic instruction; 1 any difference, atomic instruction, panic, trap,
# timeout, build failure or QEMU error; 2 wrong usage, missing tool or a QEMU
# that does not trap on atomic instructions. A failing backend does not stop the
# others.
#
# QEMU is found and, if need be, fetched as ../riscv-virt/check.sh does it.
set -euo pipefail
export LC_ALL=C
# The caller must not decide what is built or where it is put. CDPATH would
# also send the `cd` of HERE below to another checkout.
unset CARGO_BUILD_TARGET CARGO_BUILD_RUSTFLAGS RUSTFLAGS CARGO_ENCODED_RUSTFLAGS CDPATH

TARGET=riscv32imc-unknown-none-elf
# Zawrs needs A, so QEMU refuses a=false without switching it off too.
CPU=rv32,a=false,zawrs=false
ALL=(floating-point libm-math fixed-point integer-math cordic-math)

HERE=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
LIB=$(dirname "$HERE")
IMAGE=$LIB/riscv-virt
OUT=$HERE/target
# Read by the code that is taken over below.
# shellcheck disable=SC2034
QEMU_DIR=${CONNECTED_DEPS_DIR:-$OUT}/qemu-riscv32

log() { echo "$*" >&2; }
usage() {
    log "check.sh: $*"
    log "usage: check.sh [--timeout <seconds>] [--fault <kind>] [--compare] [<backend>...]"
    exit 2
}

limit=120 fault='' compare_only=''
backends=()
while [ "$#" -gt 0 ]; do
    case $1 in
        --timeout | --fault)
            [ "$#" -ge 2 ] || usage "$1 needs a value"
            case $1 in
                --timeout) limit=$2 ;;
                --fault) fault=$2 ;;
            esac
            shift
            ;;
        --compare) compare_only=1 ;;
        -h | --help)
            sed -n '2,/^set /{/^set /d;s/^# \{0,1\}//;p}' "${BASH_SOURCE[0]}"
            exit 0
            ;;
        -*) usage "unknown option $1" ;;
        *)
            [[ " ${ALL[*]} " == *" $1 "* ]] || usage "unknown backend '$1' (${ALL[*]})"
            [[ " ${backends[*]} " == *" $1 "* ]] || backends+=("$1")
            ;;
    esac
    shift
done
[ "${#backends[@]}" -gt 0 ] || backends=("${ALL[@]}")
[[ $limit =~ ^[1-9][0-9]*$ ]] || usage "--timeout: not a positive number: $limit"
case $fault in
    '' | panic | trap | hang | sum | missing) ;;
    *) usage "unknown fault '$fault'" ;;
esac

# summary: prints one line per backend from its verdict file and exits.
summary() {
    local b verdict failed=0
    echo "Summary ($TARGET):"
    for b in "${backends[@]}"; do
        verdict=$(cat "$OUT/$b/verdict" 2>/dev/null || echo "FAIL did not finish")
        [ "$verdict" = PASS ] || failed=1
        printf '  %-15s %s\n' "$b" "$verdict"
    done
    exit "$failed"
}

# compare <dir>: the two outputs in <dir>. Returns 1 on any DIFF.
compare() {
    local rc=0 empty
    bash "$LIB/compare.sh" "$1/target.out" "$1/host.out" "$LIB/scenarios.txt" || rc=1
    # The same empty frame on both sides matches, so compare.sh accepts it.
    empty=$(sed -n 's/^RUN name=\([^ ]*\) .* lit=0$/DIFF \1: the host drew an empty frame (lit=0)/p' "$1/host.out")
    if [ -n "$empty" ]; then
        echo "$empty"
        rc=1
    fi
    return "$rc"
}

if [ -n "$compare_only" ]; then
    failed=0
    for b in "${backends[@]}"; do
        echo "=== $b (captured outputs)"
        if [ ! -f "$OUT/$b/target.out" ] || [ ! -f "$OUT/$b/host.out" ]; then
            echo "FAIL no captured outputs in $OUT/$b"
            failed=1
        elif ! compare "$OUT/$b"; then
            failed=1
        fi
    done
    exit "$failed"
fi

# -------------------------------------------------------------------- tools

# All from HERE: a toolchain file in the caller's directory must not count.
if command -v rustup >/dev/null; then
    if ! (cd "$HERE" && rustup target list --installed) | grep -x "$TARGET" >/dev/null; then
        log "Installing the $TARGET target..."
        (cd "$HERE" && rustup target add "$TARGET") >&2 || exit 2
    fi
    if ! (cd "$HERE" && rustup component list --installed) | grep '^llvm-tools' >/dev/null; then
        log "Installing the llvm-tools component..."
        (cd "$HERE" && rustup component add llvm-tools) >&2 || exit 2
    fi
fi
HOST=$(cd "$HERE" && rustc -vV | sed -n 's/^host: //p')
[ -n "$HOST" ] || { log "error: rustc does not name its host"; exit 2; }
LLVM_BIN=$(cd "$HERE" && rustc --print sysroot)/lib/rustlib/$HOST/bin
if [ ! -x "$LLVM_BIN/llvm-objdump" ]; then
    log "error: no llvm-objdump in $LLVM_BIN (rustup component add llvm-tools)"
    exit 2
fi

mkdir -p "$OUT"
# Two checks at once would overwrite each other's images.
exec 9>"$OUT/check.lock"
flock 9

# The QEMU part of riscv-virt's check.sh, so that both find the same emulator.
eval "$(sed -n '/^# -* QEMU$/,/^# -* one backend$/p' "$IMAGE/check.sh")"
if ! declare -F find_qemu >/dev/null; then
    log "error: no QEMU section found in $IMAGE/check.sh"
    exit 2
fi
find_qemu

# run_qemu <image>: serial output on stdout.
run_qemu() {
    timeout --kill-after=5 "$limit" "${QEMU[@]}" -machine virt -cpu "$CPU" -bios none \
        -nodefaults -display none -monitor none -serial stdio -kernel "$1" </dev/null
}

# atomics <image>: prints the atomic instructions in it. +a makes the
# disassembler decode them even though the image says that it has none.
atomics() {
    local listing
    listing=$("$LLVM_BIN/llvm-objdump" -d --no-show-raw-insn --mattr=+m,+a,+c "$1") || return 1
    # An empty image would have no atomic instructions either.
    grep -E '^ *[0-9a-f]+:[[:space:]]' <<<"$listing" >/dev/null || return 1
    grep -E '^ *[0-9a-f]+:[[:space:]]+(amo[a-z]+|lr|sc)\.[a-z.]+' <<<"$listing" || true
}

# The probe shows that the scan finds an atomic instruction and that the
# emulated CPU traps on one.
probe=$OUT/atomic-probe
(cd "$HERE" && rustc --edition 2021 --target "$TARGET" -C panic=abort \
    -C link-arg=-Ttext=0x80000000 -o "$probe" atomic-probe.rs) || exit 2
found=$(atomics "$probe") || { log "error: cannot disassemble $probe"; exit 2; }
[ -n "$found" ] || { log "error: the scan misses the probe's atomic instruction"; exit 2; }
rc=0
run_qemu "$probe" || rc=$?
if [ "$rc" -ne 12 ]; then
    log "error: with -cpu $CPU the probe's atomic instruction did not trap as illegal"
    log "       (QEMU exit status $rc, wanted 12)"
    exit 2
fi
echo "$("${QEMU[@]}" --version | sed -n 1p), -machine virt -cpu $CPU"
echo "probe: atomic instruction found by the scan and trapped by the CPU"

# -------------------------------------------------------------- one backend

# build <backend> <dir>: the host program and the image, both in release.
build() {
    local features=$1 dir=$2
    # A build can succeed and put the new program elsewhere, so no program of
    # an earlier build may be left. Cargo puts it back even without a rebuild.
    rm -f "${dir:?}/$HOST/release/host" "${dir:?}/$TARGET/release/riscv-virt" || return 1
    # The host program is the library's, with the library's lock file. Cargo
    # runs here so that no configuration of the caller's directory applies, and
    # --target overrides a build.target from any other configuration.
    (cd "$HERE" && cargo build --release --locked --quiet --bin host --target "$HOST" \
        --manifest-path "$LIB/Cargo.toml" \
        --no-default-features --features "$features" --target-dir "$dir") || return 1
    if [ -n "$fault" ]; then features+=,fault-$fault; fi
    (cd "$IMAGE" && cargo build --release --locked --quiet --target "$TARGET" \
        --no-default-features --features "$features" --target-dir "$dir")
}

# run_backend <backend>: prints the report and leaves "PASS" or "FAIL <reason>"
# in the backend's directory.
run_backend() {
    local backend=$1 dir=$OUT/$1 image rc=0 reason='' found
    image=$dir/$TARGET/release/riscv-virt
    echo "=== $backend${fault:+ (deliberate fault: $fault)}"
    if ! build "$backend" "$dir"; then
        echo "FAIL build error" | tee "$dir/verdict"
        return
    fi
    if [ ! -f "$dir/$HOST/release/host" ] || [ ! -f "$image" ]; then
        echo "FAIL the build did not make both programs" | tee "$dir/verdict"
        return
    fi
    if ! "$dir/$HOST/release/host" >"$dir/host.out"; then
        echo "FAIL host program error" | tee "$dir/verdict"
        return
    fi
    if ! found=$(atomics "$image"); then
        echo "FAIL cannot disassemble the image" | tee "$dir/verdict"
        return
    fi
    if [ -n "$found" ]; then
        printf '%s\n' "$found"
        reason="atomic instructions in the image"
    else
        echo "no atomic instructions in the image"
    fi
    run_qemu "$image" >"$dir/target.out" 2>"$dir/qemu.err" || rc=$?
    sed 's/^/qemu: /' "$dir/qemu.err"
    # 3 to 5 are the image's own, see ../riscv-virt/src/main.rs.
    case $rc in
        0) ;;
        3) reason+="${reason:+, }panic (QEMU exit status 3)" ;;
        4) reason+="${reason:+, }trap (QEMU exit status 4)" ;;
        5) reason+="${reason:+, }trap during start-up (QEMU exit status 5)" ;;
        124 | 137) reason+="${reason:+, }timeout after $limit s" ;;
        *) reason+="${reason:+, }QEMU error (exit status $rc)" ;;
    esac
    # Also after a failed run: it shows how far the image came.
    if ! compare "$dir"; then
        reason+="${reason:+, }output differs from the host's"
    fi
    echo "${reason:+FAIL }${reason:-PASS}" | tee "$dir/verdict"
}

# --------------------------------------------------------------------- main

for b in "${backends[@]}"; do
    dir=${OUT:?}/${b:?}
    mkdir -p "$dir"
    # Nothing of an earlier run may count for this one.
    rm -f "${dir:?}/verdict" "${dir:?}/host.out" "${dir:?}/target.out"
    run_backend "$b" 9>&-
    echo
done
summary
