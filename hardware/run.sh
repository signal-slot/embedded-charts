#!/usr/bin/env bash
# Host runner for the real-board measurement crates under hardware/.
#
#   hardware/run.sh <board> <command> [; <command>...]
#   hardware/run.sh check <board> <logfile> [<reference-file>]
#   hardware/run.sh --help
#
# Run hardware/run.sh --help for the details.
set -euo pipefail

prog=run.sh
here=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
repo=$(cd "$here/.." && pwd)

# Tools, overridable (the self-test uses fakes).
CARGO=${CARGO:-cargo}
PROBE_RS=${PROBE_RS:-probe-rs}
ESPFLASH=${ESPFLASH:-espflash}
USBIP=${USBIP:-usbip}
SUDO=${SUDO:-sudo}
SCRIPT=${SCRIPT:-script}

# Timeouts in seconds.
RUN_READY_TIMEOUT=${RUN_READY_TIMEOUT:-900}
RUN_CMD_TIMEOUT=${RUN_CMD_TIMEOUT:-300}
RUN_BOOT_WAIT=${RUN_BOOT_WAIT:-15}
RUN_BUSID=${RUN_BUSID:-1-1}
RUN_SYSFS=${RUN_SYSFS:-/sys}

usage() {
    cat <<'EOF'
Usage:
  hardware/run.sh <board> <command> [; <command>...]
  hardware/run.sh check <board> <logfile> [<reference-file>]
  hardware/run.sh --help

Boards (board name -> USB/IP adapter, crate, chip):
  frdm-mcxa153        frdm-mcxa153-console        hardware/frdm-mcxa153        MCXA153 (probe-rs, RTT)
  m5stack-core-basic  m5stack-core-basic-console  hardware/m5stack-core-basic  ESP32 (espflash, UART0 115200 8N1)

Run mode (<board> <command...>):
  1. Attaches the board's adapter: sudo usbip attach -r <adapter> -b 1-1
     (skipped when the adapter's device is already attached; then it is also
     left attached at the end).
  2. Builds the release image (cargo build --release in the crate directory).
  3. Flashes only what changed and starts the firmware:
       frdm-mcxa153:       probe-rs run --chip MCXA153 --preverify <elf>
                           (needs probe-rs-tools >= 0.32.0; it runs under a
                           pseudo-terminal made by util-linux `script`, because
                           probe-rs only sends input to RTT down channel 0 from
                           its interactive prompt)
       m5stack-core-basic: espflash flash --chip esp32 --port <tty> <elf>
                           (espflash skips unchanged regions); the serial port
                           is then opened raw at 115200.
  4. Waits for the boot banner "READY board=<b> backend=<x>".
  5. Sends each command (commands separated by ';' run one after the other in
     the same session) and prints the READY lines of the latest boot (the
     MCXA153 has two) and the protocol lines
     (SCENARIO, RUN, INFO, ERR, OK, SCN, OPT) up to and including each end marker
     ("END" or "END n=<n>") on stdout. A line starting with PANIC or HARDFAULT
     is printed and ends the session with a non-zero exit.
  6. Stops probe-rs (it never exits on its own) or closes the serial port, and
     detaches the adapter (sudo usbip detach -p <port>). This also happens on
     errors and Ctrl-C.
  A run that failed, a wrong number of runs (run <n>, reps=<n>) or a restart of
  the firmware between or during the commands gives a message and a non-zero exit.
  Progress and errors go to stderr, so `run.sh <board> std > board.log` keeps
  only the protocol lines.
  probe-rs halts the MCXA153 itself on a hard fault or a core reset, so the
  firmware's HARDFAULT line is not printed; it also notices a locked up core.
  It then exits, and so does this script (exit 2), showing probe-rs's message
  and stack trace.

Firmware commands (one line each):
  list
  std [reps=<n>]
  run kind=<line|bar|pie> [n=<n>] [radius=<r>] [reps=<n>]
  help                 (the FRDM adds a "help|..." line for its switch commands)

Check mode (check <board> <logfile> [<reference-file>]):
  Compares every RUN line of <logfile> that carries the chart-bench fields
  (RUN board=...) with the reference line of the same
  name, on the fields name kind n radius ok draw fnv lit. The reference comes
  from <reference-file> or, without it, from
    cargo run -q --manifest-path hardware/chart-bench/Cargo.toml \
        [[--no-default-features] --features $RUN_FEATURES] \
        --example reference -- <board>
  Without a reference file, RUN_FEATURES may name math backends only
  (floating-point, libm-math, fixed-point, cordic-math, integer-math); any
  other name is a usage error. --no-default-features is added when it names a
  backend but not floating-point, which would otherwise win.
  Prints "MATCH <name>", "DIFF <name> <field>=<board>/<ref>...",
  "MISSING <name>" (a reference line absent from the log) or "NOREF <name>" (a
  log line without a reference line), then a summary. Exits 0 when all lines
  match, 1 on any DIFF, MISSING or NOREF (or no RUN line at all), 2 on usage
  errors. Legacy RUN lines (no board= field) are not compared.
  An "ERROR" line and exit 1 also follow from a run that failed or was cut off,
  wherever it is in the log and even if it was repeated later:
    - a PANIC or HARDFAULT line
    - a message of probe-rs that it stopped the firmware ("Firmware exited
      unexpectedly: ..." or "... locked up core")
    - "ERR draw failed", or any ERR line between a RUN line and its END
    - RUN lines without their END (or END n=<n>)
    - a READY or RUN line that names another board
    - a RUN line whose cycles=, us= or stack= is not a plain number from 1 to
      4294967295 (or "-")
  and from a reference that has no RUN line, is cut off (no END) or holds
  measured times (then it is a board log, not the host reference).
  Any other ERR line answers a command that the firmware refused before it ran
  anything. It is printed as "WARN refused command: ..." and does not change
  the exit status; send the corrected command. "WARN backend=<log> (reference
  <ref>)" says that a READY line of the log names another math backend than
  the reference; that does not change the exit status either. Nor do the WARN
  lines for a log without a "READY board=" line and for one with several boots.
  Needs no board; only bash, coreutils and awk (and cargo without a reference
  file).

Environment:
  RUN_READY_TIMEOUT  seconds from the start of flashing until READY (900; a full
                     flash of the MCXA153 over USB/IP takes about 4 minutes)
  RUN_CMD_TIMEOUT    seconds per command until END (300)
  RUN_BOOT_WAIT      m5stack-core-basic: seconds to wait for READY after the
                     port opened before sending anyway (15)
  RUN_FEATURES       cargo features for the firmware build (the math backend is
                     a build-time choice) and for the reference of check, which
                     knows the math backends only (see Check mode). The firmware
                     build keeps the crate's default features
  RUN_FW_FEATURES    cargo features for the firmware build only, appended to
                     RUN_FEATURES there and never passed to the reference
                     (features chart-bench does not know), e.g.
                     RUN_FW_FEATURES=shield hardware/run.sh frdm-mcxa153 'scn line; run 1'
  RUN_ADAPTER        adapter host instead of the board's default
  RUN_BUSID          bus id exported by the adapter (1-1)
  RUN_PORT           m5stack-core-basic: serial device instead of the one the
                     attach created
  RUN_NO_ATTACH=1    do not attach or detach (the probe or port is local)
  RUN_KEEP_ATTACHED=1  leave the adapter attached at the end
  RUN_ELF            use this image instead of building one
  RUN_RAWLOG         also keep the raw probe-rs/serial output in this file
  RUN_SYSFS          TEST ONLY: sysfs root instead of /sys (a fake tree for the mock test)
  CARGO PROBE_RS ESPFLASH USBIP SUDO SCRIPT  commands to use

Examples:
  hardware/run.sh frdm-mcxa153 std > mcxa.log
  hardware/run.sh check frdm-mcxa153 mcxa.log
  hardware/run.sh frdm-mcxa153 'list; run kind=pie n=5 radius=30 reps=3'
  hardware/run.sh m5stack-core-basic std reps=2
EOF
}

say() { printf '%s: %s\n' "$prog" "$*" >&2; }
die() { say "$*"; exit 2; }

# Board table: sets adapter, crate, triple, bin, chip.
board_info() {
    case $1 in
    frdm-mcxa153)
        adapter=frdm-mcxa153-console
        crate=$here/frdm-mcxa153
        triple=thumbv8m.main-none-eabi
        bin=frdm-mcxa153-measure
        chip=MCXA153
        ;;
    m5stack-core-basic)
        adapter=m5stack-core-basic-console
        crate=$here/m5stack-core-basic
        triple=xtensa-esp32-none-elf
        bin=m5stack-core-basic-demo
        chip=esp32
        ;;
    *)
        die "unknown board '$1' (frdm-mcxa153 or m5stack-core-basic)"
        ;;
    esac
    adapter=${RUN_ADAPTER:-$adapter}
}

# Reads raw output (probe-rs under a pseudo-terminal, or a serial port) and
# prints only the protocol lines: escape sequences and carriage returns are
# dropped, and every piece of a line that starts with a protocol keyword
# (possibly after a prompt "name> " or a timestamp) becomes its own line.
# NUL bytes (a serial line can deliver them) are removed first: the awks
# disagree on them. LC_ALL=C: other bytes pass through unchanged.
clean() {
    LC_ALL=C tr -d '\000' | LC_ALL=C awk '
    {
        gsub(/\033\[[0-9;?]*[A-Za-z@~]/, "")
        gsub(/\033\][^\007]*\007/, "")
        gsub(/\033[()][A-Za-z0-9]/, "")
        gsub(/\033[=>78]/, "")
        # A fault can cut off the line being printed: give its word a piece of its own.
        gsub(/PANIC|HARDFAULT/, "\r&")
        n = split($0, part, "\r")
        for (i = 1; i <= n; i++) {
            s = part[i]
            if (match(s, /(^|[ >])(READY|SCENARIO|RUN|INFO|ERR|END|PANIC|HARDFAULT)( |$)/) ||
                match(s, /(^|> )(OK|SCN|OPT)( |$)/) ||
                match(s, /(^|> )help\|/)) {
                s = substr(s, RSTART)
                sub(/^(> |[ >])/, "", s)
                sub(/[ \t]+$/, "", s)
                print s
            }
        }
    }'
}

# What probe-rs says when it stopped the firmware itself: on a hard fault or a
# core reset, and on a locked up core. Run and check mode both look for these.
probe_stop='Firmware exited unexpectedly: |Run loop exited due to a locked up core'

# ---------------------------------------------------------------- check mode

# Appends cargo's feature arguments for the reference of RUN_FEATURES to args.
# chart-bench has the math backends only; floating-point is its default and
# wins over the others, so another backend needs the defaults switched off.
reference_features() {
    local -a wanted=()
    local f float=0 other=0 list=
    IFS=', ' read -r -a wanted <<<"${RUN_FEATURES:-}"
    for f in ${wanted[@]+"${wanted[@]}"}; do
        case $f in
        '') continue ;;
        floating-point) float=1 ;;
        libm-math | fixed-point | cordic-math | integer-math) other=1 ;;
        *)
            die "RUN_FEATURES: '$f' is not a chart-bench feature, so check cannot build its reference (math backends only; put firmware features such as shield in RUN_FW_FEATURES)"
            ;;
        esac
        list=${list:+$list,}$f
    done
    [ -n "$list" ] || return 0
    if [ "$other" = 1 ] && [ "$float" = 0 ]; then
        args+=(--no-default-features)
    fi
    args+=(--features "$list")
}

check_mode() {
    if [ $# -lt 2 ] || [ $# -gt 3 ]; then
        die "usage: $prog check <board> <logfile> [<reference-file>]"
    fi
    local board=$1 log=$2 ref=${3:-}
    board_info "$board"
    [ -r "$log" ] || die "cannot read log '$log'"

    local tmp
    tmp=$(mktemp -d "${TMPDIR:-/tmp}/run-check.XXXXXX")
    # shellcheck disable=SC2064 # expand $tmp now
    trap "rm -rf '$tmp'" EXIT

    if [ -n "$ref" ]; then
        [ -r "$ref" ] || die "cannot read reference '$ref'"
        clean <"$ref" >"$tmp/ref"
    else
        local -a args=(run -q --manifest-path hardware/chart-bench/Cargo.toml)
        reference_features
        args+=(--example reference -- "$board")
        say "reference: cargo ${args[*]}"
        (cd "$repo" && "$CARGO" "${args[@]}") | clean >"$tmp/ref" ||
            die "the host reference failed"
    fi
    clean <"$log" >"$tmp/log"
    # clean() drops probe-rs's messages: look for them in the log itself,
    # wherever they are, without its colour codes.
    local stopped nstopped=0
    stopped=$(LC_ALL=C tr -d '\r\000' <"$log" | LC_ALL=C sed 's/\x1b\[[0-9;?]*[A-Za-z]//g' |
        LC_ALL=C grep -aoE "(Error: )?($probe_stop).*" || true)
    # With an empty reference, awk would take the log for the reference.
    if ! grep -q '^RUN ' "$tmp/ref"; then
        echo "ERROR the reference has no RUN line"
        exit 1
    fi
    if [ -n "$stopped" ]; then
        local message
        while IFS= read -r message; do
            echo "ERROR probe-rs stopped the firmware: $message"
            nstopped=$((nstopped + 1))
        done <<<"$stopped"
    fi

    LC_ALL=C awk -v board="$board" -v nstopped="$nstopped" '
    function parse(line, f,    i, n, kv, eq) {
        delete f
        n = split(line, kv, " ")
        for (i = 2; i <= n; i++) {
            eq = index(kv[i], "=")
            if (eq > 1) f[substr(kv[i], 1, eq - 1)] = substr(kv[i], eq + 1)
        }
    }
    function backend(line) {
        if (line !~ /^READY board=/ || !match(line, / backend=[^ ]+/)) return ""
        return substr(line, RSTART + 9, RLENGTH - 9)
    }
    function error(msg) { print "ERROR " msg; errors++ }
    # A RUN block is open from its first RUN line to its END.
    function unfinished() {
        if (open != "") error("no END after: " open)
        open = ""
    }
    # Whether this RUN line cannot follow the last one in the same block: std
    # prints each name once, run <n> one configuration with rising i=.
    function restarts(line, f,    cfg) {
        if ("board" in f) return !lastboard || (f["name"] in inblock)
        cfg = line
        sub(/ i=.*/, "", cfg)
        return lastboard || cfg != lastcfg || f["i"] + 0 <= lasti
    }
    BEGIN {
        errors = nstopped + 0
        nf = split("name kind n radius ok draw fnv lit", field, " ")
        nt = split("cycles us stack", timed, " ")
    }
    FNR == NR {
        if (backend($0) != "") refbackend = backend($0)
        if ($1 == "END") refend = 1
        if ($1 == "RUN") {
            refend = 0
            parse($0, r)
            if (r["cycles"] r["us"] ~ /[0-9]/) reftime = 1
            if (!("name" in r) || !("board" in r)) next
            nm = r["name"]
            if (!(nm in have)) { order[++nref] = nm; have[nm] = 1 }
            for (i = 1; i <= nf; i++)
                ref[nm, field[i]] = (field[i] in r) ? r[field[i]] : "(none)"
        }
        next
    }
    # The firmware prints these only before or after a block.
    $1 ~ /^(READY|OK|SCN|SCENARIO)$/ { unfinished() }
    backend($0) != "" && refbackend != "" && backend($0) != refbackend && !(backend($0) in warned) {
        printf "WARN backend=%s (reference %s)\n", backend($0), refbackend
        warned[backend($0)] = 1
    }
    /^READY board=/ {
        boots++
        if ($2 != "board=" board) error("the log is of another board: " $0)
    }
    $1 == "PANIC" || $1 == "HARDFAULT" { error("the firmware stopped: " $0); open = "" }
    $1 == "ERR" {
        if (open != "" || /^ERR draw failed/) error("failed run: " $0)
        else print "WARN refused command: " $0
    }
    $1 == "END" { open = "" }
    $1 == "RUN" {
        parse($0, b)
        if (open != "" && restarts($0, b)) unfinished()
        if (open == "") split("", inblock)
        open = $0
        lastboard = ("board" in b)
        if (lastboard) inblock[b["name"]] = 1
        lastcfg = $0
        sub(/ i=.*/, "", lastcfg)
        lasti = b["i"] + 0
        if (!("board" in b)) next   # legacy RUN line without chart-bench fields
        nm = (b["name"] != "") ? b["name"] : "(none)"
        nlog++
        if (b["board"] != board)
            error(nm " board=" b["board"] " (checking against " board ")")
        for (i = 1; i <= nt; i++) {
            v = b[timed[i]]
            if (v != "-" && (v !~ /^[0-9]+$/ || v + 0 < 1 || v + 0 > 4294967295))
                error(nm " has an impossible " timed[i] "=" v)
        }
        if (!(nm in have)) { print "NOREF " nm; bad++; next }
        seen[nm] = 1
        out = ""
        for (i = 1; i <= nf; i++) {
            v = (field[i] in b) ? b[field[i]] : "(none)"
            if (v != ref[nm, field[i]]) out = out " " field[i] "=" v "/" ref[nm, field[i]]
        }
        if (out == "") { print "MATCH " nm; good++ }
        else { print "DIFF " nm out; bad++ }
    }
    END {
        if (nref == 0) { print "ERROR the reference has no RUN line"; exit 1 }
        if (!refend) error("the reference is cut off: no END after its last RUN line")
        if (reftime) error("the reference holds measured times: it is a board log")
        for (i = 1; i <= nref; i++)
            if (!(order[i] in seen)) { print "MISSING " order[i]; bad++; missing++ }
        unfinished()
        if (nlog == 0) error("the log has no RUN line")
        else if (!boots) print "WARN no \"READY board=\" line: the log does not say which math backend ran"
        if (boots > 1) print "WARN the log has " boots " boots: right only if you started the firmware that often"
        # Callers compare the summary of a good log as a whole line: errors are
        # counted only when there are some.
        printf "check %s: %d match, %d bad (%d missing)%s\n", board, good, bad, missing,
            errors ? ", " errors " errors" : ""
        exit (bad > 0 || errors > 0) ? 1 : 0
    }' "$tmp/ref" "$tmp/log"
}

# ------------------------------------------------------------------ run mode

attached_here=0
usbip_port=
session_pid=
reader_pid=
work=
# The line of the last END seen, before the first one of the last READY; a fault
# below it belongs to the current boot.
last_end=
ready= # the READY lines of the latest boot, once seen

cleanup() {
    local rc=$?
    trap - EXIT
    # A second Ctrl-C must not stop the cleanup before the detach.
    trap '' INT TERM HUP
    stop_session
    stop_reader
    exec 3>&- 4>&-
    if [ -n "$work" ] && [ -n "${RUN_RAWLOG:-}" ] && [ -f "$work/raw" ]; then
        cp "$work/raw" "$RUN_RAWLOG" || true
    fi
    if [ "$attached_here" = 1 ] && [ "${RUN_KEEP_ATTACHED:-0}" != 1 ]; then
        detach || say "NOT detached: run '$SUDO $USBIP port' and '$SUDO $USBIP detach -p <port>'"
    fi
    [ -n "$work" ] && rm -rf "$work"
    exit "$rc"
}

# Stops `probe-rs run` (through `script`, which passes the signal on).
stop_session() {
    [ -n "$session_pid" ] || return 0
    local pid=$session_pid _
    session_pid=
    kill -TERM "$pid" 2>/dev/null || true
    for _ in $(seq 50); do
        kill -0 "$pid" 2>/dev/null || break
        sleep 0.1
    done
    if kill -0 "$pid" 2>/dev/null; then
        say "probe-rs did not stop, killing it"
        pkill -KILL -P "$pid" 2>/dev/null || true
        kill -KILL "$pid" 2>/dev/null || true
    fi
    wait "$pid" 2>/dev/null || true
}

# Stops the serial port reader.
stop_reader() {
    [ -n "$reader_pid" ] || return 0
    kill "$reader_pid" 2>/dev/null || true
    wait "$reader_pid" 2>/dev/null || true
    reader_pid=
}

# Prints "<vhci port> <local bus id>" of the adapter's device, if attached.
usbip_lookup() {
    local out
    out=$("$USBIP" port 2>/dev/null) || out=$("$SUDO" "$USBIP" port 2>/dev/null) || return 0
    awk -v a="usbip://$adapter:" -v b="/$RUN_BUSID" '
        /^Port [0-9]+:/ { p = $2; sub(/:$/, "", p); p += 0 }
        index($0, a) && substr($0, length($0) - length(b) + 1) == b { print p, $1; exit }
    ' <<<"$out"
}

attach() {
    local found _
    found=$(usbip_lookup)
    if [ -n "$found" ]; then
        usbip_port=${found%% *}
        busid=${found#* }
        say "$adapter already attached (port $usbip_port, bus $busid)"
        return
    fi
    say "attaching $adapter: $SUDO $USBIP attach -r $adapter -b $RUN_BUSID"
    # Before the attach: Ctrl-C during it must still detach what it attached.
    attached_here=1
    "$SUDO" "$USBIP" attach -r "$adapter" -b "$RUN_BUSID" || die "usbip attach failed"
    for _ in $(seq 100); do
        found=$(usbip_lookup)
        [ -n "$found" ] && [ -e "$RUN_SYSFS/bus/usb/devices/${found#* }" ] && break
        found=
        sleep 0.2
    done
    [ -n "$found" ] || die "the device of $adapter did not appear (see: usbip port)"
    usbip_port=${found%% *}
    busid=${found#* }
    say "attached on port $usbip_port, bus $busid"
}

detach() {
    if [ -z "$usbip_port" ]; then
        local found
        found=$(usbip_lookup)
        usbip_port=${found%% *}
    fi
    [ -n "$usbip_port" ] || return 0
    say "detaching: $SUDO $USBIP detach -p $usbip_port"
    "$SUDO" "$USBIP" detach -p "$usbip_port" >/dev/null
}

# The serial device the attach created.
find_tty() {
    if [ -n "${RUN_PORT:-}" ]; then
        tty=$RUN_PORT
        return
    fi
    [ -n "${busid:-}" ] || die "set RUN_PORT to the serial device of the board"
    local _ dev
    for _ in $(seq 100); do
        dev=$(find "$RUN_SYSFS/bus/usb/devices/$busid/" -maxdepth 3 \
            \( -name 'ttyUSB*' -o -name 'ttyACM*' \) 2>/dev/null | head -n 1)
        if [ -n "$dev" ] && [ -e "/dev/${dev##*/}" ]; then
            tty=/dev/${dev##*/}
            return
        fi
        sleep 0.2
    done
    die "no ttyUSB/ttyACM under $RUN_SYSFS/bus/usb/devices/$busid (set RUN_PORT)"
}

build() {
    if [ -n "${RUN_ELF:-}" ]; then
        elf=$RUN_ELF
        return
    fi
    local -a args=(build --release)
    local feats=${RUN_FEATURES:-}
    if [ -n "${RUN_FW_FEATURES:-}" ]; then
        feats=${feats:+$feats,}$RUN_FW_FEATURES
    fi
    [ -n "$feats" ] && args+=(--features "$feats")
    say "building: (cd ${crate#"$repo"/} && $CARGO ${args[*]})"
    # The crate's .cargo/config.toml (target, runner) applies only from inside it.
    # The target directory is set, so that the image below is the one just built
    # and not an old one, whatever CARGO_TARGET_DIR or cargo's configuration says.
    (cd "$crate" && CARGO_TARGET_DIR=$crate/target "$CARGO" "${args[@]}") || die "build failed"
    elf=$crate/target/$triple/release/$bin
    [ -f "$elf" ] || die "no image at $elf"
}

session_alive() {
    if [ -n "$session_pid" ]; then
        kill -0 "$session_pid" 2>/dev/null
    else
        kill -0 "$reader_pid" 2>/dev/null
    fi
}

show_raw_tail() {
    say "last output:"
    tail -n 20 "$work/raw" | LC_ALL=C tr -d '\r\000' | LC_ALL=C sed 's/\x1b\[[0-9;?]*[A-Za-z]//g' >&2 || true
}

# The line number of the first PANIC or HARDFAULT line after line $1, if any.
fault_line() {
    awk -v from="$1" 'NR > from && /^(PANIC|HARDFAULT)/ { print NR; exit }' "$work/clean"
}

# Dies with the fault on line $2, after printing the lines from line $1 up to it.
die_on_fault() {
    local from=$1 at=$2 line what="the firmware panicked"
    # The fault handler writes HARDFAULT in pieces: let the rest of it arrive.
    if sed -n "${at}p" "$work/clean" | grep -q '^HARDFAULT'; then
        what="the firmware hit a hard fault"
        sleep 1
        clean <"$work/raw" >"$work/clean"
    fi
    line=$(sed -n "${at}p" "$work/clean")
    sed -n "${from},${at}p" "$work/clean"
    die "$what: $line"
}

# probe-rs catches a hard fault or a core reset itself and notices a lockup: it
# says so, prints a stack trace and exits, and the firmware's HARDFAULT line is
# never printed. Dies if it did, after the protocol lines from line $1 on.
check_probe_stopped() {
    local from=$1 out line what _
    LC_ALL=C grep -qaE "$probe_stop" "$work/raw" || return 0
    # Let the stack trace finish.
    for _ in $(seq 600); do
        session_alive || break
        sleep 0.1
    done
    out=$(LC_ALL=C tr -d '\r\000' <"$work/raw" | LC_ALL=C sed 's/\x1b\[[0-9;?]*[A-Za-z]//g' |
        LC_ALL=C sed -nE "/$probe_stop/,\$p")
    line=$(LC_ALL=C grep -m 1 -oE "(Error: )?($probe_stop).*" <<<"$out")
    case $line in
    *'locked up'*) what="the core locked up" ;;
    *) what="probe-rs halted the firmware (hard fault, reset or breakpoint)" ;;
    esac
    clean <"$work/raw" >"$work/clean"
    sed -n "$from,\$p" "$work/clean"
    printf '%s\n' "$line"
    printf '%s\n' "$out" >&2
    die "$what: $line"
}

# Dies if a fault line followed the last END: no command waits for it any more.
check_after_end() {
    [ -n "$last_end" ] || return 0
    local fault
    clean <"$work/raw" >"$work/clean"
    fault=$(fault_line "$last_end")
    [ -z "$fault" ] || die_on_fault "$((last_end + 1))" "$fault"
    check_probe_stopped "$((last_end + 1))"
}

# Waits until the clean output has a READY line; returns 1 on timeout.
wait_ready() {
    local limit=$1 start=$SECONDS
    while :; do
        clean <"$work/raw" >"$work/clean"
        grep -q '^READY' "$work/clean" && return 0
        local fault
        fault=$(fault_line 0)
        [ -z "$fault" ] || die_on_fault "$fault" "$fault"
        session_alive || {
            check_probe_stopped 1
            show_raw_tail
            die "the session ended before READY"
        }
        [ $((SECONDS - start)) -lt "$limit" ] || return 1
        sleep 0.2
    done
}

# A board that resets when its port opens prints READY again: wait until no new
# READY line came for a moment.
settle_ready() {
    local count last=-1
    while :; do
        clean <"$work/raw" >"$work/clean"
        count=$(grep -c '^READY' "$work/clean" || true)
        [ "$count" = "$last" ] && break
        last=$count
        sleep 1
    done
}

send_line() {
    if [ "$board" = frdm-mcxa153 ]; then
        # The probe-rs prompt runs its terminal in raw mode: Enter is CR.
        printf '%s\r' "$1" >&3
    else
        printf '%s\n' "$1" >&4
    fi
}

# Whether the output stops inside an END line: "END n=25" can arrive in pieces.
end_arriving() {
    local last
    last=$(tail -c 64 "$work/raw" | LC_ALL=C tr '\r\000' '\n '; echo x)
    [[ ${last##*$'\n'} == *END* ]]
}

# Reports a bad answer; the session goes on, but the script exits 1.
bad_answers=0
bad_answer() {
    say "BAD: $*"
    bad_answers=$((bad_answers + 1))
}

# Judges the answer to command $1 (its lines on stdin).
judge_answer() {
    local cmd=$1 answer line want
    answer=$(cat)
    line=$(grep -m 1 '^ERR draw failed\|^RUN .* ok=0 ' <<<"$answer" || true)
    [ -z "$line" ] || bad_answer "'$cmd': a draw failed: $line"
    line=$(grep -m 1 '^ERR ' <<<"$answer" || true)
    case $line in
    '' | 'ERR draw failed'*) ;;
    *) say "warning: '$cmd' was refused: $line" ;;
    esac
    # A character lost on the way to the board can change the count.
    if [[ $cmd =~ ^run\ +([0-9]+)$ ]] && [ -z "$line" ]; then
        want=$((10#${BASH_REMATCH[1]}))
        line=$(tail -n 1 <<<"$answer")
        [ "$line" = "END n=$want" ] || bad_answer "'$cmd' was answered with '$line'"
    elif [[ $cmd =~ \ reps=([0-9]+)( |$) ]]; then
        want=$((10#${BASH_REMATCH[1]}))
        line=$(grep '^RUN board=' <<<"$answer" | grep -v -m 1 " reps=$want " || true)
        [ -z "$line" ] || bad_answer "'$cmd' ran another number of repetitions: $line"
    fi
}

# Dies if the firmware started again after clean line $1: its settings are lost.
# Only if this boot's READY was seen; else it may still have to come.
check_restart() {
    [ -n "$ready" ] || return 0
    local line
    line=$(awk -v from="$1" 'NR > from && /^READY board=/ { print; exit }' "$work/clean")
    [ -n "$line" ] || return 0
    sed -n "$(($1 + 1)),\$p" "$work/clean"
    die "the firmware restarted: $line"
}

# Sends one command and prints its lines up to and including END.
run_command() {
    local cmd=$1 before start end fault
    check_after_end
    before=$(wc -l <"$work/clean")
    say "> $cmd"
    send_line "$cmd"
    start=$SECONDS
    while :; do
        clean <"$work/raw" >"$work/clean"
        end=$(awk -v from="$before" 'NR > from && /^END( |$)/ { print NR; exit }' "$work/clean")
        fault=$(fault_line "$before")
        if [ -n "$fault" ] && { [ -z "$end" ] || [ "$fault" -lt "$end" ]; }; then
            die_on_fault "$((before + 1))" "$fault"
        fi
        check_restart "${last_end:-$before}"
        if [ -n "$end" ] && ! end_arriving; then
            clean <"$work/raw" >"$work/clean" # the rest may have come just now
            sed -n "$((before + 1)),${end}p" "$work/clean"
            judge_answer "$cmd" < <(sed -n "$((before + 1)),${end}p" "$work/clean")
            last_end=$end
            return 0
        fi
        if ! session_alive; then
            check_probe_stopped "$((before + 1))"
            sed -n "$((before + 1)),\$p" "$work/clean"
            show_raw_tail
            die "the session ended before END"
        fi
        if [ $((SECONDS - start)) -ge "$RUN_CMD_TIMEOUT" ]; then
            sed -n "$((before + 1)),\$p" "$work/clean"
            die "no END within ${RUN_CMD_TIMEOUT}s (RUN_CMD_TIMEOUT)"
        fi
        sleep 0.2
    done
}

start_mcxa() {
    local version
    version=$("$PROBE_RS" --version 2>/dev/null | awk '{ for (i = 1; i <= NF; i++) if ($i ~ /^[0-9]+\.[0-9]+/) { print $i; exit } }') || true
    case $version in
    0.[0-9].* | 0.[12][0-9].* | 0.3[01].*)
        say "warning: probe-rs $version cannot write RTT down channels; install probe-rs-tools >= 0.32.0"
        ;;
    esac
    command -v "$SCRIPT" >/dev/null || die "'$SCRIPT' (util-linux) is needed for the probe-rs prompt"

    mkfifo "$work/in"
    # Held open read-write: the pseudo-terminal never sees end of input.
    exec 3<>"$work/in"
    local cmd
    printf -v cmd '%q ' "$PROBE_RS" run --chip "$chip" --preverify --non-interactive --disable-progressbars \
        --no-timestamps --no-location "$elf"
    say "starting: probe-rs run --chip $chip --preverify $elf"
    say "(flashes only changed sectors; a full flash over USB/IP takes about 4 minutes)"
    # probe-rs sends input to the RTT down channel only from its prompt, which
    # needs a terminal on stdin and stdout: give it one with script(1). A wide
    # terminal keeps the prompt from wrapping lines.
    "$SCRIPT" -q -e -f -c "stty cols 4096 rows 50 -echo 2>/dev/null; exec $cmd" /dev/null \
        <&3 >"$work/raw" 2>&1 &
    session_pid=$!
    wait_ready "$RUN_READY_TIMEOUT" ||
        { show_raw_tail; die "no READY within ${RUN_READY_TIMEOUT}s (RUN_READY_TIMEOUT)"; }
    # The second READY line may follow a moment later. This also gives the
    # prompt for the down channel time to come up.
    settle_ready
}

start_corebasic() {
    find_tty
    say "flashing: $ESPFLASH flash --chip $chip --port $tty $elf (skips unchanged regions)"
    "$ESPFLASH" flash --chip "$chip" --port "$tty" "$elf" >&2 || die "espflash failed"
    # espflash resets the board at the end: open the port at once to see READY.
    exec 4<>"$tty"
    stty 115200 cs8 -cstopb -parenb -crtscts clocal raw -echo <&4 ||
        die "stty on $tty failed"
    cat <&4 >"$work/raw" &
    reader_pid=$!
    if ! wait_ready "$RUN_BOOT_WAIT"; then
        say "no READY within ${RUN_BOOT_WAIT}s (the board may have booted before the port opened); sending anyway"
        return
    fi
    settle_ready
}

run_mode() {
    board=$1
    shift
    [ $# -gt 0 ] || die "no command (try: $prog $board std)"
    board_info "$board"

    local -a cmds=()
    local all=$* part
    IFS=';' read -r -a parts <<<"$all"
    for part in "${parts[@]}"; do
        part=$(sed 's/^[[:space:]]*//; s/[[:space:]]*$//' <<<"$part")
        [ -n "$part" ] && cmds+=("$part")
    done
    [ ${#cmds[@]} -gt 0 ] || die "no command"

    work=$(mktemp -d "${TMPDIR:-/tmp}/run-board.XXXXXX")
    : >"$work/raw"
    : >"$work/clean"
    trap cleanup EXIT
    trap 'exit 130' INT
    trap 'exit 143' TERM

    build
    if [ "${RUN_NO_ATTACH:-0}" != 1 ]; then
        attach
    fi
    if [ "$board" = frdm-mcxa153 ]; then
        start_mcxa
    else
        start_corebasic
    fi

    # The latest boot: the last run of consecutive READY lines, from its last
    # board= line on (an earlier boot's lines are not printed).
    local named
    ready=$(awk '
        /^READY/ { if (!open || / board=/) n = 0; open = 1; line[++n] = $0; next }
        { open = 0 }
        END { for (i = 1; i <= n; i++) print line[i] }' "$work/clean")
    if [ -n "$ready" ]; then
        printf '%s\n' "$ready"
        # A fault after READY, before the first command, ends the session too.
        last_end=$(awk '/^READY/ { n = NR } END { print n }' "$work/clean")
        named=$(grep -m 1 ' board=' <<<"$ready" || head -n 1 <<<"$ready")
        case " $named " in
        *" board=$board "*) ;;
        *) say "warning: the firmware reports another board: $named" ;;
        esac
    fi
    local c
    for c in "${cmds[@]}"; do
        run_command "$c"
    done
    # A fault can follow the last END. Look while the session is up (the rest
    # of a HARDFAULT line can still arrive) and again after it has ended.
    check_after_end
    # Ctrl-C while the session ends must not leave probe-rs or the board attached.
    trap '' INT TERM HUP
    stop_session
    stop_reader
    check_after_end
    [ "$bad_answers" = 0 ] || exit 1
}

# ---------------------------------------------------------------------- main

case ${1:-} in
-h | --help | help)
    usage
    ;;
check)
    shift
    check_mode "$@"
    ;;
frdm-mcxa153 | m5stack-core-basic)
    run_mode "$@"
    ;;
'')
    usage >&2
    exit 2
    ;;
*)
    die "unknown board or mode '$1' (try --help)"
    ;;
esac
