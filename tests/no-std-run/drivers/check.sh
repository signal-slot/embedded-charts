#!/usr/bin/env bash
# Draws the charts of examples/boards/stm32f4-ssd1306 and rp2040-st7789 through
# the ssd1306 and mipidsi drivers onto a simulated bus, as thumbv6m-none-eabi
# code on QEMU mps2-an385, and compares the picture decoded from the bus with
# the same charts drawn into a plain frame by a host build of the same commit
# and maths backend. mps2-an385 is a Cortex-M3; it runs the Cortex-M0 (ARMv6-M)
# code of this image, so this is not a run on a Cortex-M0 core. A simulated bus
# is not a display.
#
#   tests/no-std-run/drivers/check.sh              both maths backends
#   tests/no-std-run/drivers/check.sh --self-test  prove that faults are found
#
# Exits non-zero on a different, missing or blank picture, a byte the decoder
# does not know, a panic and a timeout. No expected checksum is stored.
#
# A second run in the same checkout waits for the first one and says so.
#
# Needs: qemu-system-arm, timeout, flock, the Rust target thumbv6m-none-eabi.
# QEMU_TIMEOUT sets the limit of one host or emulator run in seconds (default
# 60; a run takes less than one).
set -euo pipefail

here=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
# Run from the crate so that only its own cargo settings apply.
cd "$here"

run_timeout=${QEMU_TIMEOUT:-60}
target=thumbv6m-none-eabi
backends=(floating-point integer-math)
pictures=("ssd1306 line" "ssd1306 bar" "ssd1306 pie"
    "st7789 clear" "st7789 line" "st7789 line+bar" "st7789 line+bar+pie")
# It would move the host program.
unset CARGO_BUILD_TARGET

for tool in qemu-system-arm flock; do
    command -v "$tool" >/dev/null || {
        echo "check.sh: $tool not found" >&2
        exit 2
    }
done

# The name the BACKEND line carries.
backend_name() {
    case $1 in
    integer-math) echo integer ;;
    *) echo "$1" ;;
    esac
}

# What a driver sends although the datasheet's table does not list it, and which
# does not change the picture. See README.md, "Findings".
undocumented() {
    case $1 in
    ssd1306) echo db:40 ;;
    *) echo none ;;
    esac
}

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

# build PROGRAM TARGET_DIR BIN FEATURES [cargo arguments...]
build() {
    local program=$1 dir=$2 bin=$3 features=$4
    shift 4
    # Else an old program runs when the new one goes elsewhere.
    rm -f "$program"
    cargo build -q --release --locked --target-dir "$dir" \
        --no-default-features --features "$features" --bin "$bin" "$@" || return 1
    [ -f "$program" ] && return
    echo "check.sh: $program is missing after the build;" \
        "a Cargo config (build.target, build.target-dir) may have moved it" >&2
    return 1
}

# build_both BACKEND IMAGE_FEATURES: builds the host program and the image at the
# same time, in a target directory each.
build_both() {
    local pid status=0
    host_program=$here/target/release/host
    image_program=$here/target/image/$target/release/image
    build "$host_program" "$here/target" host "$1" &
    pid=$!
    build "$image_program" "$here/target/image" image "$2" --target "$target" || status=1
    wait "$pid" || status=1
    return "$status"
}

# run_image IMAGE SECONDS [FAULT]: prints the output, returns QEMU's exit status
# (124: timed out).
run_image() {
    timeout -k 5 "$2" qemu-system-arm -machine mps2-an385 -cpu cortex-m3 \
        -nographic \
        -semihosting-config "enable=on,target=native,arg=image,arg=${3:-none}" \
        -kernel "$1" </dev/null 2>&1
}

# field LINE KEY
field() {
    local word
    for word in $1; do
        [ "${word%%=*}" != "$2" ] || echo "${word#*=}"
    done
}

# The number of lit pixels of picture $2 in the output $1, 0 without the picture.
lit() {
    local value
    value=$(field "$(grep -F "PLAIN $2 fnv=" <<<"$1" || true)" lit)
    echo "${value:-0}"
}

# compare BACKEND HOST_OUTPUT IMAGE_OUTPUT IMAGE_STATUS
compare() {
    local backend=$1 host=$2 image=$3 status=$4 bad=0 ok=0
    local side out key line plain panel other count panel_name
    local table=""

    if [ "$status" -eq 124 ] || [ "$status" -eq 137 ]; then
        echo "FAIL the emulator run timed out"
        bad=1
    elif [ "$status" -ne 0 ]; then
        echo "FAIL the emulator run failed (exit $status)"
        bad=1
    fi

    for side in host image; do
        out=${!side}
        if grep '^PANIC' <<<"$out"; then
            echo "FAIL PANIC in the $side program"
            bad=1
        fi
        if [ "$(grep '^BACKEND ' <<<"$out" || true)" != "BACKEND $(backend_name "$backend") std=false" ]; then
            echo "FAIL no BACKEND line for $backend without std ($side)"
            bad=1
        fi
        if [ "$(grep -c '^END$' <<<"$out" || true)" -ne 1 ]; then
            echo "FAIL no END line ($side)"
            bad=1
        fi
        # Where the decoded picture and the plain one of the same program differ.
        while read -r line; do
            echo "  $side: $line"
        done < <(grep '^PIXELS ' <<<"$out" || true)
        for panel_name in ssd1306 st7789; do
            line=$(grep "^PROBLEMS $panel_name " <<<"$out" || true)
            if [ "$line" != "PROBLEMS $panel_name none" ]; then
                echo "FAIL decoder ($side): ${line:-no PROBLEMS line for $panel_name}"
                bad=1
            fi
            line=$(grep "^SETUP $panel_name " <<<"$out" || true)
            if [ "$(field "$line" undocumented)" != "$(undocumented "$panel_name")" ]; then
                echo "FAIL undocumented values ($side): ${line:-no SETUP line for $panel_name}"
                bad=1
            fi
        done
        # A picture the script does not list would go unchecked.
        for key in PLAIN PANEL; do
            count=$(grep -c "^$key " <<<"$out" || true)
            if [ "$count" -ne "${#pictures[@]}" ]; then
                echo "FAIL $count $key lines instead of ${#pictures[@]} ($side)"
                bad=1
            fi
        done
    done

    for key in "${pictures[@]}"; do
        plain=$(grep -F "PLAIN $key fnv=" <<<"$host" || true)
        panel=$(grep -F "PANEL $key fnv=" <<<"$image" || true)
        if [ -z "$plain" ] || [ -z "$panel" ]; then
            echo "MISSING $key: host '$plain', image '$panel'"
            bad=1
            continue
        fi
        if [ "$(field "$plain" fnv)" != "$(field "$panel" fnv)" ] ||
            [ "$(field "$plain" lit)" != "$(field "$panel" lit)" ]; then
            echo "DIFF $key"
            echo "  host, plain frame: $plain"
            echo "  image, panel:      $panel"
            # These two tell drivers and maths apart.
            echo "  host, panel:       $(grep -F "PANEL $key fnv=" <<<"$host" || true)"
            echo "  image, plain:      $(grep -F "PLAIN $key fnv=" <<<"$image" || true)"
            bad=1
            continue
        fi
        # Only the cleared screen may be blank.
        if [ "$(field "$plain" lit)" -eq 0 ] && [ "$key" != "st7789 clear" ]; then
            echo "FAIL blank: $key"
            bad=1
            continue
        fi
        ok=$((ok + 1))
        table+="MATCH ${panel#PANEL }"$'\n'
    done

    # A chart that draws nothing can leave a picture that is not blank: the
    # outline around the ssd1306 pie (184 pixels), and on the st7789 the charts
    # that were drawn into the same picture before.
    if [ "$(lit "$host" "ssd1306 pie")" -lt 800 ]; then
        echo "FAIL empty: ssd1306 pie shows no filled slices"
        bad=1
    fi
    local before=0 now
    for key in "st7789 line" "st7789 line+bar" "st7789 line+bar+pie"; do
        now=$(lit "$host" "$key")
        if [ "$now" -le "$before" ]; then
            echo "FAIL empty: $key lights no more pixels than the picture before it"
            bad=1
        fi
        before=$now
    done

    # The rest, among it the bus traffic, must not depend on the processor.
    other=$(diff <(grep -v '^PIXELS ' <<<"$host") <(grep -v '^PIXELS ' <<<"$image") || true)
    if [ -n "$other" ]; then
        echo "FAIL the host (<) and the image (>) print different lines"
        head -n 10 <<<"$other"
        bad=1
    fi

    grep '^SETUP ' <<<"$image" || true
    printf '%s' "$table"
    echo "== $backend: $ok of ${#pictures[@]} pictures match"
    return "$bad"
}

check() {
    local status=0 backend host image rc
    for backend in "${backends[@]}"; do
        echo "== $backend: host and QEMU mps2-an385 (Cortex-M3, $target code)"
        one_backend "$backend" --no-default-features --features "$backend" || return 1
        one_backend "$backend" --no-default-features --features "$backend" --target "$target" || return 1
        build_both "$backend" "$backend" || return 1
        host=$(timeout -k 5 "$run_timeout" "$host_program" 2>&1) || {
            echo "FAIL the host program failed (exit $?)"
            status=1
        }
        rc=0
        image=$(run_image "$image_program" "$run_timeout") || rc=$?
        compare "$backend" "$host" "$image" "$rc" || status=1
    done
    if [ "$status" -eq 0 ]; then
        echo "== all pictures match"
    else
        echo "== the check failed" >&2
    fi
    return "$status"
}

# expect FAULT SECONDS REASON HOST_OUTPUT: the comparison must fail and say why;
# an empty REASON: it must pass.
expect() {
    local fault=$1 seconds=$2 reason=$3 host=$4 image rc=0 report passed=0
    image=$(run_image "$image_program" "$seconds" "$fault") || rc=$?
    report=$(compare floating-point "$host" "$image" "$rc") && passed=1
    if [ -z "$reason" ]; then
        if [ "$passed" -eq 1 ]; then
            echo "SELF-TEST ok $fault: the check passes"
            return
        fi
        echo "SELF-TEST FAILED $fault: the check fails without a fault"
    elif [ "$passed" -eq 1 ]; then
        echo "SELF-TEST FAILED $fault: the check passed"
    elif ! grep -qE "^$reason" <<<"$report"; then
        echo "SELF-TEST FAILED $fault: no '$reason' in the report"
    else
        echo "SELF-TEST ok $fault: $(grep -m1 -E "^$reason" <<<"$report")"
        return
    fi
    echo "$report"
    return 1
}

# One image takes the fault's name from the command line. Without a fault it
# must pass, so that the failures come from the faults.
self_test() {
    local host status=0 pid pids=()
    build_both floating-point floating-point,inject || return 1
    host=$(timeout -k 5 "$run_timeout" "$host_program")
    expect none "$run_timeout" "" "$host" &
    pids+=($!)
    expect change "$run_timeout" "DIFF ssd1306 bar" "$host" &
    pids+=($!)
    expect missing "$run_timeout" "MISSING st7789 line\+bar:" "$host" &
    pids+=($!)
    expect unknown "$run_timeout" "FAIL decoder \(image\): .*unknown command ff" "$host" &
    pids+=($!)
    expect panic "$run_timeout" "FAIL PANIC in the image" "$host" &
    pids+=($!)
    # The image reaches the hanging picture within a second.
    expect hang 10 "FAIL the emulator run timed out" "$host" &
    pids+=($!)
    for pid in "${pids[@]}"; do
        wait "$pid" || status=1
    done
    return "$status"
}

case "$#:${1:-}" in
0: | 1:) mode=check ;;
1:--self-test) mode=self_test ;;
*)
    echo "usage: check.sh [--self-test]" >&2
    exit 2
    ;;
esac
mkdir -p "$here/target"
# Two checks at once would remove and rebuild each other's programs. Each of the
# time limits starts with its program, so none of them counts the waiting.
exec 9>"$here/target/check.lock"
if ! flock -n 9; then
    echo "check.sh: waiting for another check.sh in this checkout" >&2
    flock 9
fi
"$mode"
