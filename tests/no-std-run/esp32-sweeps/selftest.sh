#!/usr/bin/env bash
# Proves that check.sh notices faulty images, damaged output, old files and
# missing tools, each for the right reason and with the right exit status.
#
#   selftest.sh [backend]      (default: fixed-point)
#
# The faults sum, missing, panic and hang are built into all four images. For the
# others a stand-in for QEMU runs the real one and edits its serial log. Needs
# what check.sh needs.
set -euo pipefail
export LC_ALL=C
unset CDPATH ESP32_SWEEPS_FAULT

here=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
backend=${1:-fixed-point}
mkdir -p "$here/target"
tmp=$(mktemp -d "${TMPDIR:-$here/target}/esp32-sweeps-selftest.XXXXXX")
trap 'rm -rf "$tmp"' EXIT
fails=0

# expect LABEL STATUS PATTERN...: runs check.sh with the variables of the caller.
# It must exit with STATUS and print a line for each pattern that the clean run
# did not print.
expect() {
    local label=$1 want=$2 code=0 pattern ok=1
    shift 2
    "$here/check.sh" "$backend" >"$tmp/out" 2>&1 || code=$?
    [ "$code" -eq "$want" ] || ok=0
    for pattern in "$@"; do
        if ! grep -qE -- "$pattern" "$tmp/out" || grep -qE -- "$pattern" "$tmp/clean"; then
            echo "     no new line: $pattern"
            ok=0
        fi
    done
    if [ "$ok" -eq 1 ]; then
        echo "ok   $label: exit $code, $(grep -m 1 -E -- "$1" "$tmp/out" | cut -c 1-120)"
    else
        echo "FAIL $label: exit $code instead of $want"
        sed 's/^/     | /' "$tmp/out"
        fails=$((fails + 1))
    fi
}

: >"$tmp/clean"
code=0
"$here/check.sh" "$backend" >"$tmp/out" 2>&1 || code=$?
# 0 once the library no longer returns the NaN values, 3 until then.
if [ "$code" -ne 0 ] && [ "$code" -ne 3 ]; then
    cat "$tmp/out"
    echo "FAIL the clean images do not pass (check.sh exit $code)"
    exit 1
fi
clean=$code
cp "$tmp/out" "$tmp/clean"
echo "ok   clean images: exit $clean, $(tail -n 1 "$tmp/clean" | cut -c 1-60)"

# ------------------------------------------------- faults built into the images

# The hang comes right after a complete run, whose logs end in DONE.
ESP32_SWEEPS_FAULT=hang QEMU_TIMEOUT=10 expect 'hang' 1 \
    "^TIMEOUT charts $backend: no end within 10 s, last line 'line 0 " \
    "^TIMEOUT aa $backend: .*'fill_linear 0 " \
    "^TIMEOUT data $backend: .*'CASE lttb 6 " \
    "^TIMEOUT view $backend: .*'legend 007 "
ESP32_SWEEPS_FAULT=sum expect 'changed value' 1 \
    "^DIFF charts $backend: line 1: " \
    "^DIFF aa $backend: fill_linear 1: " \
    "^DIFF data $backend: lttb 7: .* not explained by NaN" \
    "^DIFF view $backend: legend 007: "
ESP32_SWEEPS_FAULT=missing expect 'missing case' 1 \
    "^MISSING charts $backend: line 1$" \
    "^MISSING aa $backend: fill_linear 1$" \
    "^MISSING data $backend: lttb 7$" \
    "^MISSING view $backend: legend 007$"
ESP32_SWEEPS_FAULT=panic expect 'panic' 1 \
    "^PANIC charts $backend: .*deliberate fault" \
    "^PANIC aa $backend: .*deliberate fault" \
    "^PANIC data $backend: .*deliberate fault" \
    "^PANIC view $backend: .*deliberate fault"

# -------------------------------------------------------- a stand-in for QEMU

if [ -n "${QEMU_XTENSA:-}" ]; then
    real=$QEMU_XTENSA
else
    real=${CONNECTED_DEPS_DIR:-/nonexistent}/qemu-esp/x/qemu/bin/qemu-system-xtensa
    [ -x "$real" ] || real=$(command -v qemu-system-xtensa)
fi
export SELFTEST_QEMU=$real SELFTEST_ONLY SELFTEST_EDIT
# Runs the real QEMU to its end and hands over the serial log after the sed
# script SELFTEST_EDIT, if the log's path matches SELFTEST_ONLY.
cat >"$tmp/qemu" <<'STUB'
#!/usr/bin/env bash
args=("$@")
log=
for i in "${!args[@]}"; do
    if [[ ${args[i]} == file:* && ${args[i - 1]} == -serial ]]; then
        log=${args[i]#file:}
        args[i]=file:$log.raw
    fi
done
# shellcheck disable=SC2053 # a pattern
[[ -n $log && $log == $SELFTEST_ONLY ]] || exec "$SELFTEST_QEMU" "$@"
"$SELFTEST_QEMU" "${args[@]}" &
pid=$!
for _ in {1..300}; do
    ! grep -qs '^DONE' "$log.raw" || break
    sleep 0.2
done
kill "$pid"
wait "$pid"
tr -d '\r' <"$log.raw" | sed -E "$SELFTEST_EDIT" >"$log.new"
mv "$log.new" "$log"
exec sleep 600
STUB
chmod +x "$tmp/qemu"

# edited LABEL ONLY EDIT STATUS PATTERN...
edited() {
    SELFTEST_ONLY=$2 SELFTEST_EDIT=$3 QEMU_XTENSA=$tmp/qemu expect "$1" "${@:4}"
}

edited 'extra case' '*/aa/*' 's/^(fill_linear) 3 (.*)/&\n\1 9999 \2/;s/^(END fills=)240/\1241/' 1 \
    "^EXTRA aa $backend: fill_linear 9999$"
edited 'lost case, END line unchanged' '*/view/*' '/^legend 003 /d' 1 \
    "^FAILED view $backend: target: [0-9]+ cases, but [0-9]+ in the END line$"
edited 'missing sweep' '*/charts/*' '/^IMAGE$/,/^END /{/^IMAGE$/!d}' 1 \
    "^FAILED charts $backend: target: no output$"
edited 'wrong backend' '*/view/*' 's/^BACKEND .*/BACKEND OtherBackend/' 1 \
    "^FAILED view $backend: target: wrong backend: BACKEND OtherBackend$"
if [ "$clean" -eq 3 ]; then
    # In the traced run only: a number or a zero in place of the first NaN.
    edited 'number against NaN' '*/data-trace/*' \
        '0,/^(  .* )7fc00000 NaN$/s//\13f800000 1e0/' 1 \
        "^DIFF data $backend: .*1 value\(s\) differ, first: .* 3f800000 1e0 \| host .* NaN$"
    # Another value differs next to the NaN values of a case.
    edited 'wrong value beside NaN' '*/data-trace/*' \
        '/^TRACE linear-scale 38 /,/^CASE /s/^(  .*) (0|1)$/\1 77/' 1 \
        "^DIFF data $backend: linear-scale 38: .* value\(s\) differ, first: .* 77 \| host "
    edited 'other traced result' '*/data-trace/*' 's/^(CASE lttb 3 ok ).{16}/\10000000000000000/' 1 \
        "^FAILED data $backend: target: the traced build gives other results"
else
    echo "skip the NaN tests: no case returns NaN any more"
fi

# --------------------------------------------- old files and tools that do nothing

cat >"$tmp/silent" <<'STUB'
#!/bin/sh
[ "$*" != "-machine help" ] || echo "esp32 x"
STUB
chmod +x "$tmp/silent"
# A complete log of an earlier run is there, and QEMU writes none.
"$here/check.sh" "$backend" >/dev/null 2>&1 || true
if grep -q '^DONE' "$here/target/results/$backend/charts/serial.txt"; then
    QEMU_XTENSA=$tmp/silent expect 'old serial log' 1 \
        "^FAILED charts $backend: QEMU ended by itself \(exit status 0\)$" \
        "^FAILED view $backend: QEMU ended by itself \(exit status 0\)$"
else
    echo "FAIL old serial log: the run before left no log"
    fails=$((fails + 1))
fi
real_cargo=$(command -v cargo)
mkdir "$tmp/cargo" "$tmp/espflash"
export SELFTEST_CARGO=$real_cargo SELFTEST_CARGO_STATUS
# Builds the host programs only.
cat >"$tmp/cargo/cargo" <<'STUB'
#!/usr/bin/env bash
[[ $PWD != */esp32-sweeps ]] || exit "$SELFTEST_CARGO_STATUS"
exec "$SELFTEST_CARGO" "$@"
STUB
printf '#!/bin/sh\nexit 0\n' >"$tmp/espflash/espflash"
chmod +x "$tmp/cargo/cargo" "$tmp/espflash/espflash"
SELFTEST_CARGO_STATUS=0 PATH=$tmp/cargo:$PATH expect 'old program' 1 \
    "^FAILED charts $backend: build \(image\)$" '^    no new program '
SELFTEST_CARGO_STATUS=1 PATH=$tmp/cargo:$PATH expect 'failed build' 1 \
    "^FAILED charts $backend: build \(image\)$" "^FAILED data $backend: build \(image\)$"
PATH=$tmp/espflash:$PATH expect 'old flash image' 1 \
    "^FAILED charts $backend: build \(image\)$" '^    no new flash image '

# --------------------------------------------------------------- missing tools

# without TOOL...: a directory with links to the tools except these
without() {
    local tool dir=$tmp/without-$1
    mkdir "$dir"
    for tool in cargo rustc rustup espflash xtensa-esp32-elf-gcc; do
        [[ " $* " == *" $tool "* ]] || ln -s "$(command -v "$tool")" "$dir/$tool"
    done
    echo "$dir:/usr/bin:/bin"
}
QEMU_XTENSA=$tmp/none expect 'missing QEMU' 2 '^check.sh: qemu-system-xtensa: .* does not run'
PATH=$(without espflash) expect 'missing espflash' 2 '^check.sh: espflash is missing'
PATH=$(without xtensa-esp32-elf-gcc) expect 'missing linker' 2 \
    '^check.sh: xtensa-esp32-elf-gcc is not on PATH'
mkdir "$tmp/rustup"
printf '#!/bin/sh\nexit 1\n' >"$tmp/rustup/rustup"
chmod +x "$tmp/rustup/rustup"
PATH=$tmp/rustup:$PATH expect 'missing toolchain' 2 '^check.sh: the esp Rust toolchain is missing'

if [ "$fails" -ne 0 ]; then
    echo "== $fails test(s) FAILED"
    exit 1
fi
echo "== all tests passed"
