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
trap 'exit 129' HUP
trap 'exit 130' INT
trap 'exit 143' TERM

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

# stub NAME LINE...: a stand-in for QEMU that runs the LINEs. Asked for its
# version, it gives none.
stub() {
    local name=$1
    shift
    # shellcheck disable=SC2016 # "$1" is for the stub to expand.
    printf '%s\n' '#!/bin/sh' '[ "$1" = --version ] && exit 0' "$@" >"$tmp/$name"
    chmod +x "$tmp/$name"
}
stub qemu-fails 'exit 1'
stub qemu-hangs 'exec sleep 30'
stub qemu-floods 'exec yes'
printf '#!/bin/sh\necho "QEMU emulator version 5.2.0"\n' >"$tmp/qemu-old"
chmod +x "$tmp/qemu-old"
expect 1 "QEMU failed (exit 1)" "QEMU failure" env QEMU="$tmp/qemu-fails" "$check"
expect 1 "QEMU timed out" "timeout" env QEMU="$tmp/qemu-hangs" QEMU_TIMEOUT=1 "$check"
expect 2 "no-such-qemu not found" "missing tool" env QEMU=no-such-qemu "$check"
expect 2 "is QEMU 5.2.0, 6.0 or later is needed" "too old QEMU" \
    env QEMU="$tmp/qemu-old" "$check"
expect 1 "printed 1 MiB or more" "endless output" env QEMU="$tmp/qemu-floods" "$check"
for value in 0 abc 1.5; do
    expect 2 "QEMU_TIMEOUT must be" "QEMU_TIMEOUT=$value" env QEMU_TIMEOUT="$value" "$check"
done

# Signals during the emulator run: the exit status, no emulator left and no
# temporary file left. SIGINT goes to the process group, as from Ctrl-C.
# shellcheck disable=SC2016 # For the stub to expand.
stub qemu-signalled 'echo $$ >"$STUB_PID.new"' 'mv "$STUB_PID.new" "$STUB_PID"' 'exec sleep 30'
cat >"$tmp/signal.py" <<'PY'
import os, signal, subprocess, sys, time

name, want, check, pid_file, scratch = sys.argv[1:]
number = getattr(signal, name)
# A caller that ignores SIGINT would keep the script from trapping it.
process = subprocess.Popen(
    [check], start_new_session=True, stdout=subprocess.DEVNULL,
    preexec_fn=lambda: signal.signal(signal.SIGINT, signal.SIG_DFL),
)
try:
    end = time.monotonic() + 300
    while not os.path.exists(pid_file):
        if process.poll() is not None or time.monotonic() > end:
            sys.exit(f"the emulator did not start (exit {process.poll()})")
        time.sleep(0.05)
    with open(pid_file) as file:
        emulator = int(file.read())
    if number == signal.SIGINT:
        os.killpg(process.pid, number)
    else:
        process.send_signal(number)
    status = process.wait(timeout=15)
    if status != int(want):
        sys.exit(f"exit {status}, wanted {want}")
    try:
        os.kill(emulator, 0)
        sys.exit("the emulator still runs")
    except ProcessLookupError:
        pass
    if os.listdir(scratch):
        sys.exit(f"left behind: {os.listdir(scratch)}")
    print("stopped")
finally:
    try:
        os.killpg(process.pid, signal.SIGKILL)
    except ProcessLookupError:
        pass
PY
for case in SIGHUP:129 SIGINT:130 SIGTERM:143; do
    mkdir "$tmp/${case%:*}"
    expect 0 "stopped" "${case%:*} stops the run" env TMPDIR="$tmp/${case%:*}" \
        STUB_PID="$tmp/${case%:*}.pid" QEMU="$tmp/qemu-signalled" \
        python3 -I "$tmp/signal.py" "${case%:*}" "${case#*:}" "$check" \
        "$tmp/${case%:*}.pid" "$tmp/${case%:*}"
done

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
# The build: a stand-in for QEMU keeps the path and a copy of the ELF.
# shellcheck disable=SC2016 # For the stub to expand.
stub qemu-keeps 'for arg; do elf=$arg; done' 'echo "$elf" >"$KEEP.path"' \
    'cp "$elf" "$KEEP.elf"' 'exit 1'

# build NAME CHECKOUT [VARIABLE=VALUE...]: runs CHECKOUT's check.sh from $tmp
# with a relative CARGO_TARGET_DIR.
build() {
    local name=$1 script=$2/hardware/qemu-frdm-firmware/check.sh
    shift 2
    expect 1 "QEMU failed (exit 1)" "build: $name" env -C "$tmp" \
        CARGO_TARGET_DIR=shared KEEP="$tmp/$name" QEMU="$tmp/qemu-keeps" "$@" "$script"
}


build this "$root"
build copy "$tree"
expect 1 "differ" "each checkout has its own ELF path" \
    cmp "$tmp/this.path" "$tmp/copy.path"
expect 0 "$tmp/shared/qemu-frdm-" "relative CARGO_TARGET_DIR is the caller's" \
    cat "$tmp/copy.path"

# A parent directory's rustflags and the caller's profile do not count.
mkdir "$tree/.cargo"
printf '[target.thumbv8m.main-none-eabi]\nrustflags = ["-C", "opt-level=3"]\n' \
    >"$tree/.cargo/config.toml"
build parent-config "$tree"
expect 0 "identical" "same ELF with a parent cargo config" \
    diff -s "$tmp/copy.elf" "$tmp/parent-config.elf"
rm -r "$tree/.cargo"
build profile "$tree" CARGO_PROFILE_RELEASE_OPT_LEVEL=3 CARGO_INCREMENTAL=1
expect 0 "identical" "same ELF with CARGO_PROFILE_RELEASE_OPT_LEVEL=3" \
    diff -s "$tmp/copy.elf" "$tmp/profile.elf"

# A parent or user Cargo configuration cannot change the release profile:
# check.sh either overrides a key or stops.
# parent_config LINE...: the Cargo configuration above the scratch copy.
parent_config() {
    mkdir -p "$tree/.cargo"
    printf '%s\n' "$@" >"$tree/.cargo/config.toml"
}
parent_config '[profile.release]' 'opt-level = 3' 'lto = false' \
    'codegen-units = 16' 'debug = 0' 'panic = "unwind"' 'incremental = true'
build parent-profile "$tree"
expect 0 "identical" "same ELF with a parent release profile" \
    diff -s "$tmp/copy.elf" "$tmp/parent-profile.elf"
rm -r "$tree/.cargo"

# The Cargo home's path is part of the ELF: compare with a build that uses the
# same one, without a configuration file.
mkdir "$tmp/home"
# rustup and the registry are found through CARGO_HOME, so link what it holds.
cargo_home=${CARGO_HOME:-$HOME/.cargo}
for entry in bin registry git; do
    [ ! -e "$cargo_home/$entry" ] || ln -s "$(cd "$cargo_home" && pwd)/$entry" "$tmp/home/$entry"
done
build user-home "$tree" CARGO_HOME="$tmp/home"
printf '[profile.release]\nopt-level = 3\n' >"$tmp/home/config.toml"
build user-profile "$tree" CARGO_HOME="$tmp/home"
expect 0 "identical" "same ELF with a user release profile" \
    diff -s "$tmp/user-home.elf" "$tmp/user-profile.elf"

# refused NAME TEXT [VARIABLE=VALUE...]: check.sh of the scratch copy must stop
# with TEXT before it builds.
refused() {
    local name=$1 text=$2
    shift 2
    expect 2 "$text" "$name" env "$@" "$tree/hardware/qemu-frdm-firmware/check.sh"
}
printf '[profile.release]\nstrip = true\n' >"$tmp/home/config.toml"
refused "user key the crate does not set" \
    "$tmp/home/config.toml sets [profile.release] strip" CARGO_HOME="$tmp/home"
for line in 'overflow-checks = true' 'debug-assertions = true'; do
    parent_config '[profile.release]' "$line"
    refused "parent key the crate does not set: ${line%% *}" \
        "config.toml sets [profile.release] ${line%% *}"
done
parent_config '[profile.release.package.embedded-charts]' 'opt-level = 3'
refused "parent package profile" "sets [profile.release] package"
parent_config '[profile.release.build-override]' 'opt-level = 3'
refused "parent build-override profile" "sets [profile.release] build-override"
parent_config 'include = ["more.toml"]'
printf '[profile.release]\nrpath = true\n' >"$tree/.cargo/more.toml"
refused "included file" "more.toml sets [profile.release] rpath"
rm -r "$tree/.cargo"
mkdir "$tree/.cargo"
printf '[profile.release]\nstrip = true\n' >"$tree/.cargo/config"
refused "parent config under its old name" "config sets [profile.release] strip"
rm -r "$tree/.cargo"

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
