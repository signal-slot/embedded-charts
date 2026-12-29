#!/usr/bin/env bash
# A failing display must be reported: the host against an emulated Cortex-M3
# that runs Cortex-M0 code (thumbv6m-none-eabi on QEMU mps2-an385).
#
#   check.sh               both maths backends
#   check.sh --self-test   prove that the check notices injected faults
#
# No checksum is stored: the target's lines are compared with those of the host
# build of the same commit. Only the names of the cases are listed here, so that
# a case that disappears from both sides is noticed. Exits non-zero on any
# failure.
#
# DRAW_FAIL_TIMEOUT: seconds allowed for one host or emulator run (default 60).
# Needs qemu-system-arm and the Rust target thumbv6m-none-eabi.
set -euo pipefail

here=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
limit=${DRAW_FAIL_TIMEOUT:-60}
target_dir=$here/target
triple=thumbv6m-none-eabi
backends=(floating-point integer-math)
cases=(line smoothed-line curve bar stacked-bar stacked-line pie donut scatter
    gauge heatmap box-plot error-bars axes grid legend dashboard)

die() {
    echo "check.sh: $*" >&2
    exit 2
}

# build <backend> <extra cargo arguments...>
build() {
    local backend=$1
    shift
    # Else an old program runs when the new one goes elsewhere.
    case " $* " in
    *" --target "*) rm -f "$target_dir/$triple/release/draw-fail" ;;
    *) rm -f "$target_dir/release/draw-fail" ;;
    esac
    cargo build -q --release --locked --manifest-path "$here/Cargo.toml" \
        --target-dir "$target_dir" --no-default-features --features "$backend" "$@"
}

# The library's std feature must not be on, for the host build either.
# `-f '{lib} {f}'` prints the features each package is built with; `-e features`
# leaves out those that the crate's own [features] table switches on.
no_std_feature_only() {
    local backend=$1 tree features
    tree=$(cargo tree --locked --manifest-path "$here/Cargo.toml" \
        --no-default-features --features "$backend" -e normal --target all \
        --prefix none -f '{lib} {f}') || return 1
    # The whole name: another package may begin with embedded_charts.
    features=$(sed -n 's/^embedded_charts \([^ ]*\).*/\1/p' <<<"$tree" | tr ',' '\n')
    if [ -z "$features" ]; then
        echo "FAIL features: cargo tree lists no features of embedded-charts for $backend"
        return 1
    fi
    if grep -qxE 'std|alloc' <<<"$features"; then
        echo "FAIL features: $backend enables std or alloc"
        return 1
    fi
}

# run_status <side> <exit status>
run_status() {
    case $2 in
    0) return 0 ;;
    124 | 137) echo "FAIL timeout: the $1 run did not finish" ;;
    *) echo "FAIL exit: the $1 run ended with status $2" ;;
    esac
    return 1
}

# judge <side> <backend> <output file>: the rules every output must meet on its
# own. Prints FAIL lines and returns 1 on any fault.
judge() {
    awk -v side="$1" -v backend="$2" -v list="${cases[*]}" '
    function fail(text) { print "FAIL " text " (" side ")"; bad = 1 }
    function field(key,    i) {
        for (i = 2; i <= NF; i++)
            if (index($i, key "=") == 1) return substr($i, length(key) + 2)
        return ""
    }
    /^(PANIC|HARDFAULT)/ { fail("panic: " $0); next }
    $1 == "START" { if (field("backend") == backend) started = 1; next }
    $1 == "END" { ended = field("cases"); next }
    $1 == "REF" {
        name = field("name")
        if (name in k) fail("duplicate: case " name)
        k[name] = field("K") + 0
        sum[name] = field("sum")
        if (field("result") != "Ok")
            fail("reference: " name " returned " field("result") " without a fault")
        if (field("lit") + 0 == 0) fail("reference: " name " drew nothing")
        if (k[name] < 3) fail("reference: " name " makes fewer than 3 calls")
        next
    }
    $1 == "FAILAT" {
        name = field("name"); pos = field("pos"); n = field("N") + 0
        at = name " at " pos " call " n " of " field("K")
        if ((name, pos) in seen) fail("duplicate: " at)
        seen[name, pos] = 1
        if (!(name in k)) { fail("order: " at " has no reference"); next }
        want = pos == "first" ? 1 : pos == "last" ? k[name] : int((k[name] + 1) / 2)
        if (field("K") + 0 != k[name] || n != want)
            fail("position: " at ", expected call " want)
        if (field("after") + 0 < 0) fail("not reached: " at)
        if (field("result") == "Ok") fail("swallowed: " at " returned Ok")
        else if (field("result") !~ /^Err\(.+\)$/) fail("result: " at)
        if (field("redraw") != "Ok" || field("sum") != sum[name])
            fail("redraw: " at " gave " field("redraw") " " field("sum") ", first drawing " sum[name])
        next
    }
    { fail("unknown line: " $0) }
    END {
        count = split(list, names, " ")
        for (i = 1; i <= count; i++) {
            name = names[i]
            if (!(name in k)) { fail("missing: case " name); continue }
            split("first middle last", positions, " ")
            for (p = 1; p <= 3; p++)
                if (!((name, positions[p]) in seen))
                    fail("missing: " name " at the " positions[p] " call")
        }
        total = 0
        for (name in k) total++
        if (total != count) fail("unlisted: " total " cases, " count " listed")
        if (!started) fail("missing: START line for " backend)
        if (ended != count) fail("missing: END line for " count " cases")
        exit bad
    }' "$3"
}

# table <output file>: type against the result of the three positions.
table() {
    awk '
    function field(key,    i) {
        for (i = 2; i <= NF; i++)
            if (index($i, key "=") == 1) return substr($i, length(key) + 2)
    }
    BEGIN { f = "%-14s %5s  %-28s %-28s %-28s\n"
            printf f, "case", "K", "first (N, result, after)", "middle", "last" }
    $1 == "FAILAT" {
        cell = field("N") " " field("result") " " field("after")
        sub(/RenderingError/, "Rendering", cell)
        row[field("pos")] = cell
        if (field("pos") == "last")
            printf f, field("name"), field("K"), row["first"], row["middle"], row["last"]
    }' "$1"
}

check_backend() {
    local backend=$1 host=$work/$1.host image=$work/$1.target bad=0 rc
    echo "== $backend"
    no_std_feature_only "$backend" || return 1
    build "$backend" || return 1
    build "$backend" --target "$triple" || return 1

    rc=0
    timeout --foreground --kill-after=5 "$limit" "$target_dir/release/draw-fail" >"$host" || rc=$?
    run_status host "$rc" || bad=1
    rc=0
    timeout --foreground --kill-after=5 "$limit" qemu-system-arm -machine mps2-an385 -cpu cortex-m3 \
        -nographic -semihosting-config enable=on,target=native \
        -kernel "$target_dir/$triple/release/draw-fail" >"$image" </dev/null || rc=$?
    run_status target "$rc" || bad=1

    judge host "$backend" "$host" || bad=1
    judge target "$backend" "$image" || bad=1
    if ! diff "$host" "$image" >"$work/diff"; then
        echo "FAIL differs: host (<) and target (>)"
        head -n 20 "$work/diff"
        bad=1
    fi
    [ "$bad" -eq 0 ] || return 1
    table "$image"
    echo "MATCH $backend: ${#cases[@]} cases, every line equal on host and target"
}

# expect_fail <fault> <pattern that a FAIL line must match> [seconds]
# Runs check_backend, as a normal run does, with the fault built in.
expect_fail() {
    local fault=$1 pattern=$2 seconds=${3:-$limit} out
    if out=$(DRAW_FAIL_FAULT=$fault limit=$seconds check_backend floating-point 2>&1); then
        echo "SELF-TEST FAILED: $fault was not noticed"
        return 1
    fi
    if ! grep -qE "$pattern" <<<"$out"; then
        echo "SELF-TEST FAILED: $fault gave the wrong reason:"
        echo "$out"
        return 1
    fi
    echo "-- $fault: noticed"
    grep -m 4 -E "$pattern" <<<"$out" | sed 's/^/   /'
}

# expect_leak <name> <sed expression that plants std in a copy of Cargo.toml>
expect_leak() {
    local copy=$work/leak-$1 out
    mkdir -p "$copy"
    cp -r "$here/Cargo.lock" "$here/build.rs" "$here/src" "$copy"
    sed -e "s|path = \"../../..\"|path = \"$here/../../..\"|" -e "$2" \
        "$here/Cargo.toml" >"$copy/Cargo.toml"
    if out=$(here=$copy no_std_feature_only floating-point 2>&1); then
        echo "SELF-TEST FAILED: std through the $1 was not noticed"
        return 1
    fi
    if ! grep -qx 'FAIL features: floating-point enables std or alloc' <<<"$out"; then
        echo "SELF-TEST FAILED: std through the $1 gave the wrong reason:"
        echo "$out"
        return 1
    fi
    echo "-- std through the $1: noticed"
}

self_test() {
    local status=0
    expect_leak features-table \
        's|^floating-point = \[|&"embedded-charts/std", |' || status=1
    expect_leak dependency-line 's|"error-bars",|& "std",|' || status=1
    export DRAW_FAIL_FAULT
    expect_fail swallow '^FAIL swallowed: bar ' || status=1
    expect_fail missing '^FAIL missing: case heatmap ' || status=1
    expect_fail redraw '^FAIL redraw: pie ' || status=1
    expect_fail differ '^FAIL differs' || status=1
    expect_fail panic '^FAIL panic: PANIC' || status=1
    # The image reaches the hanging case within a second.
    expect_fail hang '^FAIL timeout: the target run' 10 || status=1
    return "$status"
}

command -v qemu-system-arm >/dev/null || die "qemu-system-arm not found"
# A fault left in the environment must not reach a normal build.
unset DRAW_FAIL_FAULT
# It would move the host program.
unset CARGO_BUILD_TARGET
mkdir -p "$target_dir"
# Two checks at once would overwrite each other's programs and logs.
exec 9>"$target_dir/check.lock"
flock 9
work=$(mktemp -d "$target_dir/check.XXXXXX")
trap 'rm -rf "$work"' EXIT
# With --foreground above, so that Ctrl-C stops the emulator and the check.
trap 'exit 130' INT

status=0
case "${1:-}" in
--self-test)
    self_test || status=1
    ;;
"")
    for backend in "${backends[@]}"; do
        check_backend "$backend" || status=1
    done
    ;;
*) die "usage: check.sh [--self-test]" ;;
esac
if [ "$status" -eq 0 ]; then echo "PASS"; else echo "FAILED" >&2; fi
exit "$status"
