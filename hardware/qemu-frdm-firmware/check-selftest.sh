#!/usr/bin/env bash
# Shows that check.sh fails when it should. It runs check.sh once for a real
# emulator log, then compares edited copies of that log and of expected.txt.
# The second group of cases covers the charts, the stack limit and the over-long
# line. The last group changes the firmware crate in a scratch copy of the
# sources (under TMPDIR) for settings-check.sh.
# Needs what check.sh needs. Exit status: 0 all cases behave, 1 one does not,
# 2 a tool is missing.
set -euo pipefail

here=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT

echo "== real run"
rc=0
LOG=$tmp/log "$here/check.sh" >"$tmp/out" 2>&1 || rc=$?
if [ "$rc" -ne 0 ]; then
    cat "$tmp/out"
    echo "check-selftest.sh: check.sh itself fails (exit $rc)" >&2
    exit "$rc"
fi

failed=0

# expect STATUS TEXT NAME COMMAND...: COMMAND must exit with STATUS and print
# TEXT.
expect() {
    local want=$1 text=$2 name=$3 rc=0
    shift 3
    "$@" >"$tmp/out" 2>&1 || rc=$?
    if [ "$rc" -eq "$want" ] && grep -qF -- "$text" "$tmp/out"; then
        echo "ok   $name"
    else
        echo "FAIL $name: exit $rc, wanted $want and '$text'"
        tail -n 20 "$tmp/out"
        failed=1
    fi
}

# edited FILE SED-SCRIPT OUTPUT: a changed copy; the script must change it.
edited() {
    sed "$2" "$1" >"$3"
    if cmp -s "$1" "$3"; then
        echo "check-selftest.sh: '$2' changes nothing in $1" >&2
        exit 1
    fi
}

check=$here/check.sh
exp=$here/expected.txt

expect 0 "all 10 variants match" "saved log" "$check" --compare "$tmp/log"

edited "$exp" 's/^\(k_sin sin on\) 25296c42 /\1 25296c43 /' "$tmp/exp"
expect 1 "DIFF k_sin sin=on: run i=0" "edited expected fnv" \
    "$check" --compare "$tmp/log" "$tmp/exp"

edited "$exp" 's/^\(k_rect rect off f989beb3\) 864$/\1 865/' "$tmp/exp"
expect 1 "DIFF k_rect rect=off: run i=0" "edited expected lit" \
    "$check" --compare "$tmp/log" "$tmp/exp"

edited "$tmp/log" '/^RUN scn=k_cos .*cos=on .* i=7 /d' "$tmp/bad"
expect 1 "DIFF k_cos cos=on: missing run" "one missing run" "$check" --compare "$tmp/bad"

edited "$tmp/log" '/^RUN scn=k_rect .*rect=on /d' "$tmp/bad"
expect 1 "DIFF k_rect rect=on: missing run" "missing variant" "$check" --compare "$tmp/bad"

edited "$tmp/log" '/^RUN scn=k_line .* i=3 /p' "$tmp/bad"
expect 1 "DIFF extra run" "repeated run" "$check" --compare "$tmp/bad"

edited "$tmp/log" 's/^\(RUN scn=k_line .*\) i=24 \(.*\)$/&\n\1 i=25 \2/' "$tmp/bad"
expect 1 "DIFF extra run" "26th run" "$check" --compare "$tmp/bad"

# Gives every on run of a kernel the lowest cycle count of its off runs.
for kernel in line rect; do
    off=$(sed -n "s/^RUN scn=k_$kernel .* $kernel=off .*cycles=\([0-9]*\) .*/\1/p" "$tmp/log" |
        sort -n | sed -n 1p)
    edited "$tmp/log" "s/^\(RUN scn=k_$kernel .* $kernel=on .*cycles=\)[0-9]*/\1$off/" "$tmp/bad"
    expect 1 "DIFF k_$kernel: switch without effect" "$kernel switch without effect" \
        "$check" --compare "$tmp/bad"
done

for word in "ERR draw failed" "PANIC" "HARDFAULT pc=00000000"; do
    edited "$tmp/log" "\$a $word" "$tmp/bad"
    expect 1 "DIFF the log has: $word" "${word%% *} in the log" "$check" --compare "$tmp/bad"
done

edited "$tmp/log" '/^# commands done$/d' "$tmp/bad"
expect 1 "did not finish" "unfinished log" "$check" --compare "$tmp/bad"

# Charts, stack limit and over-long line.
expect 0 "all chart commands match the host reference" "saved log, charts" \
    "$check" --compare "$tmp/log"
expect 0 "stack values are below 8192" "saved log, stack" "$check" --compare "$tmp/log"

# changed NAME TEXT SED-SCRIPT: the comparison of an edited log must fail.
changed() {
    edited "$tmp/log" "$3" "$tmp/bad"
    expect 1 "$2" "$1" "$check" --compare "$tmp/bad"
}

# The output of one command: from its "# cmd:" line to its END line.
std='/^# cmd: std$/,/^END/'
pie='/^# cmd: run kind=pie n=16 radius=32$/,/^END/'
deep='/^# cmd: run 2$/,/^END/'
long='/^# cmd: x\{81\}$/,/^END/'
after='/^# cmd: run kind=bar n=1$/,/^END/'

changed "changed chart draw" "DIFF chart 'std'" "$std s/\( name=bar6 .*\) draw=[0-9a-f]*/\1 draw=00000000/"
changed "changed chart fnv" "DIFF chart 'run kind=pie n=16 radius=32'" "$pie s/ fnv=[0-9a-f]*/ fnv=00000000/"
changed "changed chart lit" "DIFF chart 'std'" "$std s/\( name=pie5r28 .*\) lit=[0-9]*/\1 lit=1/"
changed "changed ok" "DIFF chart 'std'" "$std s/\( name=line32 .*\) ok=1 /\1 ok=0 /"
changed "missing chart line" "DIFF chart 'std'" "$std{/ name=bar6 /d}"
changed "missing chart command" "DIFF chart command 3" '/^# cmd: run kind=line n=256$/,/^END/d'
changed "extra chart line" "DIFF chart 'std'" "$std{/ name=bar6 /p}"
changed "wrong scn line fnv" "DIFF chart 'run 2'" "$deep s/\( i=1 .*\) fnv=[0-9a-f]*/\1 fnv=00000000/"
changed "missing scn line run" "DIFF chart 'run 2'" "$deep{/ i=1 /d}"

changed "chart stack at the limit" "DIFF stack=8192" "$std s/\( name=line32 .*\) stack=[0-9]*/\1 stack=8192/"
changed "scn line stack over the limit" "DIFF stack=22008" "$deep s/\( i=0 .*\) stack=[0-9]*/\1 stack=22008/"
changed "kernel stack over the limit" "DIFF stack=9000" '/^RUN scn=k_cos .* i=7 /s/ stack=[0-9]*/ stack=9000/'
changed "missing stack" "DIFF no stack= value" "$std s/\( name=line32 .*\) stack=[0-9]*/\1/"
changed "stack not measured" "DIFF no stack= value" "$std s/\( name=line32 .*\) stack=[0-9]*/\1 stack=-/"
edited "$tmp/log" "$std s/\( name=line32 .*\) stack=[0-9]*/\1 stack=8191/" "$tmp/bad"
expect 0 "largest 8191" "stack just below the limit" "$check" --compare "$tmp/bad"

changed "no ERR for the long line" "DIFF chart 'xxx" "$long{/^ERR /d}"
changed "no answer after the long line" "DIFF chart 'run kind=bar n=1'" "$after{/^# cmd: /!d}"
changed "command after the long line not sent" "DIFF chart command 10" "$after d"
changed "ERR in a chart answer" "DIFF the log has: ERR draw failed" "$std s/^END\$/ERR draw failed\nEND/"
changed "ERR line too long elsewhere" "DIFF the log has: ERR line too long" "$std s/^END\$/ERR line too long\nEND/"
changed "ERR line too long twice" "DIFF the log has: ERR line too long" "$long{/^ERR /p}"
changed "another ERR for the long line" "DIFF the log has: ERR unknown command" "$long s/^ERR .*/ERR unknown command/"

printf '#!/bin/sh\nexit 1\n' >"$tmp/qemu-fails"
printf '#!/bin/sh\nexec sleep 30\n' >"$tmp/qemu-hangs"
chmod +x "$tmp/qemu-fails" "$tmp/qemu-hangs"
expect 1 "QEMU failed (exit 1)" "QEMU failure" env QEMU="$tmp/qemu-fails" "$check"
expect 1 "QEMU timed out" "timeout" env QEMU="$tmp/qemu-hangs" QEMU_TIMEOUT=1 "$check"
expect 2 "no-such-qemu not found" "missing tool" env QEMU=no-such-qemu "$check"

# Build settings: one kind of drift each, in a scratch copy of what the two
# crates are built from.
root=$(cd "$here/../.." && pwd)
tree=$tmp/tree
mkdir "$tree"
tar -C "$root" --exclude=target -cf - Cargo.toml src tests benches examples \
    hardware/chart-bench hardware/frdm-shield hardware/frdm-mcxa153 \
    hardware/qemu-frdm-firmware | tar -C "$tree" -xf -
settings=$tree/hardware/qemu-frdm-firmware/settings-check.sh
fw=$tree/hardware/frdm-mcxa153

expect 0 "build settings match" "settings of an unchanged copy" "$settings"

# drift NAME FILE TEXT SED-SCRIPT: change FILE of the firmware crate, expect
# TEXT, then restore FILE.
drift() {
    cp "$fw/$2" "$tmp/saved"
    edited "$tmp/saved" "$4" "$fw/$2"
    expect 1 "$3" "$1" "$settings"
    cp "$tmp/saved" "$fw/$2"
}

drift "changed feature" Cargo.toml "DIFF dependency embedded-charts features:" \
    '/^embedded-charts = /s/"pie"\]/"pie", "animations"]/'
drift "changed profile value" Cargo.toml \
    "DIFF [profile.release] codegen-units: firmware 16, emulator 1" \
    's/^codegen-units = 1$/codegen-units = 16/'
drift "changed rustflag" .cargo/config.toml \
    "DIFF .cargo/config.toml target.thumbv8m.main-none-eabi.rustflags:" \
    's/inline-threshold=75"/inline-threshold=100"/'
drift "changed locked version" Cargo.lock "DIFF Cargo.lock cortex-m-rt: firmware 0.0.1" \
    '/^name = "cortex-m-rt"$/{n;s/^version = .*/version = "0.0.1"/}'
# check.sh stops on a difference, before it builds.
edited "$fw/build.rs" '1s/^/\/\/ drift\n/' "$tmp/build.rs"
cp "$tmp/build.rs" "$fw/build.rs"
expect 1 "DIFF build.rs" "check.sh runs the settings check" \
    "$tree/hardware/qemu-frdm-firmware/check.sh"

if [ "$failed" -ne 0 ]; then
    echo "== selftest failed" >&2
    exit 1
fi
echo "== all cases behave"
