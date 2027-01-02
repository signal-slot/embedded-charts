#!/usr/bin/env bash
# Self-test of hardware/run.sh without a board:
#   - --help names both boards and adapters,
#   - check mode passes on a log equal to the reference and fails with DIFF,
#     MISSING or NOREF lines otherwise (with every awk found on the machine),
#   - run mode drives a fake probe-rs under the pseudo-terminal, with a fake
#     usbip: attach, READY, two commands up to END, stop, detach.
#
#   hardware/run-selftest.sh
set -euo pipefail

here=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
run=$here/run.sh
fix=$here/runner-tests
tmp=$(mktemp -d "${TMPDIR:-/tmp}/run-selftest.XXXXXX")
trap 'rm -rf "$tmp"' EXIT

fails=0
pass() { printf 'ok   %s\n' "$1"; }
fail() {
    printf 'FAIL %s\n' "$1"
    fails=$((fails + 1))
}

# expect <name> <wanted exit code> <grep pattern or ''> <command...>
expect() {
    local name=$1 want=$2 pattern=$3 rc=0
    shift 3
    "$@" >"$tmp/out" 2>"$tmp/err" || rc=$?
    if [ "$rc" != "$want" ]; then
        fail "$name: exit $rc, wanted $want"
        sed 's/^/     | /' "$tmp/out" "$tmp/err"
    elif [ -n "$pattern" ] && ! grep -qE -- "$pattern" "$tmp/out"; then
        fail "$name: no line matching '$pattern'"
        sed 's/^/     | /' "$tmp/out"
    else
        pass "$name"
    fi
}

# ------------------------------------------------------------------- --help
expect "--help" 0 'frdm-mcxa153 +frdm-mcxa153-console' "$run" --help
if grep -qE 'm5stack-core-basic +m5stack-core-basic-console' "$tmp/out"; then
    pass "--help names m5stack-core-basic-console"
else
    fail "--help does not name m5stack-core-basic-console"
fi
expect "no arguments" 2 '' "$run"
expect "unknown board" 2 '' "$run" check no-such-board "$fix/frdm-mcxa153.log" "$fix/frdm-mcxa153.ref"

# ------------------------------------------------------------- clean() filter
# Answers echoed behind the console prompt ("> OK ...") must lose the whole
# "> " prefix, not just the ">".
sed -n '/^clean() {/,/^}/p' "$run" >"$tmp/clean.sh"
got=$(printf '> OK list\n> SCN a b\n> OPT x\n> PANIC y\n> END n=1\n' | bash -c '. "$1"; clean' _ "$tmp/clean.sh")
want=$(printf 'OK list\nSCN a b\nOPT x\nPANIC y\nEND n=1')
if [ "$got" = "$want" ]; then
    pass "clean() strips the '> ' prompt"
else
    fail "clean() strips the '> ' prompt"
    printf '%s\n' "$got" | sed 's/^/     | /'
fi

# --------------------------------------------------------------- check mode
log=$fix/frdm-mcxa153.log
ref=$fix/frdm-mcxa153.ref
sed 's/draw=5e6f7081/draw=5e6f7082/' "$log" >"$tmp/draw.log"
# m5stack-boot-check.sh compares this line as a whole.
expect "check: the summary line of a good log" 0 '^check frdm-mcxa153: [0-9]+ match, 0 bad \(0 missing\)$' \
    "$run" check frdm-mcxa153 "$log" "$ref"
grep -v 'name=pie5' "$log" >"$tmp/missing.log"
{
    cat "$log"
    echo 'RUN board=frdm-mcxa153 name=pie9 kind=pie n=9 radius=40 reps=1 ok=1 cycles=1 us=- stack=1 draw=00000000 fnv=- lit=-'
} >"$tmp/noref.log"
sed 's/ok=1 cycles=11122894/ok=0 cycles=11122894/' "$log" >"$tmp/notok.log"
grep -v 'RUN board' "$log" >"$tmp/norun.log"
# Legacy RUN lines and OK/SCN/OPT/INFO lines are not compared.
{
    echo 'RUN scn=line32 cycles=5 us=- stack=7'
    echo 'END n=1'
    echo 'OK scn line32'
    echo 'SCN name=line32'
    echo 'OPT reps=2'
    echo 'INFO whatever'
    cat "$log"
    echo 'END n=3'
} >"$tmp/legacy.log"
# Logs of a run that failed or was cut off. Every RUN line is there and matches.
{ cat "$log"; echo PANIC; } >"$tmp/panic.log"
{ cat "$log"; echo '12:00:00.123: PANIC'; } >"$tmp/panic-time.log"
# The board was reset and everything repeated in the same log.
{ echo 'Terminal> PANIC src/main.rs:1'; cat "$log"; } >"$tmp/panic-reset.log"
# The fault cut off the line being printed: its word is glued to what was sent.
{ cat "$log"; echo 'INFO us=12PANIC at src/main.rs:1:1: late'; } >"$tmp/panic-glued.log"
{ cat "$log"; echo 'INFO us=12HARDFAULT pc=00001234'; } >"$tmp/fault-glued.log"
{ cat "$log"; echo 'HARDFAULT pc=00001234 lr=00005678 cfsr=00008200 bfar=deadbeef frame=20005f00'; } >"$tmp/fault.log"
{ cat "$log"; echo 'ERR draw failed'; echo END; } >"$tmp/draw-frdm.log"
{ cat "$log"; echo 'ERR draw failed i=0'; echo 'END n=0'; } >"$tmp/draw-m5.log"
sed '/name=pie5/i ERR uart rx error' "$log" >"$tmp/err-inside.log"
grep -v '^END' "$log" >"$tmp/noend.log"
# std was cut off before its END, then sent again, without and with a reset.
{ grep -v '^END' "$log"; grep 'RUN board\|^END' "$log"; } >"$tmp/noend-std.log"
{ grep -v '^END' "$log"; cat "$log"; } >"$tmp/noend-reset.log"
# The same for a switch-protocol block, sent again or followed by another one.
block() { for i in 0 1 2; do echo "RUN scn=k_sin sqrt=off sin=$1 cos=off line=off rect=off i=$i cycles=5 stack=7 fnv=0000000a lit=0"; done; }
{ cat "$log"; block off; block off; echo 'END n=3'; } >"$tmp/noend-rerun.log"
{ cat "$log"; block off; echo 'OK opt sin=on'; echo END; block on; echo 'END n=3'; } >"$tmp/noend-opt.log"
{ cat "$log"; echo 'ERR unknown scenario'; echo END; } >"$tmp/refused.log"
{ echo 'READY board=frdm-mcxa153 backend=floating-point'; cat "$ref"; } >"$tmp/backend.ref"
# Logs and references that match but cannot be right.
one() { sed "/name=bar6/s/$1/" "$log"; } # changes the bar6 line only
sed 's/^READY board=frdm-mcxa153/READY board=m5stack-core-basic/' "$log" >"$tmp/other-ready.log"
one 'board=frdm-mcxa153/board=m5stack-core-basic' >"$tmp/other-run.log"
one 'cycles=[0-9]*/cycles=0' >"$tmp/time0.log"
one 'cycles=[0-9]*/cycles=-5' >"$tmp/timeneg.log"
one 'cycles=[0-9]*/cycles=4294967296' >"$tmp/timebig.log"
one 'cycles=/cyces=' >"$tmp/timelost.log"
one 'name=/nme=' >"$tmp/lostname.log"
grep -v '^READY' "$log" >"$tmp/noready.log"
{ cat "$log"; grep '^READY' "$log"; } >"$tmp/boots.log"
grep -v 'name=pie5\|^END' "$ref" >"$tmp/cut.ref"
: >"$tmp/empty.ref"
# A NUL byte, as a serial line can deliver one, behind the last field of every RUN line.
sed 's/lit=[0-9]*/&\x00/' "$log" >"$tmp/nul.log"
# The reference itself is a valid log.
cp "$ref" "$tmp/ref.log"

# probe-rs's own messages, before, inside (above the pie5 line) and after the
# block: as run mode prints them, in colour, and behind a prefix.
esc=$'\033'
stops=(
    'Firmware exited unexpectedly: Exception'
    'Error: Run loop exited due to a locked up core'
)
forms=(plain colour prefix glued)
for m in 0 1; do
    for form in "${forms[@]}"; do
        case $form in
        plain) line=${stops[m]} ;;
        # Codes around the line and inside the words that are looked for.
        colour) line="${esc}[1m${esc}[31m${stops[m]/ed /ed${esc}[0m ${esc}[33m}${esc}[0m"$'\r' ;;
        prefix) line="Terminal>  WARN probe_rs::cmd::run: ${stops[m]}" ;;
        # The fault cut off the line being printed.
        glued) line="us=12${stops[m]#Error: }" ;;
        esac
        { printf '%s\n' "$line"; cat "$log"; } >"$tmp/stop$m-$form-before.log"
        L=$line awk '/name=pie5/ { print ENVIRON["L"] } { print }' "$log" >"$tmp/stop$m-$form-inside.log"
        { cat "$log"; printf '%s\n' "$line"; } >"$tmp/stop$m-$form-after.log"
    done
    # The same with bare CR line ends.
    sed 's/\r$//' "$tmp/stop$m-glued-after.log" | tr '\n' '\r' >"$tmp/stop$m-barecr-after.log"
done

# Every awk on the machine, through an `awk` early in PATH.
awks=()
for a in awk gawk mawk nawk original-awk "busybox awk"; do
    read -r -a word <<<"$a"
    path=$(command -v "${word[0]}") || continue
    "$path" "${word[@]:1}" 'BEGIN { exit 0 }' </dev/null 2>/dev/null || continue
    word[0]=$path
    awks+=("${word[*]}")
done

for a in "${awks[@]}"; do
    # The absolute path: the wrapper must not run itself.
    mkdir -p "$tmp/awkbin"
    printf '#!/bin/sh\nexec %s "$@"\n' "$a" >"$tmp/awkbin/awk"
    chmod +x "$tmp/awkbin/awk"
    p=$tmp/awkbin:$PATH
    expect "[$a] check: log equal to the reference" 0 '^check frdm-mcxa153: 3 match, 0 bad' \
        env PATH="$p" "$run" check frdm-mcxa153 "$log" "$ref"
    if [ "$(grep -c '^MATCH ' "$tmp/out")" = 3 ]; then
        pass "[$a] three MATCH lines"
    else
        fail "[$a] wanted three MATCH lines"
    fi
    expect "[$a] check: reference against itself" 0 '' \
        env PATH="$p" "$run" check frdm-mcxa153 "$tmp/ref.log" "$ref"
    expect "[$a] check: one draw= differs" 1 '^DIFF bar6 draw=5e6f7082/5e6f7081$' \
        env PATH="$p" "$run" check frdm-mcxa153 "$tmp/draw.log" "$ref"
    expect "[$a] check: a line is missing" 1 '^MISSING pie5$' \
        env PATH="$p" "$run" check frdm-mcxa153 "$tmp/missing.log" "$ref"
    expect "[$a] check: a line without reference" 1 '^NOREF pie9$' \
        env PATH="$p" "$run" check frdm-mcxa153 "$tmp/noref.log" "$ref"
    expect "[$a] check: ok=0 on the board" 1 '^DIFF pie5 ok=0/1$' \
        env PATH="$p" "$run" check frdm-mcxa153 "$tmp/notok.log" "$ref"
    expect "[$a] check: legacy RUN, OK, SCN, OPT, INFO and END n= lines ignored" 0 \
        '^check frdm-mcxa153: 3 match, 0 bad' \
        env PATH="$p" "$run" check frdm-mcxa153 "$tmp/legacy.log" "$ref"
    if grep -q 'NOREF' "$tmp/out"; then fail "[$a] legacy RUN line reported as NOREF"; fi
    # broken <name> <log> <pattern>: exit 1 with that line.
    broken() {
        expect "[$a] check: $1" 1 "$3" env PATH="$p" "$run" check frdm-mcxa153 "$tmp/$2.log" "$ref"
    }
    broken "a PANIC line" panic '^ERROR the firmware stopped: PANIC$'
    broken "a PANIC line behind a timestamp" panic-time '^ERROR the firmware stopped: PANIC$'
    broken "a PANIC line, then a full rerun" panic-reset '^ERROR the firmware stopped: PANIC src/main.rs:1$'
    broken "PANIC glued to a cut-off line" panic-glued \
        '^ERROR the firmware stopped: PANIC at src/main.rs:1:1: late$'
    broken "HARDFAULT glued to a cut-off line" fault-glued '^ERROR the firmware stopped: HARDFAULT pc=00001234$'
    for m in 0 1; do
        for form in "${forms[@]}"; do
            for at in before inside after; do
                want=${stops[m]}
                [ "$form" != glued ] || want=${want#Error: }
                broken "probe-rs message $m, $form, $at the block" "stop$m-$form-$at" \
                    "^ERROR probe-rs stopped the firmware: ${want}\$"
                if grep -qx 'check frdm-mcxa153: 3 match, 0 bad (0 missing), 1 errors' "$tmp/out"; then
                    pass "[$a] probe-rs message $m, $form, $at: counted as one error"
                else
                    fail "[$a] probe-rs message $m, $form, $at: wrong summary"
                fi
            done
        done
    done
    for m in 0 1; do
        broken "probe-rs message $m, glued, bare CR, after the block" "stop$m-barecr-after" \
            "^ERROR probe-rs stopped the firmware: ${stops[m]#Error: }\$"
    done
    broken "a HARDFAULT line" fault '^ERROR the firmware stopped: HARDFAULT pc=00001234 '
    broken "ERR draw failed (MCXA153)" draw-frdm '^ERROR failed run: ERR draw failed$'
    broken "ERR draw failed i=0 (Core Basic)" draw-m5 '^ERROR failed run: ERR draw failed i=0$'
    broken "an ERR line between RUN and END" err-inside '^ERROR failed run: ERR uart rx error$'
    broken "no END after the last RUN line" noend '^ERROR no END after: RUN .*name=pie5 '
    broken "std without END, then sent again" noend-std '^ERROR no END after: RUN .*name=pie5 '
    broken "std without END, then a reset and sent again" noend-reset '^ERROR no END after: RUN .*name=pie5 '
    broken "run <n> without END, then sent again" noend-rerun '^ERROR no END after: RUN scn=k_sin .* i=2 '
    broken "run <n> without END, then another command" noend-opt '^ERROR no END after: RUN scn=k_sin .* i=2 '
    expect "[$a] check: a refused command only warns" 0 '^WARN refused command: ERR unknown scenario$' \
        env PATH="$p" "$run" check frdm-mcxa153 "$tmp/refused.log" "$ref"
    expect "[$a] check: another backend only warns" 0 \
        '^WARN backend=micromath \(reference floating-point\)$' \
        env PATH="$p" "$run" check frdm-mcxa153 "$log" "$tmp/backend.ref"
    broken "READY of another board" other-ready '^ERROR the log is of another board: READY board=m5stack-core-basic '
    broken "a RUN line of another board" other-run '^ERROR bar6 board=m5stack-core-basic '
    broken "a time of 0" time0 '^ERROR bar6 has an impossible cycles=0$'
    broken "a negative time" timeneg '^ERROR bar6 has an impossible cycles=-5$'
    broken "a time above 32 bits" timebig '^ERROR bar6 has an impossible cycles=4294967296$'
    broken "no time" timelost '^ERROR bar6 has an impossible cycles=$'
    broken "a lost scenario name has a readable NOREF" lostname '^NOREF \(none\)$'
    expect "[$a] check: no READY line warns" 0 '^WARN no "READY board=" line' \
        env PATH="$p" "$run" check frdm-mcxa153 "$tmp/noready.log" "$ref"
    expect "[$a] check: two boots warn" 0 '^WARN the log has 2 boots' \
        env PATH="$p" "$run" check frdm-mcxa153 "$tmp/boots.log" "$ref"
    expect "[$a] check: a cut reference and a log that lacks the same line" 1 '^ERROR the reference is cut off' \
        env PATH="$p" "$run" check frdm-mcxa153 "$tmp/missing.log" "$tmp/cut.ref"
    expect "[$a] check: a board log as the reference" 1 '^ERROR the reference holds measured times' \
        env PATH="$p" "$run" check frdm-mcxa153 "$tmp/draw.log" "$tmp/draw.log"
    expect "[$a] check: an empty reference is named" 1 '^ERROR the reference has no RUN line' \
        env PATH="$p" "$run" check frdm-mcxa153 "$log" "$tmp/empty.ref"
    expect "[$a] check: no RUN line" 1 '^ERROR the log has no RUN line' \
        env PATH="$p" "$run" check frdm-mcxa153 "$tmp/norun.log" "$ref"
    expect "[$a] check: NUL at the end of a RUN line" 0 '^check frdm-mcxa153: 3 match, 0 bad' \
        env PATH="$p" "$run" check frdm-mcxa153 "$tmp/nul.log" "$ref"
done
# Core Basic: a serial log with boot noise and real microsecond timings.
cbfix_log=$fix/m5stack-core-basic.log
cbfix_ref=$fix/m5stack-core-basic.ref
sed 's/draw=65148d25/draw=65148d26/' "$cbfix_log" >"$tmp/cb-draw.log"
expect "check: Core Basic log (boot noise, us timings)" 0 '^check m5stack-core-basic: 3 match, 0 bad' \
    "$run" check m5stack-core-basic "$cbfix_log" "$cbfix_ref"
expect "check: Core Basic one draw= differs" 1 '^DIFF bar6 draw=65148d26/65148d25$' \
    "$run" check m5stack-core-basic "$tmp/cb-draw.log" "$cbfix_ref"
expect "check: unreadable log" 2 '' "$run" check frdm-mcxa153 "$tmp/none.log" "$ref"

# --------------------------------------------------- RUN_FW_FEATURES
# A fake cargo records its arguments: a build fails after recording, a
# reference run prints the reference file.
cat >"$tmp/cargo" <<'EOF'
#!/usr/bin/env bash
echo "$*" >>"$FAKE_DIR/cargo.$1"
[ "$1" = build ] && exit 1
cat "$FAKE_REF"
EOF
chmod +x "$tmp/cargo"
# fwfeat <name> <wanted build args> <wanted reference features> <VAR=value...>
# The reference features are cargo's own arguments: before --example and `--`.
refrun="run -q --manifest-path hardware/chart-bench/Cargo.toml"
fwfeat() {
    local name=$1 wantb=$2 wantr="$refrun${3:+ $3} --example reference -- frdm-mcxa153"
    shift 3
    rm -f "$tmp/cargo.build" "$tmp/cargo.run"
    env FAKE_DIR="$tmp" FAKE_REF="$ref" CARGO="$tmp/cargo" "$@" \
        "$run" frdm-mcxa153 std >/dev/null 2>&1 || true
    env FAKE_DIR="$tmp" FAKE_REF="$ref" CARGO="$tmp/cargo" "$@" \
        "$run" check frdm-mcxa153 "$log" >/dev/null 2>&1 || true
    if [ "$(cat "$tmp/cargo.build" 2>/dev/null)" = "$wantb" ] &&
        [ "$(cat "$tmp/cargo.run" 2>/dev/null)" = "$wantr" ]; then
        pass "$name"
    else
        fail "$name: build '$(cat "$tmp/cargo.build" 2>/dev/null)', reference '$(cat "$tmp/cargo.run" 2>/dev/null)'"
    fi
}
fwfeat "features unset" "build --release" "" RUN_FEATURES= RUN_FW_FEATURES=
fwfeat "RUN_FEATURES=floating-point" "build --release --features floating-point" \
    "--features floating-point" RUN_FEATURES=floating-point
fwfeat "RUN_FEATURES=libm-math switches floating-point off" \
    "build --release --features libm-math" \
    "--no-default-features --features libm-math" RUN_FEATURES=libm-math
fwfeat "RUN_FEATURES with floating-point keeps the default" \
    "build --release --features libm-math floating-point" \
    "--features libm-math,floating-point" "RUN_FEATURES=libm-math floating-point"
fwfeat "RUN_FW_FEATURES only" "build --release --features shield" \
    "" RUN_FW_FEATURES=shield
fwfeat "RUN_FEATURES and RUN_FW_FEATURES" "build --release --features cordic-math,shield" \
    "--no-default-features --features cordic-math" RUN_FEATURES=cordic-math RUN_FW_FEATURES=shield
# A feature chart-bench does not have is rejected before cargo runs.
rm -f "$tmp/cargo.run"
expect "check: RUN_FEATURES=libm-math,shield is rejected" 2 '' \
    env FAKE_DIR="$tmp" FAKE_REF="$ref" CARGO="$tmp/cargo" RUN_FEATURES=libm-math,shield \
    "$run" check frdm-mcxa153 "$log"
if grep -q "'shield' is not a chart-bench feature.*RUN_FW_FEATURES" "$tmp/err" &&
    [ ! -e "$tmp/cargo.run" ]; then
    pass "the message names the feature and RUN_FW_FEATURES, cargo not run"
else
    fail "rejection message: $(cat "$tmp/err")"
fi
expect "--help documents RUN_FW_FEATURES" 0 'RUN_FW_FEATURES=shield hardware/run.sh frdm-mcxa153' "$run" --help

# --------------------------------------- RUN_FEATURES, the real reference
# The logs here are host output of the reference, not board logs.
real_cargo=${CARGO:-cargo}
if command -v "$real_cargo" >/dev/null; then
    # Runs the real cargo and keeps a copy of what the reference printed.
    cat >"$tmp/cargo-tee" <<'EOF'
#!/usr/bin/env bash
set -o pipefail
"$REAL_CARGO" "$@" | tee "$FAKE_DIR/reference.out"
EOF
    chmod +x "$tmp/cargo-tee"
    # real_ref <backend> <RUN_FEATURES value> [<cargo feature options>...]
    real_ref() {
        local backend=$1 feats=$2 host=$tmp/host-output-$1.log n
        shift 2
        if ! (cd "$here/.." && "$real_cargo" run -q --manifest-path hardware/chart-bench/Cargo.toml \
            "$@" --example reference -- frdm-mcxa153) >"$host" 2>"$tmp/err"; then
            fail "host reference, $backend: cargo failed"
            sed 's/^/     | /' "$tmp/err"
            return
        fi
        n=$(grep -c '^RUN ' "$host" || true)
        rm -f "$tmp/reference.out"
        expect "check against the host reference, RUN_FEATURES='$feats'" 0 \
            "^check frdm-mcxa153: $n match, 0 bad" \
            env FAKE_DIR="$tmp" REAL_CARGO="$real_cargo" CARGO="$tmp/cargo-tee" \
            RUN_FEATURES="$feats" "$run" check frdm-mcxa153 "$host"
        if [ "$n" -gt 0 ] && [ "$(grep -c '^MATCH ' "$tmp/out")" = "$n" ] &&
            [ "$(wc -l <"$tmp/out")" = $((n + 1)) ] &&
            grep -qx "READY board=frdm-mcxa153 backend=$backend" "$tmp/reference.out"; then
            pass "RUN_FEATURES='$feats': the reference is backend=$backend, only MATCH lines"
        else
            fail "RUN_FEATURES='$feats': wanted backend=$backend and $n MATCH lines"
        fi
    }
    real_ref floating-point ''
    real_ref floating-point floating-point
    real_ref libm-math libm-math --no-default-features --features libm-math
else
    printf 'skip check against the host reference (no cargo)\n'
fi

# ----------------------------------------------------------------- run mode
# A fake probe-rs: like the real one, it reads input for the RTT down channel
# only when stdin and stdout are terminals, and never exits on its own.
cat >"$tmp/probe-rs" <<'EOF'
#!/usr/bin/env bash
if [ "${1:-}" = --version ]; then echo "probe-rs 0.32.0 (fake)"; exit 0; fi
echo "$$" >"$FAKE_DIR/probe-rs.pid"
echo "$*" >"$FAKE_DIR/probe-rs.args"
if ! [ -t 0 ] || ! [ -t 1 ]; then echo "no terminal: output only"; exec sleep 600; fi
trap 'echo "Received SIGTERM, exiting"; echo stopped >"$FAKE_DIR/probe-rs.stopped"; exit 0' TERM
stty raw -echo
printf '      Erasing [###      ] 30%%\r      Erasing [#########] 100%%\r\n'
# FAKE_NUL=ready or end: a NUL byte behind READY or behind each end marker.
nul_ready= nul_end=
case ${FAKE_NUL:-} in
ready) nul_ready='\0' ;;
end) nul_end='\0' ;;
esac
printf 'READY%b board=frdm-mcxa153 backend=micromath\r\n' "$nul_ready"
p='Terminal> '
printf '%s' "$p"
reply() { printf '\r\033[2K%s\r\n%s' "$1" "$p"; }
line=
endl=END
while IFS= read -r -n1 -d '' c; do
    case $c in
    $'\r' | $'\n')
        printf '\r\033[2K%s%s\r\n' "$p" "$line"
        case $line in
        std)
            reply 'INFO std scenarios=3'
            while IFS= read -r l; do
                case $l in RUN*) reply "${l/cycles=- us=- stack=-/cycles=123 us=- stack=4567}" ;; esac
            done <"$FAKE_REF"
            ;;
        list)
            reply 'SCENARIO name=line32 kind=line n=32 radius=-'
            ;;
        'scn '*) reply 'OK scn line32' ;;
        'opt '*) reply 'OK opt reps=2' ;;
        'run '*)
            reply 'RUN scn=line32 cycles=5 us=- stack=7'
            reply 'RUN board=frdm-mcxa153 name=line32 kind=line n=32 radius=- reps=1 ok=1 cycles=5 us=- stack=7 draw=00000001 fnv=- lit=-'
            endl='END n=1'
            ;;
        boom)
            reply 'PANIC at src/main.rs:1:1: boom'
            ;;
        *) reply "ERR unknown command: $line" ;;
        esac
        printf '\r\033[2K%s%b\r\n%s' "$endl" "$nul_end" "$p"
        endl=END
        line=
        ;;
    *) line+=$c ;;
    esac
done
sleep 600
EOF
# A fake usbip and sudo: attach records the device, port lists it.
cat >"$tmp/usbip" <<'EOF'
#!/usr/bin/env bash
case $1 in
attach) echo "$3" >"$FAKE_DIR/attached"; echo "attach $*" >>"$FAKE_DIR/usbip.log" ;;
detach) rm -f "$FAKE_DIR/attached"; echo "detach $*" >>"$FAKE_DIR/usbip.log" ;;
port)
    echo "Imported USB devices"
    echo "===================="
    if [ -f "$FAKE_DIR/attached" ]; then
        echo "Port 00: <Port in Use> at Full Speed(12Mbps)"
        echo "       unknown vendor : unknown product (1234:5678)"
        echo "       9-9 -> usbip://other-console:3240/1-1"
        echo "           -> remote bus/dev 001/002"
        echo "Port 03: <Port in Use> at High Speed(480Mbps)"
        echo "       NXP Semiconductors : unknown product (1fc9:0143)"
        echo "       $FAKE_BUSID -> usbip://$(cat "$FAKE_DIR/attached"):3240/1-1"
        echo "           -> remote bus/dev 001/003"
    fi
    ;;
esac
EOF
printf '#!/bin/sh\nexec "$@"\n' >"$tmp/sudo"
chmod +x "$tmp/probe-rs" "$tmp/usbip" "$tmp/sudo"
: >"$tmp/fake.elf"

# attach waits for /sys/bus/usb/devices/<local bus id>: use one that exists.
busid=$(find /sys/bus/usb/devices/ -mindepth 1 -maxdepth 1 -name '[0-9]*' -printf '%f\n' 2>/dev/null | head -n 1 || true)
attach_env=(RUN_NO_ATTACH=1)
if [ -n "$busid" ]; then
    attach_env=(USBIP="$tmp/usbip" SUDO="$tmp/sudo" FAKE_BUSID="$busid")
fi

if command -v script >/dev/null; then
    rc=0
    env FAKE_DIR="$tmp" FAKE_REF="$ref" PROBE_RS="$tmp/probe-rs" RUN_ELF="$tmp/fake.elf" \
        RUN_READY_TIMEOUT=20 RUN_CMD_TIMEOUT=20 "${attach_env[@]}" \
        timeout 60 "$run" frdm-mcxa153 'std ;  list; bogus' >"$tmp/session.out" 2>"$tmp/session.err" || rc=$?
    {
        echo 'READY board=frdm-mcxa153 backend=micromath'
        echo 'INFO std scenarios=3'
        grep '^RUN' "$ref" | sed 's/cycles=- us=- stack=-/cycles=123 us=- stack=4567/'
        echo END
        echo 'SCENARIO name=line32 kind=line n=32 radius=-'
        echo END
        echo 'ERR unknown command: bogus'
        echo END
    } >"$tmp/session.want"
    if [ "$rc" = 0 ] && cmp -s "$tmp/session.out" "$tmp/session.want"; then
        pass "run: READY, three commands, lines up to each END"
    else
        fail "run: exit $rc or unexpected output"
        diff "$tmp/session.want" "$tmp/session.out" | sed 's/^/     | /' || true
        sed 's/^/     | /' "$tmp/session.err"
    fi
    if grep -q -- '^run --chip MCXA153 --preverify .*fake.elf$' "$tmp/probe-rs.args"; then
        pass "run: probe-rs run --chip MCXA153 --preverify <elf>"
    else
        fail "run: probe-rs arguments: $(cat "$tmp/probe-rs.args")"
    fi
    if [ -f "$tmp/probe-rs.stopped" ] && ! kill -0 "$(cat "$tmp/probe-rs.pid")" 2>/dev/null; then
        pass "run: probe-rs stopped"
    else
        fail "run: probe-rs still running or not stopped by SIGTERM"
        kill -KILL "$(cat "$tmp/probe-rs.pid")" 2>/dev/null || true
    fi
    if [ -n "$busid" ]; then
        if grep -qx 'attach attach -r frdm-mcxa153-console -b 1-1' "$tmp/usbip.log" &&
            grep -qx 'detach detach -p 3' "$tmp/usbip.log"; then
            pass "run: attached frdm-mcxa153-console and detached port 3"
        else
            fail "run: usbip calls: $(tr '\n' ';' <"$tmp/usbip.log")"
        fi
    else
        printf 'skip run: attach/detach (no /sys/bus/usb/devices here)\n'
    fi
    expect "check on the run output" 0 '^check frdm-mcxa153: 3 match, 0 bad' \
        "$run" check frdm-mcxa153 "$tmp/session.out" "$ref"

    # END n=<n>, OK/SCN/OPT answers and a legacy RUN line in one session.
    rc=0
    env FAKE_DIR="$tmp" FAKE_REF="$ref" PROBE_RS="$tmp/probe-rs" RUN_ELF="$tmp/fake.elf" \
        RUN_READY_TIMEOUT=20 RUN_CMD_TIMEOUT=20 RUN_NO_ATTACH=1 \
        timeout 60 "$run" frdm-mcxa153 'scn line32; opt reps=2; run kind=line; list' \
        >"$tmp/endn.out" 2>"$tmp/endn.err" || rc=$?
    {
        echo 'READY board=frdm-mcxa153 backend=micromath'
        echo 'OK scn line32'
        echo END
        echo 'OK opt reps=2'
        echo END
        echo 'RUN scn=line32 cycles=5 us=- stack=7'
        echo 'RUN board=frdm-mcxa153 name=line32 kind=line n=32 radius=- reps=1 ok=1 cycles=5 us=- stack=7 draw=00000001 fnv=- lit=-'
        echo 'END n=1'
        echo 'SCENARIO name=line32 kind=line n=32 radius=-'
        echo END
    } >"$tmp/endn.want"
    if [ "$rc" = 0 ] && cmp -s "$tmp/endn.out" "$tmp/endn.want"; then
        pass "run: END n=<n> ends a command; OK and legacy RUN lines are printed"
    else
        fail "run: END n= session (exit $rc)"
        diff "$tmp/endn.want" "$tmp/endn.out" | sed 's/^/     | /' || true
        sed 's/^/     | /' "$tmp/endn.err"
    fi

    # A PANIC line ends the session with a non-zero exit and is printed.
    rc=0
    env FAKE_DIR="$tmp" FAKE_REF="$ref" PROBE_RS="$tmp/probe-rs" RUN_ELF="$tmp/fake.elf" \
        RUN_READY_TIMEOUT=20 RUN_CMD_TIMEOUT=20 RUN_NO_ATTACH=1 \
        timeout 60 "$run" frdm-mcxa153 'boom; list' >"$tmp/panic.out" 2>"$tmp/panic.err" || rc=$?
    if [ "$rc" != 0 ] && grep -q '^PANIC at src/main.rs:1:1: boom$' "$tmp/panic.out" &&
        ! grep -q '^SCENARIO' "$tmp/panic.out"; then
        pass "run: PANIC line printed, session ends non-zero"
    else
        fail "run: PANIC (exit $rc)"
        sed 's/^/     | /' "$tmp/panic.out" "$tmp/panic.err"
    fi

    # NUL bytes from the board, with every awk.
    printf 'READY board=frdm-mcxa153 backend=micromath\nSCENARIO name=line32 kind=line n=32 radius=-\nEND\n' \
        >"$tmp/nul.want"
    for a in "${awks[@]}"; do
        printf '#!/bin/sh\nexec %s "$@"\n' "$a" >"$tmp/awkbin/awk"
        for where in end ready; do
            rc=0
            env PATH="$tmp/awkbin:$PATH" FAKE_DIR="$tmp" FAKE_NUL="$where" PROBE_RS="$tmp/probe-rs" \
                RUN_ELF="$tmp/fake.elf" RUN_READY_TIMEOUT=20 RUN_CMD_TIMEOUT=5 RUN_NO_ATTACH=1 \
                timeout 60 "$run" frdm-mcxa153 list >"$tmp/nul.out" 2>"$tmp/nul.err" || rc=$?
            if [ "$rc" = 0 ] && cmp -s "$tmp/nul.out" "$tmp/nul.want"; then
                pass "[$a] run: NUL in the $where line"
            else
                fail "[$a] run: NUL in the $where line (exit $rc)"
                cat -v "$tmp/nul.out" "$tmp/nul.err" | sed 's/^/     | /'
            fi
        done
    done

    # Sessions that go wrong. The fake board answers with the function `answer`
    # of the file $BAD_FW.
    bad=$tmp/bad
    mkdir -p "$bad/sys/bus/usb/devices/7-7"
    cat >"$bad/probe-rs" <<'EOF'
#!/usr/bin/env bash
[ "${1:-}" = --version ] && { echo "probe-rs 0.32.0 (fake)"; exit 0; }
echo "$$" >"$FAKE_DIR/pid"
cat "${@: -1}" >"$FAKE_DIR/flashed"
stty raw -echo
ready='READY board=frdm-mcxa153 backend=micromath\r\n'
. "$BAD_FW"
printf "$ready"
line=
while IFS= read -r -n1 -d '' c; do
    [[ $c == [$'\r\n'] ]] || { line+=$c; continue; }
    answer
    line=
done
EOF
    # State is a word in $FAKE_DIR/usb: attached or detached.
    cat >"$bad/usbip" <<'EOF'
#!/usr/bin/env bash
case $1 in
attach)
    if [ -n "${FAKE_SLOW_ATTACH:-}" ]; then trap '' INT; echo yes >"$FAKE_DIR/attaching"; sleep 1; fi
    echo attached >"$FAKE_DIR/usb" ;;
detach) [ -z "${FAKE_STUCK:-}" ] || exit 1; echo detached >"$FAKE_DIR/usb" ;;
port)
    [ "$(cat "$FAKE_DIR/usb")" != attached ] || printf 'Port 05: <Port in Use> at High Speed\n  7-7 -> usbip://frdm-mcxa153-console:3240/1-1\n' ;;
esac
EOF
    chmod +x "$bad/probe-rs" "$bad/usbip"
    echo given >"$bad/elf"
    badenv=(FAKE_DIR="$bad" BAD_FW="$bad/fw" PROBE_RS="$bad/probe-rs" ESPFLASH=false
        USBIP="$bad/usbip" SUDO="$tmp/sudo" RUN_SYSFS="$bad/sys" RUN_ELF="$bad/elf"
        RUN_READY_TIMEOUT=20 RUN_CMD_TIMEOUT=5)
    # bad_run <name> <exit code> <pattern> <out|err> <answer code> <commands> [VAR=value...]
    bad_run() {
        local name=$1 want=$2 pattern=$3 where=$4 rc=0
        printf 'answer() {\n%s\n}\n' "$5" >"$bad/fw"
        echo detached >"$bad/usb"
        env "${badenv[@]}" "${@:7}" timeout 30 "$run" frdm-mcxa153 "$6" >"$bad/out" 2>"$bad/err" || rc=$?
        if [ "$rc" = "$want" ] && grep -q -- "$pattern" "$bad/$where"; then
            pass "run: $name"
        else
            fail "run: $name (exit $rc, wanted $want and '$pattern')"
            sed 's/^/     | /' "$bad/out" "$bad/err"
        fi
    }
    # shellcheck disable=SC2016 # expanded by the fake board
    {
        bad_run "a restart between two commands" 2 'the firmware restarted: READY board=' err \
            'printf "OK %s\r\nEND\r\n" "$line"; [ "$line" != "opt sqrt on" ] || printf "$ready"' \
            'opt sqrt on; run 25'
        bad_run "run 25 arrives as run 2" 1 "BAD: 'run 25' was answered with 'END n=2'" err \
            'printf "END n=2\r\n"' 'run 25'
        bad_run "reps=20 arrives as reps=2" 1 "BAD: 'std reps=20' ran another number" err \
            'printf "RUN board=frdm-mcxa153 name=a reps=2 ok=1 \r\nEND\r\n"' 'std reps=20'
        bad_run "ERR draw failed" 1 "BAD: 'run 5': a draw failed" err \
            'printf "ERR draw failed\r\nEND\r\n"' 'run 5'
        bad_run "ok=0" 1 "BAD: 'std': a draw failed" err \
            'printf "RUN board=frdm-mcxa153 name=a reps=1 ok=0 cycles=1\r\nEND\r\n"' 'std'
        bad_run "a refused command is reported" 0 "warning: 'bogus' was refused: ERR unknown" err \
            'printf "ERR unknown command\r\nEND\r\n"' 'bogus'
        bad_run "END n=25 in two pieces" 0 '^END n=25$' out \
            'printf "END n=2"; sleep 1; printf "5\r\n"' 'run 25'
        bad_run "a failed detach is reported" 0 'NOT detached' err 'printf "END\r\n"' std FAKE_STUCK=1
    }

    # An old image in the crate directory while cargo builds somewhere else.
    # A copy of run.sh: the real crate directory stays as it is.
    old=$bad/tree/hardware/frdm-mcxa153/target/thumbv8m.main-none-eabi/release
    mkdir -p "$old"
    cp "$run" "$bad/tree/hardware/"
    echo old >"$old/frdm-mcxa153-measure"
    cat >"$bad/cargo" <<'EOF'
#!/usr/bin/env bash
out=${CARGO_TARGET_DIR:-target}/thumbv8m.main-none-eabi/release
mkdir -p "$out"
echo new >"$out/frdm-mcxa153-measure"
EOF
    chmod +x "$bad/cargo"
    run=$bad/tree/hardware/run.sh bad_run "CARGO_TARGET_DIR is set" 0 '^END$' out 'printf "END\r\n"' std \
        RUN_ELF= CARGO="$bad/cargo" CARGO_TARGET_DIR="$bad/elsewhere"
    if [ "$(cat "$bad/flashed")" = new ]; then
        pass "run: CARGO_TARGET_DIR: the new image is flashed"
    else
        fail "run: CARGO_TARGET_DIR: the $(cat "$bad/flashed") image was flashed"
    fi

    # Ctrl-C, to the process group as a terminal sends it.
    # ctrl_c <name> <file to wait for> <seconds more> [VAR=value...]
    ctrl_c() {
        local name=$1 file=$2 more=$3 pid
        echo detached >"$bad/usb"
        : >"$bad/pid"
        set -m
        env --default-signal=INT "${badenv[@]}" "${@:4}" "$run" frdm-mcxa153 std >"$bad/out" 2>"$bad/err" &
        pid=$!
        set +m
        for _ in $(seq 100); do [ -s "$file" ] && break; sleep 0.1; done
        sleep "$more"
        kill -INT -- "-$pid" 2>/dev/null || true
        wait "$pid" 2>/dev/null || true
        if [ -s "$file" ] && [ "$(cat "$bad/usb")" = detached ] &&
            ! { [ -s "$bad/pid" ] && kill -0 "$(cat "$bad/pid")" 2>/dev/null; }; then
            pass "run: Ctrl-C $name: detached, no tool left"
        else
            fail "run: Ctrl-C $name: still attached or probe-rs left"
            sed 's/^/     | /' "$bad/err"
            [ ! -s "$bad/pid" ] || kill -KILL "$(cat "$bad/pid")" 2>/dev/null || true
        fi
    }
    if env --default-signal=INT true 2>/dev/null; then
        ctrl_c "during the attach" "$bad/attaching" 0.3 FAKE_SLOW_ATTACH=1
        # After the last END, while probe-rs takes two seconds to stop.
        cat >"$bad/fw" <<'EOF'
trap 'sleep 2; exit 0' TERM
answer() { printf 'END\r\n'; echo yes >"$FAKE_DIR/answered"; }
EOF
        ctrl_c "during the cleanup" "$bad/answered" 1
    else
        printf 'skip run: Ctrl-C (env has no --default-signal)\n'
    fi

    # A session that never says READY times out and is cleaned up.
    cat >"$tmp/mute" <<'EOF'
#!/usr/bin/env bash
[ "${1:-}" = --version ] && exit 0
echo $$ >"$FAKE_DIR/mute.pid"
exec sleep 600
EOF
    chmod +x "$tmp/mute"
    rc=0
    env FAKE_DIR="$tmp" PROBE_RS="$tmp/mute" RUN_ELF="$tmp/fake.elf" RUN_NO_ATTACH=1 \
        RUN_READY_TIMEOUT=2 timeout 30 "$run" frdm-mcxa153 std >/dev/null 2>"$tmp/mute.err" || rc=$?
    if [ "$rc" = 2 ] && grep -q 'no READY within 2s' "$tmp/mute.err" &&
        ! kill -0 "$(cat "$tmp/mute.pid")" 2>/dev/null; then
        pass "run: READY timeout stops the session"
    else
        fail "run: READY timeout (exit $rc)"
        sed 's/^/     | /' "$tmp/mute.err"
        kill -KILL "$(cat "$tmp/mute.pid" 2>/dev/null)" 2>/dev/null || true
    fi
else
    printf 'skip run mode (no util-linux script)\n'
fi

# ------------------------------------------------- rules not covered above
# clean(): a keyword counts only as a whole word.
got=$(printf 'READYX\nENDED\nERRATA x\nRUNNING y\nINFOS\nSCENARIOS\nEND\n' | bash -c '. "$1"; clean' _ "$tmp/clean.sh")
if [ "$got" = END ]; then
    pass "clean() keeps whole keywords only"
else
    fail "clean() keeps whole keywords only"
    printf '%s\n' "$got" | sed 's/^/     | /'
fi

# The default timeouts are the ones --help names.
for d in RUN_READY_TIMEOUT:900 RUN_CMD_TIMEOUT:300 RUN_BOOT_WAIT:15; do
    v=${d%:*}
    if grep -qxF "$v=\${$v:-${d#*:}}" "$run"; then
        pass "default $v=${d#*:}"
    else
        fail "default $v is not ${d#*:}"
    fi
done

# check mode: every compared field, one at a time.
for f in kind n radius fnv lit; do
    sed "/name=pie5 /s/ $f=[^ ]*/ $f=zz/" "$log" >"$tmp/field.log"
    expect "check: $f= differs" 1 "^DIFF pie5 $f=zz/" "$run" check frdm-mcxa153 "$tmp/field.log" "$ref"
done
sed '/name=pie5 /s/ fnv=[^ ]*//' "$log" >"$tmp/nofield.log"
expect "check: a field is absent from the log line" 1 '^DIFF pie5 fnv=\(none\)/deadbeef$' \
    "$run" check frdm-mcxa153 "$tmp/nofield.log" "$ref"
sed '/name=pie5 /s/ fnv=[^ ]*/ fnv=-/' "$log" >"$tmp/dash.log"
expect "check: '-' does not match a value" 1 '^DIFF pie5 fnv=-/deadbeef$' \
    "$run" check frdm-mcxa153 "$tmp/dash.log" "$ref"
cat "$log" "$log" >"$tmp/twice.log"
expect "check: a repeated run is compared again" 0 '^check frdm-mcxa153: 6 match, 0 bad' \
    "$run" check frdm-mcxa153 "$tmp/twice.log" "$ref"
echo 'INFO nothing measured' >"$tmp/empty.ref"
expect "check: a reference without RUN line" 1 '^ERROR the reference has no RUN line' \
    "$run" check frdm-mcxa153 "$log" "$tmp/empty.ref"
sed 's/board=frdm-mcxa153/board=m5stack-core-basic/' "$log" >"$tmp/foreign.log"
expect "check: a log of another board is refused" 1 '^ERROR pie5 board=m5stack-core-basic ' \
    "$run" check frdm-mcxa153 "$tmp/foreign.log" "$ref"

# Usage errors exit 2 (1 means "the check failed").
expect "check: no log argument" 2 '' "$run" check frdm-mcxa153
expect "check: one argument too many" 2 '' "$run" check frdm-mcxa153 "$log" "$ref" extra
expect "check: unreadable reference" 2 '' "$run" check frdm-mcxa153 "$log" "$tmp/none.ref"
expect "unknown board in run mode" 2 '' "$run" frdm-mcx153 std

# A reference cargo that fails after printing is not trusted.
# shellcheck disable=SC2016 # expanded by the fake, not here
printf '#!/bin/sh\ncat "$FAKE_REF"\nexit 101\n' >"$tmp/cargo-fails"
chmod +x "$tmp/cargo-fails"
expect "check: the reference cargo fails" 2 '' \
    env FAKE_REF="$ref" CARGO="$tmp/cargo-fails" "$run" check frdm-mcxa153 "$log"

if command -v script >/dev/null; then
    # A second fake probe-rs. FW_BOOT: the boot output (one write).
    # FW_MODE: gone (exits before READY), die (exits on the first command),
    # hang (never answers). FW_REPLY: the answer to a command (one write).
    cat >"$tmp/fw" <<'EOF'
#!/usr/bin/env bash
[ "${1:-}" = --version ] && { echo "probe-rs 0.32.0 (fake)"; exit 0; }
echo "$$" >"$FAKE_DIR/fw.pid"
[ "${FW_MODE:-}" = gone ] && exit 1
stty raw -echo
printf '%b' "${FW_BOOT:-READY board=frdm-mcxa153 backend=micromath\n}"
# dead: exits right after the boot output.
[ "${FW_MODE:-}" = dead ] && exit 1
line=
while IFS= read -r -n1 -d '' c; do
    case $c in
    $'\r' | $'\n') ;;
    *) line+=$c && continue ;;
    esac
    echo "$line" >>"$FAKE_DIR/fw.got"
    line=
    case ${FW_MODE:-} in
    die) exit 1 ;;
    hang) ;;
    stop) printf '%b' "$FW_REPLY" && sleep 1 && printf '%b' "$FW_TRACE" && exit 1 ;;
    *) printf '%b' "${FW_REPLY:-SCENARIO name=line32\nEND\n}" ;;
    esac
done
while :; do sleep 1; done
EOF
    chmod +x "$tmp/fw"
    fwenv=(FAKE_DIR="$tmp" PROBE_RS="$tmp/fw" RUN_ELF="$tmp/fake.elf" RUN_NO_ATTACH=1
        RUN_READY_TIMEOUT=10 RUN_CMD_TIMEOUT=10)
    # fwrun <name> <wanted exit> <wanted stdout> <wanted stderr pattern or ''> <command> <VAR=value...>
    fwrun() {
        local name=$1 want=$2 out=$3 err=$4 cmd=$5 rc=0
        shift 5
        rm -f "$tmp/fw.pid" "$tmp/fw.got"
        env "${fwenv[@]}" "$@" timeout 60 "$run" frdm-mcxa153 "$cmd" >"$tmp/fw.out" 2>"$tmp/fw.err" || rc=$?
        if [ "$rc" = "$want" ] && [ "$(cat "$tmp/fw.out")" = "$(printf '%b' "$out")" ] &&
            { [ -z "$err" ] || grep -q -- "$err" "$tmp/fw.err"; }; then
            pass "$name"
        else
            fail "$name (exit $rc)"
            sed 's/^/     | /' "$tmp/fw.out" "$tmp/fw.err"
        fi
    }
    ready='READY board=frdm-mcxa153 backend=micromath'
    reply='SCENARIO name=line32\nEND'
    fwrun "run: a fault of an earlier boot does not fail the latest one" 0 "$ready\n$reply" '' list \
        FW_BOOT="PANIC at old boot\n$ready\n"
    fwrun "run: two boots back to back, only the latest is shown" 0 \
        "$ready\nREADY frdm-mcxa153\n$reply" '' list \
        FW_BOOT="READY board=frdm-mcxa153 backend=earlier\nREADY frdm-mcxa153\n$ready\nREADY frdm-mcxa153\n"
    fwrun "run: no backend line from an earlier boot" 0 "READY frdm-mcxa153\n$reply" '' list \
        FW_BOOT="READY board=frdm-mcxa153 backend=earlier\nRUN scn=line\nREADY frdm-mcxa153\n"
    fwrun "run: the session ends before END" 2 "$ready" 'the session ended before END' list FW_MODE=die
    fwrun "run: the session ends before READY" 2 '' 'the session ended before READY' list FW_MODE=gone
    fwrun "run: a command of only ';' is refused" 2 '' 'no command' ';'
    # A fault behind END, in the same write, fails the run like one before it.
    for fault in 'HARDFAULT pc=1' 'PANIC at src/main.rs:1:1: late'; do
        for cmds in list 'list; list'; do
            fwrun "run: ${fault%% *} after END, commands '$cmds'" 2 "$ready\n$reply\n$fault" "$fault" "$cmds" \
                FW_REPLY="$reply\n$fault\n"
            if [ "$(cat "$tmp/fw.got")" != list ]; then
                fail "run: ${fault%% *} after END: a command was sent after the fault"
            fi
        done
    done
    # A firmware that panics between READY and the first command answers
    # nothing: the panic is reported at once, not after RUN_CMD_TIMEOUT.
    early='PANIC at src/main.rs:1:1: early'
    SECONDS=0
    fwrun "run: a panic before the first command" 2 "$ready\n$early" "the firmware panicked: $early" list \
        FW_MODE=hang FW_BOOT="$ready\n$early\n" RUN_CMD_TIMEOUT=40
    if [ "$SECONDS" -lt 20 ] && [ ! -e "$tmp/fw.got" ]; then
        pass "run: a panic before the first command: stopped long before RUN_CMD_TIMEOUT, nothing sent"
    else
        fail "run: a panic before the first command: took ${SECONDS}s or a command was sent"
    fi
    # probe-rs 0.32.0 catches a hard fault or a reset itself, and notices a
    # lockup: it prints this, not the firmware's HARDFAULT line, and exits.
    caught='Firmware exited unexpectedly: Exception'
    locked='Error: Run loop exited due to a locked up core'
    trace='Core 0\n    Frame 0: HardFault @ 0x00000400\nError: Exception\n'
    stopped() {
        local name=$1
        shift
        fwrun "$name" 2 "$@" FW_TRACE="$trace"
    }
    traced() {
        if grep -q 'Frame 0: HardFault @ 0x00000400' "$tmp/fw.err"; then
            pass "$1: the whole stack trace is shown"
        else
            fail "$1: no stack trace"
        fi
    }
    stopped "run: a fault caught by probe-rs before END" "$ready\nINFO working\n$caught" \
        "probe-rs halted the firmware (hard fault, reset or breakpoint): $caught" list \
        FW_MODE=stop FW_REPLY="INFO working\n$caught\n"
    traced "run: caught before END"
    stopped "run: a fault caught by probe-rs after the last END" "$ready\n$reply\n$caught" \
        "probe-rs halted the firmware" list FW_MODE=stop FW_REPLY="$reply\n$caught\n"
    traced "run: caught after END"
    # The log that run mode just wrote does not pass check either.
    cp "$tmp/fw.out" "$tmp/caught.log"
    expect "check: the log of a run with a fault caught by probe-rs" 1 \
        "^ERROR probe-rs stopped the firmware: $caught\$" \
        "$run" check frdm-mcxa153 "$tmp/caught.log" "$ref"
    stopped "run: a locked up core" "$ready\n$locked" "the core locked up" list \
        FW_MODE=stop FW_REPLY="$locked\n"
    stopped "run: a fault caught by probe-rs before READY" "$caught" \
        "probe-rs halted the firmware" list FW_MODE=dead FW_BOOT="Terminal> $caught\n$trace"

    # The FRDM's switch protocol answers help with a line of its own.
    usage_line='help|list|scn <name>|opt <name> <off|on>|run <1..1000>'
    fwrun "run: the switch protocol's help line is printed" 0 \
        "$ready\n$usage_line\nINFO commands\nEND" '' help \
        FW_REPLY="Terminal> help\nTerminal> $usage_line\nINFO commands\nEND\n"

    # A fault that shows up only when the session is told to stop.
    cat >"$tmp/late-script" <<'EOF'
#!/usr/bin/env bash
trap 'printf "HARDFAULT pc=2\n"; exit 0' TERM
printf 'READY board=frdm-mcxa153 backend=micromath\n'
IFS= read -r -d $'\r' line
printf 'END\n'
while :; do sleep 0.1; done
EOF
    chmod +x "$tmp/late-script"
    rc=0
    env "${fwenv[@]}" SCRIPT="$tmp/late-script" timeout 30 "$run" frdm-mcxa153 list \
        >"$tmp/late.out" 2>"$tmp/late.err" || rc=$?
    if [ "$rc" = 2 ] && [ "$(cat "$tmp/late.out")" = "$(printf '%b' "$ready\nEND\nHARDFAULT pc=2")" ]; then
        pass "run: a fault during the shutdown is reported"
    else
        fail "run: a fault during the shutdown (exit $rc)"
        sed 's/^/     | /' "$tmp/late.out" "$tmp/late.err"
    fi
    # A session that ignores SIGTERM is killed. util-linux script would end
    # its child by itself, so the fake stands in for script here.
    cat >"$tmp/stuck-script" <<'EOF'
#!/usr/bin/env bash
trap '' TERM
echo "$$" >"$FAKE_DIR/stuck.pid"
printf 'READY board=frdm-mcxa153 backend=micromath\n'
IFS= read -r -d $'\r' line
printf 'END\n'
while :; do sleep 1; done
EOF
    chmod +x "$tmp/stuck-script"
    rc=0
    env "${fwenv[@]}" SCRIPT="$tmp/stuck-script" timeout 30 "$run" frdm-mcxa153 list \
        >"$tmp/stuck.out" 2>"$tmp/stuck.err" || rc=$?
    if [ "$rc" = 0 ] && grep -q 'probe-rs did not stop, killing it' "$tmp/stuck.err" &&
        ! kill -0 "$(cat "$tmp/stuck.pid")" 2>/dev/null; then
        pass "run: a session ignoring SIGTERM is killed"
    else
        fail "run: a session ignoring SIGTERM (exit $rc)"
        sed 's/^/     | /' "$tmp/stuck.err"
        kill -KILL "$(cat "$tmp/stuck.pid")" 2>/dev/null || true
    fi

    # Ctrl-C. A background job ignores SIGINT unless env restores it
    # (GNU coreutils 8.31 or later).
    if env --default-signal=INT true 2>/dev/null; then
        rm -f "$tmp/fw.got"
        env --default-signal=INT "${fwenv[@]}" FW_MODE=hang "$run" frdm-mcxa153 list >/dev/null 2>&1 &
        pid=$!
        for _ in $(seq 100); do [ -s "$tmp/fw.got" ] && break; sleep 0.2; done
        kill -INT "$pid" 2>/dev/null || true
        rc=0
        wait "$pid" || rc=$?
        if [ "$rc" = 130 ]; then pass "run: Ctrl-C exits 130"; else fail "run: Ctrl-C exits $rc, wanted 130"; fi
    else
        printf 'skip run: Ctrl-C (env has no --default-signal)\n'
    fi

    # Core Basic without a banner: the command is sent anyway.
    mkdir -p "$tmp/cbbin"
    cat >"$tmp/cbbin/espflash" <<'EOF'
#!/usr/bin/env bash
(sleep 3; printf 'END\r\n') >"$RUN_PORT" 2>/dev/null </dev/null &
EOF
    printf '#!/bin/sh\nexit 0\n' >"$tmp/cbbin/stty"
    chmod +x "$tmp/cbbin/espflash" "$tmp/cbbin/stty"
    mkfifo "$tmp/cb.port"
    expect "run: Core Basic without READY sends anyway" 0 '^END$' \
        env PATH="$tmp/cbbin:$PATH" ESPFLASH=espflash RUN_PORT="$tmp/cb.port" RUN_ELF="$tmp/fake.elf" \
        RUN_NO_ATTACH=1 RUN_BOOT_WAIT=1 RUN_CMD_TIMEOUT=10 timeout 30 "$run" m5stack-core-basic list
fi

if [ "$fails" = 0 ]; then
    echo "run-selftest: all passed"
else
    echo "run-selftest: $fails failed"
    exit 1
fi
