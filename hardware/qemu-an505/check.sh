#!/usr/bin/env bash
# Runs chart-bench's frdm-mcxa153 commands on an emulated Cortex-M33 (QEMU
# mps2-an505, thumbv8m.main-none-eabi, soft-float like the board) and
# compares each RUN line with the host reference built from the same commit.
#
#   hardware/qemu-an505/check.sh              compare
#   hardware/qemu-an505/check.sh --selftest   prove that planted faults fail
#   hardware/qemu-an505/check.sh --help
#
# Compared fields: name kind n radius ok draw fnv lit (cycles, us and stack
# are measured on a board only; both sides print '-'). Prints MATCH or DIFF
# per line and exits non-zero on any difference or failure. A line matches only
# with ok=1, the charts in 'required' must be there, and floating-point must be
# the only maths backend of the image and of hardware/chart-bench.
#
# Needs: qemu-system-arm, the Rust target thumbv8m.main-none-eabi.
# Environment: QEMU_TIMEOUT (seconds, default 60), CARGO_TARGET_DIR (image
# build; default ./target).
set -euo pipefail

# The image must be the one .cargo/config.toml describes and the reference a
# host build: these would replace the target or the linker flags.
unset CARGO_BUILD_TARGET RUSTFLAGS CARGO_ENCODED_RUSTFLAGS

here=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
root=$(cd "$here/../.." && pwd)

usage() {
    echo "usage: check.sh [--help | --selftest]"
}

help() {
    usage
    cat <<'END_HELP'

Runs chart-bench's frdm-mcxa153 commands on an emulated Cortex-M33 (QEMU
mps2-an505) and compares each RUN line with the host reference built from the
same commit. An emulator pass is not an on-board result.

Options:
  (none)      compare
  --selftest  run the check on a copy of the sources under $TMPDIR, then
              demand that each planted fault fails with its own message and
              status: a changed checksum, a missing command or chart, a failed
              draw, an output cut in mid-line, a panic, a timeout, a build
              failure or a renamed image while an old image exists, a wrong
              maths backend and an unknown argument
  --help      print this text

Exit status:
  0    all lines match; with --selftest, every case behaved as demanded
  1    a difference, a missing chart, a wrong maths backend, or QEMU failed or
       timed out; with --selftest, a case did not behave as demanded
  2    unknown or extra argument, qemu-system-arm not found, or --selftest
       without TMPDIR
  101  usually: cargo could not build the image or run the host reference

Needs: qemu-system-arm, the Rust target thumbv8m.main-none-eabi.
Environment: QEMU_TIMEOUT (seconds, default 60), CARGO_TARGET_DIR (image
build; default hardware/qemu-an505/target; --selftest uses its own).
END_HELP
}

selftest=0
case "$#:${1-}" in
0:) ;;
1:--help)
    help
    exit 0
    ;;
1:--selftest) selftest=1 ;;
*)
    usage >&2
    exit 2
    ;;
esac

# The commands come from the image itself: src/main.rs (COMMANDS) prints a
# 'CMD <command>' line before running each one; they are read from there below.
fields=(name kind n radius ok draw fnv lit)
# A chart lost from the image's commands or from chart-bench is lost on both
# sides, so it is asked for by name.
required=(line32 bar6 pie5r28 pie7r20)
qemu_timeout=${QEMU_TIMEOUT:-60}

command -v qemu-system-arm >/dev/null || {
    echo "check.sh: qemu-system-arm not found" >&2
    exit 2
}

# Runs a copy of this script on a copy of the sources; nothing in the checkout
# is changed. Faults that only need other output replay the good run's output
# through a stand-in qemu-system-arm; the others are planted in the copy.
run_selftest() {
    if [ -z "${TMPDIR:-}" ]; then
        echo "check.sh: --selftest builds under TMPDIR, which is not set" >&2
        exit 2
    fi
    tmp=$(mktemp -d "$(realpath "$TMPDIR")/an505-selftest.XXXXXX")
    trap 'rm -rf "$tmp"' EXIT

    local tree="$tmp/tree"
    mkdir -p "$tree" "$tmp/bin"
    tar -C "$root" --exclude=target -cf - Cargo.toml Cargo.lock src examples benches tests \
        hardware/chart-bench hardware/qemu-an505 | tar -C "$tree" -xf -
    check="$tree/hardware/qemu-an505/check.sh"
    export CARGO_TARGET_DIR="$tmp/target"
    local image="$CARGO_TARGET_DIR/thumbv8m.main-none-eabi/release/qemu-an505-check"

    echo "== selftest: the unchanged copy must pass"
    local rc=0
    bash "$check" </dev/null >"$tmp/good" 2>&1 || rc=$?
    if [ "$rc" -ne 0 ]; then
        cat "$tmp/good"
        echo "SELFTEST FAILED: the unchanged copy: exit $rc" >&2
        exit 1
    fi
    echo "SELFTEST ok: unchanged: exit 0: $(tail -n 1 "$tmp/good")"

    failures=0

    # Arguments.
    expect unknown-argument 2 '^usage: check\.sh ' -- bash "$check" --bogus
    expect extra-argument 2 '^usage: check\.sh ' -- bash "$check" --selftest extra

    # Faults in the output, replayed.
    # shellcheck disable=SC2016  # expands when the stand-in runs
    printf '#!/bin/sh\nexec cat "$AN505_REPLAY"\n' >"$tmp/bin/qemu-system-arm"
    chmod +x "$tmp/bin/qemu-system-arm"
    awk '/^== host reference$/ { on = 0 } on { print } /^== QEMU mps2-an505$/ { on = 1 }' \
        "$tmp/good" >"$tmp/output"
    replay=(env "PATH=$tmp/bin:$PATH" "AN505_REPLAY=$tmp/faulty" bash "$check")

    cp "$tmp/output" "$tmp/faulty"
    rc=0
    "${replay[@]}" </dev/null >"$tmp/out" 2>&1 || rc=$?
    if [ "$rc" -ne 0 ]; then
        cat "$tmp/out"
        echo "SELFTEST FAILED: the unchanged output, replayed: exit $rc" >&2
        exit 1
    fi
    echo "SELFTEST ok: replay: exit 0: $(tail -n 1 "$tmp/out")"

    sed '/ name=line32 /s/ fnv=[0-9a-f]*/ fnv=deadbeef/' "$tmp/output" >"$tmp/faulty"
    expect changed-checksum 1 '^DIFF qemu: name=line32 .* fnv=deadbeef ' -- "${replay[@]}"
    sed '/ name=bar6 /d' "$tmp/output" >"$tmp/faulty"
    expect missing-chart 1 "^DIFF no 'bar6' chart in the QEMU output$" -- "${replay[@]}"
    sed '/^CMD run kind=pie /,/^END$/d' "$tmp/output" >"$tmp/faulty"
    expect missing-command 1 "^DIFF no 'pie7r20' chart in the QEMU output$" -- "${replay[@]}"
    sed '/^CMD /d' "$tmp/output" >"$tmp/faulty"
    expect no-command-lines 1 '^DIFF QEMU printed no CMD lines$' -- "${replay[@]}"
    local whole
    whole=$(<"$tmp/output")
    printf '%s' "${whole% lit=*}" >"$tmp/faulty"
    expect cut-output 1 '^DIFF QEMU printed 1 END lines for 2 commands$' -- "${replay[@]}"

    # Faults in the copied sources, on the real emulator.
    local main=hardware/qemu-an505/src/main.rs
    local manifest=hardware/qemu-an505/Cargo.toml

    # On both sides, so that only the demand for ok=1 can notice it.
    plant hardware/chart-bench/src/run.rs 's/if ok { b" ok=1" }/if false { b" ok=1" }/'
    expect failed-draw 1 '^DIFF qemu: name=line32 .* ok=0 ' '^     host: name=line32 .* ok=0 ' \
        -- bash "$check"
    restore

    plant "$main" 's/^    debug::exit(debug::EXIT_SUCCESS);$/    panic!();/'
    expect panic 1 '^PANIC$' '^check\.sh: QEMU failed or timed out \(exit 1\)$' -- bash "$check"
    restore

    plant "$main" 's/^    debug::exit(debug::EXIT_SUCCESS);$/    loop { core::hint::spin_loop(); }/'
    expect timeout 1 '^check\.sh: QEMU failed or timed out \(exit 124\)$' \
        -- env QEMU_TIMEOUT=5 bash "$check"
    restore

    # The two cases below need an image left by an earlier build.
    old_image
    # shellcheck disable=SC2016  # '$a' is sed's last line
    plant "$main" '$a this does not compile'
    expect build-failure 101 "could not compile \`qemu-an505-check\`" -- bash "$check"
    if [ -e "$image" ]; then
        echo "SELFTEST FAILED: build-failure: the old image is still there" >&2
        failures=$((failures + 1))
    fi
    restore

    old_image
    plant "$manifest" '/^\[\[bin\]\]$/,/^path /s/^name = .*/name = "renamed"/'
    expect renamed-image 1 'Could not load kernel' \
        '^check\.sh: QEMU failed or timed out \(exit 1\)$' -- bash "$check"
    restore

    # A second backend without dependencies keeps Cargo.lock valid.
    plant "$manifest" '/^chart-bench = /s/"floating-point"/"floating-point", "integer-math"/'
    expect backend-image 1 \
        "^DIFF image: maths backends on: 'floating-point integer-math', expected only 'floating-point'$" \
        -- bash "$check"
    restore

    plant hardware/chart-bench/Cargo.toml \
        's/^default = \["floating-point"\]$/default = ["floating-point", "integer-math"]/'
    expect backend-chart-bench 1 \
        "^DIFF hardware/chart-bench: maths backends on: 'floating-point integer-math', expected only 'floating-point'$" \
        -- bash "$check"
    restore

    if [ "$failures" -ne 0 ]; then
        echo "== selftest: $failures case(s) failed" >&2
        exit 1
    fi
    echo "== selftest: all cases passed"
    exit 0
}

# expect <case> <status> <regex>... -- <command>...: the command must exit with
# the status and print a line for each regex that the good run did not print.
expect() {
    local name=$1 want=$2 rc=0 pattern ok=1 shown=""
    shift 2
    local patterns=()
    while [ "$1" != -- ]; do
        patterns+=("$1")
        shift
    done
    shift
    "$@" </dev/null >"$tmp/out" 2>&1 || rc=$?
    [ "$rc" -eq "$want" ] || ok=0
    for pattern in "${patterns[@]}"; do
        if grep -qE -- "$pattern" "$tmp/out" && ! grep -qE -- "$pattern" "$tmp/good"; then
            shown+="${shown:+ | }$(grep -m1 -E -- "$pattern" "$tmp/out")"
        else
            ok=0
        fi
    done
    if [ "$ok" -eq 1 ]; then
        echo "SELFTEST ok: $name: exit $rc: $shown"
    else
        sed 's/^/     | /' "$tmp/out"
        echo "SELFTEST FAILED: $name: exit $rc, wanted $want and: ${patterns[*]}" >&2
        failures=$((failures + 1))
    fi
}

# Changes one file of the copy; restore undoes it.
plant() { # file, sed script
    planted="$tmp/tree/$1"
    cp "$planted" "$tmp/original"
    sed -i "$2" "$planted"
    if cmp -s "$planted" "$tmp/original"; then
        echo "SELFTEST FAILED: nothing to plant in $1: $2" >&2
        exit 1
    fi
}

# Not cp -p: cargo must see a newer file and rebuild.
restore() {
    cp "$tmp/original" "$planted"
}

# Builds the unchanged copy's image, whatever the case before left.
old_image() {
    if ! (cd "$tmp/tree/hardware/qemu-an505" &&
        cargo build -q --release --target thumbv8m.main-none-eabi --target-dir "$CARGO_TARGET_DIR"); then
        echo "SELFTEST FAILED: the unchanged copy does not build" >&2
        exit 1
    fi
}

if [ "$selftest" -eq 1 ]; then
    run_selftest
fi

# The image is run from the directory it is built into, so an older one
# elsewhere is never picked up.
target_dir=$(realpath -m "${CARGO_TARGET_DIR:-$here/target}")

# With another maths backend on both sides the lines would still match.
check_backend() { # which build, its 'cargo tree -e features -i embedded-charts'
    local on
    on=$(grep -oE 'embedded-charts feature "(floating-point|libm-math|fixed-point|integer-math|cordic-math)"' <<<"$2" |
        cut -d'"' -f2 | sort -u | paste -sd' ' -) || true
    if [ "$on" != floating-point ]; then
        echo "DIFF $1: maths backends on: '$on', expected only 'floating-point'"
        exit 1
    fi
}
tree=(cargo tree --locked -e features -i embedded-charts)
image_tree=$(cd "$here" && "${tree[@]}" --target thumbv8m.main-none-eabi)
check_backend image "$image_tree"
host_tree=$(cd "$root" && "${tree[@]}" --manifest-path hardware/chart-bench/Cargo.toml)
check_backend hardware/chart-bench "$host_tree"

echo "== build (release, thumbv8m.main-none-eabi)"
elf="$target_dir/thumbv8m.main-none-eabi/release/qemu-an505-check"
# A build that writes its image elsewhere must not leave an older one to run.
rm -f "$elf"
(cd "$here" && cargo build -q --release --target thumbv8m.main-none-eabi --target-dir "$target_dir")

echo "== QEMU mps2-an505"
qemu_out=$(timeout "$qemu_timeout" qemu-system-arm -machine mps2-an505 -cpu cortex-m33 \
    -nographic -semihosting-config enable=on,target=native -kernel "$elf") || {
    rc=$?
    printf '%s\n' "$qemu_out"
    echo "check.sh: QEMU failed or timed out (exit $rc)" >&2
    exit 1
}
printf '%s\n' "$qemu_out"

mapfile -t commands < <(sed -n 's/^CMD //p' <<<"$qemu_out")
if [ "${#commands[@]}" -eq 0 ]; then
    echo "DIFF QEMU printed no CMD lines"
    exit 1
fi

echo "== host reference"
host_out=""
for cmd in "${commands[@]}"; do
    # The command is passed as separate words; the reference joins them.
    # From $root: this directory's .cargo/config.toml selects the image target.
    # shellcheck disable=SC2086
    out=$(cd "$root" && cargo run -q --manifest-path "$root/hardware/chart-bench/Cargo.toml" \
        --example reference -- frdm-mcxa153 $cmd)
    printf '%s\n' "$out"
    host_out+="$out"$'\n'
done

# Every command must have ended with END on QEMU.
ends=$(grep -c '^END$' <<<"$qemu_out" || true)
if [ "$ends" -ne "${#commands[@]}" ]; then
    echo "DIFF QEMU printed $ends END lines for ${#commands[@]} commands"
    exit 1
fi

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

mapfile -t qemu_runs < <(grep '^RUN ' <<<"$qemu_out" || true)
mapfile -t host_runs < <(grep '^RUN ' <<<"$host_out" || true)

echo "== comparison (${fields[*]})"
status=0
for name in "${required[@]}"; do
    grep -q "^RUN .* name=$name " <<<"$qemu_out" || {
        echo "DIFF no '$name' chart in the QEMU output"
        status=1
    }
done
count=${#host_runs[@]}
if [ "${#qemu_runs[@]}" -gt "$count" ]; then
    count=${#qemu_runs[@]}
fi
if [ "$count" -eq 0 ]; then
    echo "DIFF no RUN lines"
    exit 1
fi
for ((i = 0; i < count; i++)); do
    q=$(pick "${qemu_runs[i]:-}")
    h=$(pick "${host_runs[i]:-}")
    if [ -n "${qemu_runs[i]:-}" ] && [ -n "${host_runs[i]:-}" ] && [ "$q" = "$h" ] && [[ " $q " == *" ok=1 "* ]]; then
        echo "MATCH $q"
    else
        echo "DIFF qemu: $q"
        echo "     host: $h"
        status=1
    fi
done

if [ "$status" -eq 0 ]; then
    echo "== all $count lines match"
else
    echo "== differences found" >&2
fi
exit "$status"
