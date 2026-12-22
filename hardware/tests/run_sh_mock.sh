#!/usr/bin/env bash
# End-to-end test of hardware/run.sh with fake sudo, usbip, probe-rs, espflash
# and stty first on PATH. No board, no root, no network; needs bash, coreutils,
# util-linux `script` (run.sh itself needs it) and cargo (for the reference).
#
#   bash hardware/tests/run_sh_mock.sh
set -u

here=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
run=$(cd "$here/.." && pwd)/run.sh
repo=$(cd "$here/../.." && pwd)
[ -n "${TMPDIR:-}" ] || { echo "set TMPDIR (scratch files never go to /tmp)"; exit 2; }
tmp=$(mktemp -d "$TMPDIR/run-sh-mock.XXXXXX")
trap 'for f in "$tmp"/*.pid; do [ -f "$f" ] && kill -KILL "$(cat "$f")" 2>/dev/null; done; rm -rf "$tmp"' EXIT

fails=0
pass() { printf 'PASS %s\n' "$1"; }
fail() { printf 'FAIL %s\n' "$1"; fails=$((fails + 1)); }
# ok <name> <command...>: PASS when the command succeeds.
ok() { local n=$1; shift; if "$@"; then pass "$n"; else fail "$n"; fi; }

# --------------------------------------------------------------- the fakes
fake=$tmp/bin
mkdir -p "$fake"

# The expected output of the board, from the host reference.
if ! (cd "$repo" && cargo run -q --manifest-path hardware/chart-bench/Cargo.toml \
    --example reference -- frdm-mcxa153) >"$tmp/ref" 2>"$tmp/ref.err"; then
    cat "$tmp/ref.err"
    echo "FAIL cannot build the host reference"
    exit 1
fi
grep -c '^RUN ' "$tmp/ref" | grep -qv '^0$' || { echo "FAIL reference has no RUN line"; exit 1; }

# sudo: runs the command, no root.
printf '#!/bin/sh\nexec "$@"\n' >"$fake/sudo"

# usbip: state in $FAKE_DIR/attached (the adapter), calls in $FAKE_DIR/usbip.log.
cat >"$fake/usbip" <<'EOF'
#!/usr/bin/env bash
echo "$*" >>"$FAKE_DIR/usbip.log"
case $1 in
attach)
    [ -z "${FAKE_ATTACH_FAIL:-}" ] || exit 1
    echo "$3" >"$FAKE_DIR/attached" ;;
detach) rm -f "$FAKE_DIR/attached" ;;
port)
    echo "Imported USB devices"
    echo "===================="
    if [ -f "$FAKE_DIR/attached" ]; then
        echo "Port 05: <Port in Use> at High Speed(480Mbps)"
        echo "       NXP : unknown product (1fc9:0143)"
        echo "       $FAKE_BUSID -> usbip://$(cat "$FAKE_DIR/attached"):3240/1-1"
        echo "           -> remote bus/dev 001/003"
    fi ;;
esac
EOF

# probe-rs: "flashes" unless the image's checksum is the one flashed before
# (what --preverify gives), prints the reference, then runs until killed.
# Modes: FAKE_MODE=hang answers no command. FAKE_MODE=fault answers a command
# with a hard fault line, written in two pieces as the firmware does, and no END.
# FAKE_BOOT=<script> replaces the boot output (default: the reference's READY).
cat >"$fake/probe-rs" <<'EOF'
#!/usr/bin/env bash
if [ "${1:-}" = --version ]; then echo "probe-rs 0.32.0 (fake)"; exit 0; fi
echo "$$" >"$FAKE_DIR/probe-rs.pid"
echo "$*" >>"$FAKE_DIR/probe-rs.args"
elf=${*: -1}
sum=$(cksum <"$elf")
if [ "$sum" = "$(cat "$FAKE_DIR/flashed" 2>/dev/null)" ]; then
    echo skipped >>"$FAKE_DIR/flash.log"
else
    echo "$sum" >"$FAKE_DIR/flashed"
    echo flashed >>"$FAKE_DIR/flash.log"
fi
trap 'echo gone >>"$FAKE_DIR/probe-rs.log"; exit 0' TERM
if [ -n "${FAKE_BOOT:-}" ]; then . "$FAKE_BOOT"; else grep '^READY' "$FAKE_REF"; fi
while IFS= read -r line; do
    line=${line%$'\r'}
    echo "got $line" >>"$FAKE_DIR/probe-rs.log"
    [ "${FAKE_MODE:-}" = hang ] && continue
    if [ "${FAKE_MODE:-}" = fault ]; then
        echo 'INFO before the fault'
        printf '> HARDFAULT pc=00001234 lr=000'
        sleep 0.5
        printf '05678 cfsr=00008200 bfar=deadbeef frame=20005f00\n'
        continue
    fi
    case $line in
    std) grep '^RUN' "$FAKE_REF"; echo END
         echo "after END" ;;   # noise after END must not be collected
    *) echo "ERR unknown command: $line"; echo END ;;
    esac
done
sleep 600 &
wait
EOF

# espflash: records the call; FAKE_ESPFLASH_FAIL makes it fail.
cat >"$fake/espflash" <<'EOF'
#!/usr/bin/env bash
echo "$*" >>"$FAKE_DIR/espflash.log"
[ -z "${FAKE_ESPFLASH_FAIL:-}" ] || { echo "espflash: no device" >&2; exit 1; }
# FAKE_SERIAL=<fifo>: the board boots into it, and answers one command later.
if [ -n "${FAKE_SERIAL:-}" ]; then
    (
        sleep 0.5
        printf 'boot noise\r\nREADY board=m5stack-core-basic backend=floating-point\r\n'
        sleep 5
        printf 'END\r\n'
    ) >"$FAKE_SERIAL" 2>/dev/null </dev/null &
fi
EOF
# stty: the port of the Core Basic is a plain file here.
printf '#!/bin/sh\nexit 0\n' >"$fake/stty"
chmod +x "$fake"/*

head -c 64 /dev/urandom >"$tmp/elf1"
head -c 64 /dev/urandom >"$tmp/elf2"

# attach waits for /sys/bus/usb/devices/<local bus id> to exist: use a real entry.
# Without USB devices (containers), the fake reports the local bus id "." so
# that /sys/bus/usb/devices/. exists; only the Core Basic tty lookup uses it
# beyond that, and the tests give the Core Basic RUN_PORT.
busid=$(find /sys/bus/usb/devices/ -mindepth 1 -maxdepth 1 -name '[0-9]*' -printf '%f\n' 2>/dev/null | head -n 1)
have_sys=1
if [ -z "$busid" ]; then
    busid=.
    if [ ! -d /sys/bus/usb/devices ]; then
        have_sys=0
        echo "SKIP the run-mode tests: no /sys/bus/usb/devices here"
    fi
fi

# new_state: a fresh fake world in $tmp/w (nothing attached, nothing flashed).
new_state() {
    rm -rf "$tmp/w"
    mkdir -p "$tmp/w"
    : >"$tmp/w/usbip.log"
}
# runsh <args...>: run.sh with the fakes; stdout in w/out, stderr in w/err.
runsh() {
    FAKE_DIR=$tmp/w FAKE_REF=$tmp/ref FAKE_BUSID=$busid \
        PATH=$fake:$PATH SUDO=sudo USBIP=usbip PROBE_RS=probe-rs ESPFLASH=espflash \
        RUN_ELF=${ELF:-$tmp/elf1} RUN_READY_TIMEOUT=20 RUN_CMD_TIMEOUT=${CMD_TIMEOUT:-20} \
        timeout 60 "$run" "$@" >"$tmp/w/out" 2>"$tmp/w/err"
}
usbip_calls() { sed -n "s/^$1 /$1 /p" "$tmp/w/usbip.log"; }
probe_gone() { ! kill -0 "$(cat "$tmp/w/probe-rs.pid")" 2>/dev/null; }
# Waits (up to 20 s) for a file to contain a pattern.
wait_for() {
    local i
    for i in $(seq 100); do grep -qs -- "$2" "$1" && return 0; sleep 0.2; done
    return 1
}

# -------------------------------------------------- run mode, MCXA153
if [ "$have_sys" = 1 ]; then
    new_state
    runsh frdm-mcxa153 std
    rc=$?
    ok "run: exit 0" test "$rc" = 0
    ok "attach: usbip attach -r frdm-mcxa153-console -b 1-1" \
        grep -qx 'attach -r frdm-mcxa153-console -b 1-1' "$tmp/w/usbip.log"
    ok "attach: exactly one attach call" test "$(usbip_calls attach | wc -l)" = 1
    ok "flash: first run passes --preverify and flashes" \
        bash -c "grep -q -- '--preverify' '$tmp/w/probe-rs.args' && [ \"\$(cat '$tmp/w/flash.log')\" = flashed ]"
    { grep '^READY' "$tmp/ref"; grep '^RUN' "$tmp/ref"; echo END; } >"$tmp/want"
    ok "collect: output is READY, the RUN lines, then END (nothing after END)" \
        cmp -s "$tmp/want" "$tmp/w/out"
    ok "stop: probe-rs got SIGTERM and is gone" \
        bash -c "grep -qx gone '$tmp/w/probe-rs.log'" 
    ok "stop: probe-rs process no longer exists" probe_gone
    ok "detach: on normal exit (usbip detach -p 5)" \
        grep -qx 'detach -p 5' "$tmp/w/usbip.log"
    ok "detach: the adapter is no longer attached" test ! -f "$tmp/w/attached"

    # The same image again: nothing is flashed anew.
    runsh frdm-mcxa153 std
    ok "flash: second run with an unchanged image passes --preverify again" \
        test "$(grep -c -- '--preverify' "$tmp/w/probe-rs.args")" = 2
    ok "flash: second run with an unchanged image does not flash" \
        test "$(tr '\n' ' ' <"$tmp/w/flash.log")" = 'flashed skipped '
    ok "collect: second run prints the same lines" cmp -s "$tmp/want" "$tmp/w/out"
    # A changed image is flashed.
    ELF=$tmp/elf2 runsh frdm-mcxa153 std
    ok "flash: a changed image is flashed" \
        test "$(tr '\n' ' ' <"$tmp/w/flash.log")" = 'flashed skipped flashed '

    # Two commands in one session, one attach.
    new_state
    runsh frdm-mcxa153 'std ; bogus'
    { grep '^READY' "$tmp/ref"; grep '^RUN' "$tmp/ref"; echo END
      echo 'ERR unknown command: bogus'; echo END; } >"$tmp/want2"
    ok "collect: two commands, each up to its END" cmp -s "$tmp/want2" "$tmp/w/out"
    ok "attach: one attach for two commands" test "$(usbip_calls attach | wc -l)" = 1

    # Already attached: reused and not detached.
    new_state
    echo frdm-mcxa153-console >"$tmp/w/attached"
    runsh frdm-mcxa153 std
    ok "already attached: run succeeds with the same output" \
        bash -c "cmp -s '$tmp/want' '$tmp/w/out'"
    ok "already attached: no attach call" test "$(usbip_calls attach | wc -l)" = 0
    ok "already attached: no detach call" test "$(usbip_calls detach | wc -l)" = 0
    ok "already attached: still attached" test -f "$tmp/w/attached"
    # Another adapter's device on the bus id does not count as attached.
    new_state
    echo some-other-console >"$tmp/w/attached"
    runsh frdm-mcxa153 std
    ok "other adapter attached: this adapter is attached anyway" \
        grep -qx 'attach -r frdm-mcxa153-console -b 1-1' "$tmp/w/usbip.log"

    # RUN_ADAPTER and RUN_KEEP_ATTACHED.
    new_state
    RUN_ADAPTER=my-adapter RUN_KEEP_ATTACHED=1 runsh frdm-mcxa153 std
    ok "RUN_ADAPTER: attach -r my-adapter -b 1-1" \
        grep -qx 'attach -r my-adapter -b 1-1' "$tmp/w/usbip.log"
    ok "RUN_KEEP_ATTACHED=1: no detach" test "$(usbip_calls detach | wc -l)" = 0

    # Error: the session never answers (command timeout): detach, probe-rs gone.
    new_state
    FAKE_MODE=hang CMD_TIMEOUT=2 runsh frdm-mcxa153 std
    rc=$?
    ok "error (no END): exit status non-zero" test "$rc" != 0
    ok "error (no END): message names RUN_CMD_TIMEOUT" grep -q RUN_CMD_TIMEOUT "$tmp/w/err"
    ok "error (no END): detached" grep -qx 'detach -p 5' "$tmp/w/usbip.log"
    ok "error (no END): probe-rs gone" probe_gone

    # Interrupt: SIGTERM while waiting for END (the trap is the same as for
    # Ctrl-C; a shell without a terminal starts background jobs with SIGINT
    # ignored, which no script can trap, so SIGTERM is what can be sent here).
    new_state
    (
        FAKE_DIR=$tmp/w FAKE_REF=$tmp/ref FAKE_BUSID=$busid FAKE_MODE=hang \
            PATH=$fake:$PATH SUDO=sudo USBIP=usbip PROBE_RS=probe-rs \
            RUN_ELF=$tmp/elf1 RUN_READY_TIMEOUT=20 RUN_CMD_TIMEOUT=60 \
            exec "$run" frdm-mcxa153 std >"$tmp/w/out" 2>"$tmp/w/err"
    ) &
    pid=$!
    if wait_for "$tmp/w/probe-rs.log" '^got std'; then
        kill -TERM "$pid"
        wait "$pid"; rc=$?
        ok "interrupt: exit status 143" test "$rc" = 143
    else
        kill -KILL "$pid" 2>/dev/null
        fail "interrupt: the session never started"
    fi
    ok "interrupt: detached" grep -qx 'detach -p 5' "$tmp/w/usbip.log"
    ok "interrupt: probe-rs gone" probe_gone

    # Attach failure: error exit, no detach (nothing was attached).
    new_state
    FAKE_ATTACH_FAIL=1 runsh frdm-mcxa153 std
    rc=$?
    ok "attach fails: exit status non-zero" test "$rc" != 0
    ok "attach fails: no detach and probe-rs never started" \
        bash -c "[ ! -e '$tmp/w/probe-rs.args' ] && ! grep -q '^detach' '$tmp/w/usbip.log'"

    # Core Basic: adapter name and espflash call; a failed espflash detaches.
    new_state
    : >"$tmp/port"
    FAKE_ESPFLASH_FAIL=1 RUN_PORT=$tmp/port runsh m5stack-core-basic std
    rc=$?
    ok "core basic: attach -r m5stack-core-basic-console -b 1-1" \
        grep -qx 'attach -r m5stack-core-basic-console -b 1-1' "$tmp/w/usbip.log"
    ok "core basic: espflash flash --chip esp32 --port <port> <elf>" \
        grep -qx -- "flash --chip esp32 --port $tmp/port $tmp/elf1" "$tmp/w/espflash.log"
    ok "core basic: espflash failure is an error exit" test "$rc" != 0
    ok "core basic: espflash failure detaches" grep -qx 'detach -p 5' "$tmp/w/usbip.log"
fi

# -------------------------------------------------- boot lines and hard faults
if [ "$have_sys" = 1 ]; then
    # An earlier boot, then the latest one: its two READY lines, the second late.
    cat >"$tmp/boot.frdm" <<'EOF'
echo 'READY board=frdm-mcxa153 backend=earlier-boot'
echo 'READY frdm-mcxa153'
echo 'embedded-charts FRDM-MCXA153 128x64 1bpp clock=dwt msp=20005ff0'
echo 'RUN scn=line platform=- renderer=- i=0 us=1 fnv=00000000'
echo 'READY board=frdm-mcxa153 backend=micromath'
echo 'READY frdm-mcxa153'
EOF
    new_state
    FAKE_BOOT=$tmp/boot.frdm runsh frdm-mcxa153 std
    rc=$?
    { echo 'READY board=frdm-mcxa153 backend=micromath'; echo 'READY frdm-mcxa153'
      grep '^RUN' "$tmp/ref"; echo END; } >"$tmp/want.boot"
    ok "boot: exit 0" test "$rc" = 0
    ok "boot: both READY lines of the latest boot, once, in order" cmp -s "$tmp/want.boot" "$tmp/w/out"
    ok "boot: no warning about another board" bash -c "! grep -q 'another board' '$tmp/w/err'"
    "$run" check frdm-mcxa153 "$tmp/w/out" "$tmp/ref" >/dev/null 2>&1
    ok "boot: check mode accepts the two READY lines" test $? = 0

    # The second READY line arrives a moment after the first.
    sed "s/^echo 'READY frdm-mcxa153'\$/sleep 0.5; &/" "$tmp/boot.frdm" >"$tmp/boot.late"
    new_state
    FAKE_BOOT=$tmp/boot.late runsh frdm-mcxa153 std
    ok "late second READY: same output" cmp -s "$tmp/want.boot" "$tmp/w/out"
    ok "late second READY: no warning about another board" bash -c "! grep -q 'another board' '$tmp/w/err'"

    cat >"$tmp/boot.other" <<'EOF'
echo 'READY board=some-other-board backend=micromath'
echo 'READY some-other-board'
EOF
    new_state
    FAKE_BOOT=$tmp/boot.other runsh frdm-mcxa153 std
    ok "other board: the warning names the board= line" \
        grep -q 'another board: READY board=some-other-board backend=micromath$' "$tmp/w/err"

    # A hard fault during a command: no END follows.
    new_state
    start=$SECONDS
    FAKE_MODE=fault CMD_TIMEOUT=30 runsh frdm-mcxa153 'std ; std'
    rc=$?
    took=$((SECONDS - start))
    fault='HARDFAULT pc=00001234 lr=00005678 cfsr=00008200 bfar=deadbeef frame=20005f00'
    { grep '^READY' "$tmp/ref"; echo 'INFO before the fault'; echo "$fault"; } >"$tmp/want.fault"
    ok "hard fault: exit status non-zero" test "$rc" != 0
    ok "hard fault: does not wait for RUN_CMD_TIMEOUT (took ${took}s of 30)" test "$took" -lt 15
    ok "hard fault: lines up to and including the whole fault line" cmp -s "$tmp/want.fault" "$tmp/w/out"
    ok "hard fault: the message quotes it" grep -qF "hard fault: $fault" "$tmp/w/err"
    ok "hard fault: the next command is not sent" test "$(grep -c '^got ' "$tmp/w/probe-rs.log")" = 1
    ok "hard fault: detached" grep -qx 'detach -p 5' "$tmp/w/usbip.log"
    ok "hard fault: probe-rs gone" probe_gone

    # A hard fault before READY.
    echo "echo 'HARDFAULT pc=00000001 lr=00000002 cfsr=00000003 bfar=00000004 frame=00000005'" >"$tmp/boot.fault"
    new_state
    start=$SECONDS
    FAKE_BOOT=$tmp/boot.fault runsh frdm-mcxa153 std
    rc=$?
    took=$((SECONDS - start))
    ok "hard fault at boot: exit status non-zero" test "$rc" != 0
    ok "hard fault at boot: does not wait for RUN_READY_TIMEOUT (took ${took}s of 20)" test "$took" -lt 10
    ok "hard fault at boot: the fault line is shown" grep -q '^HARDFAULT pc=00000001 ' "$tmp/w/out"

    # Core Basic: one banner, printed as before.
    new_state
    mkfifo "$tmp/serial"
    FAKE_SERIAL=$tmp/serial RUN_PORT=$tmp/serial runsh m5stack-core-basic std
    rc=$?
    printf 'READY board=m5stack-core-basic backend=floating-point\nEND\n' >"$tmp/want.cb"
    ok "core basic boot: exit 0" test "$rc" = 0
    ok "core basic boot: the one banner, then the reply" cmp -s "$tmp/want.cb" "$tmp/w/out"
    ok "core basic boot: no warning" bash -c "! grep -q 'another board' '$tmp/w/err'"
fi

# ------------------------------------------------------------- check mode
cp "$tmp/ref" "$tmp/good.log"
nruns=$(grep -c '^RUN ' "$tmp/ref")
# Alter the draw= value of the last RUN line (its last hex digit, 0<->1, ...).
alt=$(grep '^RUN .* draw=' "$tmp/ref" | tail -n 1)
alt_name=$(sed 's/.* name=\([^ ]*\).*/\1/' <<<"$alt")
alt_draw=$(sed 's/.* draw=\([^ ]*\).*/\1/' <<<"$alt")
bad_draw=${alt_draw%?}$(tr '0-9a-f' '1-9a-f0' <<<"${alt_draw: -1}")
awk -v l="$alt" -v d="draw=$alt_draw" -v b="draw=$bad_draw" \
    '$0 == l { i = index($0, d); $0 = substr($0, 1, i - 1) b substr($0, i + length(d)) } { print }' \
    "$tmp/ref" >"$tmp/bad.log"
ok "check: the altered log differs from the reference in one line" \
    test "$(diff "$tmp/ref" "$tmp/bad.log" | grep -c '^>')" = 1
# Without a reference file: the reference comes from cargo, as documented.
(cd "$repo" && "$run" check frdm-mcxa153 "$tmp/good.log") >"$tmp/co" 2>&1
ok "check: frdm-mcxa153 <reference log> exits 0 (reference from cargo)" test $? = 0
ok "check: every line MATCHes" grep -q "^check frdm-mcxa153: $nruns match, 0 bad" "$tmp/co"
(cd "$repo" && "$run" check frdm-mcxa153 "$tmp/bad.log") >"$tmp/co" 2>&1
rc=$?
ok "check: one altered draw= exits non-zero" test "$rc" = 1
ok "check: the DIFF names the scenario and field" \
    grep -qx "DIFF $alt_name draw=$bad_draw/$alt_draw" "$tmp/co"
# RUN_FEATURES names the math backend: check builds that backend's reference.
if ! (cd "$repo" && cargo run -q --manifest-path hardware/chart-bench/Cargo.toml \
    --no-default-features --features libm-math \
    --example reference -- frdm-mcxa153) >"$tmp/libm.log" 2>"$tmp/ref.err"; then
    cat "$tmp/ref.err"
    fail "check: cannot build the libm-math reference"
fi
ok "check: the libm-math log names its backend" \
    grep -qx 'READY board=frdm-mcxa153 backend=libm-math' "$tmp/libm.log"
(cd "$repo" && RUN_FEATURES=libm-math "$run" check frdm-mcxa153 "$tmp/libm.log") >"$tmp/co" 2>&1
rc=$?
ok "check: RUN_FEATURES=libm-math exits 0" test "$rc" = 0
ok "check: RUN_FEATURES=libm-math: every line MATCHes" \
    grep -q "^check frdm-mcxa153: $nruns match, 0 bad" "$tmp/co"
ok "check: RUN_FEATURES=libm-math builds the libm-math reference" \
    grep -q -- '--no-default-features --features libm-math --example reference' "$tmp/co"
[ "$rc" = 0 ] || sed 's/^/     | /' "$tmp/co"
# The log a real run produced (through the fake) checks clean too.
if [ "$have_sys" = 1 ]; then
    new_state
    runsh frdm-mcxa153 std
    "$run" check frdm-mcxa153 "$tmp/w/out" "$tmp/ref" >/dev/null 2>&1
    ok "check: the collected run output passes" test $? = 0
fi

# -------------------------------------------------- RUN_SYSFS: a fake sysfs tree
# Works without /sys/bus/usb/devices: the attach waits for the fake entry.
sysroot=$tmp/sysfs
mkdir -p "$sysroot/bus/usb/devices/7-7"
real_busid=$busid
busid=7-7
export RUN_SYSFS=$sysroot
new_state
runsh frdm-mcxa153 std
ok "sysfs override: run succeeds" test $? = 0
ok "sysfs override: one attach" test "$(usbip_calls attach | wc -l)" = 1
ok "sysfs override: detached, as run.sh attached" test "$(usbip_calls detach | wc -l)" = 1
ok "sysfs override: no longer attached" test ! -f "$tmp/w/attached"
new_state
echo frdm-mcxa153-console >"$tmp/w/attached"
runsh frdm-mcxa153 std
ok "sysfs override, already attached: succeeds" test $? = 0
ok "sysfs override, already attached: no attach" test "$(usbip_calls attach | wc -l)" = 0
ok "sysfs override, already attached: no detach" test "$(usbip_calls detach | wc -l)" = 0
# The device never shows up in the fake tree: error, and run.sh detaches what it attached.
new_state
rm -rf "$sysroot/bus/usb/devices/7-7"
RUN_SYSFS=$sysroot runsh frdm-mcxa153 std
rc=$?
rm -rf "$sysroot"
ok "sysfs override: device missing in the tree is an error" test "$rc" != 0
ok "sysfs override: the real /sys is not consulted" test ! -d /sys/bus/usb/devices/7-7
unset RUN_SYSFS
busid=$real_busid

if [ "$fails" = 0 ]; then
    echo "run_sh_mock: all passed"
else
    echo "run_sh_mock: $fails failed"
    exit 1
fi
