#!/usr/bin/env bash
# Turns saved board logs of the hardware/MEASURING.md switch protocol into the
# section 4 tables and the keep/remove results of section 5.
#
#   hardware/measure-tables.sh <log> [<log>]
#   hardware/measure-tables.sh --help
#
# Exit codes (details: --help): 0 clean, 1 something is missing or refused,
# including a refused rerun of which an older block is used, 2 usage or log.
set -euo pipefail

prog=measure-tables.sh

usage() {
    cat <<'EOF'
Usage:
  hardware/measure-tables.sh <log> [<log>]
  hardware/measure-tables.sh --help

Reads one or two saved terminal logs of the switch protocol of
hardware/MEASURING.md and prints the section 4 tables and one result per
optimization under the section 5 rule. Needs no board; only bash, awk, tr and wc.

Input:
  FRDM-MCXA153:
    RUN scn=<s> sqrt=.. sin=.. cos=.. line=.. rect=.. i=<k> cycles=<n> stack=<bytes> fnv=<8 hex> lit=<n>
  M5Stack Core Basic:
    RUN scn=<s> platform=<v> renderer=<v> i=<k> us=<t> fnv=<8 hex>
  each block ended by "END n=<n>". The board is told by the fields of the RUN
  line, so the order of the logs does not matter and one log may hold both.
  Two logs of the same board are read one after the other. CR line ends,
  prompts, echoed commands, lines starting with '#', OK, SCN, OPT, INFO, READY
  and bare END lines and chart-bench lines (RUN board=...) are accepted and
  not measured. No checksum is compared with the host: use
  hardware/kernel-reference for the RUN scn= lines and
  "hardware/run.sh check <board> <log>" for the chart-bench lines.

Blocks:
  A block is the RUN lines of one "run <n>". i=0 (warm-up) is dropped; N is the
  number of kept runs. The median is the mean of the two middle values when N
  is even, spread is max - min. Stack is the largest value of the kept runs.
  A block is refused when it has an ERR line, when the firmware panics or hits
  a hard fault (a PANIC, HARDFAULT or probe-rs stop line) in it, when "END n=" is missing or does
  not match the number of RUN lines, when the checksum changes within it, when
  a RUN line is damaged (a time of 0 or above 4294967295, too) or the run
  numbers are not 0..n-1, when a kernel
  block (k_*) keeps fewer than 20 runs, or when the last READY line before it in
  the same log names another board. A RUN line is damaged, too, when it is
  not "RUN key=value ..." with single spaces (key a-z, value A-Z a-z 0-9 _ -).
  A block is also refused when its lit value changes between runs, warm-up
  included, or when it has more than 1000 RUN lines (the limit of "run <n>").
  When a configuration was run again,
  the last valid block is used, and the notes say when an earlier valid block
  had a different checksum. A configuration is the scenario with the switch
  that acts on it: the scenario's own opt (FRDM); platform for k_sqrt, k_sin
  and k_cos, platform with renderer=none, or renderer=tft (M5).

Warnings in the log notes:
  A time under half or over twice the median of its block (a number can lose a
  digit on the serial line) and a chart block with fewer than 4 kept runs do
  not change the exit code. READY lines of one board with different math
  backends give exit code 1.

Faults outside a block:
  A PANIC, HARDFAULT or probe-rs stop line ("Firmware exited unexpectedly: ...",
  "... locked up core") outside a block does not say which run it ended, so
  the exit code is 1, whatever follows. Start a new log after a reset.

Failed chart runs:
  A chart run (line, bar, pie) whose draw fails prints "ERR draw failed" and no
  RUN line. When a rerun prints only that, the scenario is taken from the last
  "OK scn=" reply of the same log since the last READY line. Its earlier row is
  then no longer valid and the scenario is refused, until a later valid block
  replaces it. Without such a reply a warning says that an earlier line, bar or
  pie row may be out of date.

Rule (MEASURING.md section 5):
  gain = (reference median - optimized median) / reference median. An
  optimization is removed if the gain is under 5 % or the difference of the
  medians is not larger than the spread of either side; otherwise it is kept.
  Chart scenarios (line, bar, pie; "run 5") are baselines and never judged.
  References: "off" on the FRDM, platform=math renderer=none on the M5.
  renderer=tft is compared with renderer=none at platform=math (embedded-
  graphics primitives): TFTRenderer is a wrapper over those same primitives,
  so this isolates the renderer, and it is the M5 reference of section 5
  rule 1. (A renderer=tft RUN line itself has platform=-.)

Checksums (how this script reads sections 2 and 5):
  k_sqrt, k_sin, k_cos hash result bits, which differ legitimately: a note
  says that correctness is not decided by the log. k_sin/k_cos output that is
  wrong is not to be kept for speed.
  k_line, k_rect: section 2 requires an exact fnv for fill_rect and draw_line
  of GenericPlatform and CortexM4Platform and allows up to 1 px for "the other
  kernels"; section 5 says the same as "exact fnv for Generic and CortexM4 ...
  up to 1 px otherwise", and section 5 rule 1 requires renderer=tft to equal
  renderer=none. So a different fnv removes (or: fix before keeping) for
  CortexM4Platform (FRDM on/off), GenericPlatform (M5 generic/math) and
  TFTRenderer (M5 tft/none), whatever the timing. For ESP32Platform (M5
  native/math), which is neither, a different fnv alone is not a failure: the
  result carries a note that asks for a pixel check, which the log cannot do.

Both boards (section 5 rule 3), printed when the logs hold RUN lines of both:
  sqrt, sin, cos, line and rect, comparing CortexM4Platform (FRDM) with
  ESP32Platform (M5 platform=native). A correctness failure on either board
  means remove. Otherwise: keep if it passes on both, or on one (that board is
  named); remove if it fails on both; not enough data if either board has no
  result. GenericPlatform and TFTRenderer run on the M5 only and have no
  combined line. A combined line repeats the note that correctness is not
  decided by the log (sqrt, sin, cos) and the note to check the pixels (line,
  rect with a different fnv on the M5).

Results: keep, remove, not enough data (a block it needs is missing or
refused). With the log of one board, the results are per board only.

Exit codes:
  0  every table row of the boards in the logs has a valid block, every
     result is keep or remove and no refused rerun was passed over
  1  a result is not enough data, a table row has no valid block (refused or
     missing), a later rerun block was refused so that an older valid block is
     used (until a later valid rerun), a chart run failed without a RUN line
     and no later valid block replaces it, the firmware stopped (PANIC,
     HARDFAULT, probe-rs stop line) outside a block, a READY line names a board that has no RUN
     line in the logs, the READY lines of one board name different math
     backends, or a log has no RUN line
  2  wrong usage, a log cannot be read or a log has NUL bytes
EOF
}

die() {
    printf '%s: %s\n' "$prog" "$*" >&2
    exit 2
}

case ${1:-} in
-h | --help)
    usage
    exit 0
    ;;
esac
if [ $# -lt 1 ] || [ $# -gt 2 ]; then
    usage >&2
    exit 2
fi
files=()
for f in "$@"; do
    case $f in
    -*) die "unknown option '$f' (try --help)" ;;
    esac
    if [ ! -f "$f" ] || [ ! -r "$f" ]; then
        die "cannot read log '$f'"
    fi
    # Every awk treats a NUL byte differently; some print a cut-off number.
    # A pipe is refused above, so reading the file here consumes nothing.
    if [ "$(LC_ALL=C tr -dc '\000' <"$f" | wc -c)" -gt 0 ]; then
        die "log '$f' has NUL bytes (serial noise?); remove them with: tr -d '\000' <'$f' >cleaned.log"
    fi
    # awk would take a name like a=b.log as an assignment.
    case $f in
    /*) files+=("$f") ;;
    *) files+=("./$f") ;;
    esac
done

LC_ALL=C exec awk '
# ------------------------------------------------------------------ reading

function note(msg) { notes[++nnotes] = msg }

function where(line) { return curfile ":" line }

# Ends the open block. endn is the n of "END n=<n>", or "" when it is missing.
function close_block(endn,    why, i, kept, v, key, fnv, stack, lit, first, was) {
    if (!open) return
    open = 0
    why = (nrun > maxrun) ? "it has more than " maxrun " RUN lines, the limit of run <n>" : bad
    if (why == "" && ready != "" && ready != kboard) why = "the READY line before it is of another board"
    if (why == "" && errs) why = "it has an ERR line"
    if (why == "" && endn == "") why = "END n= is missing"
    if (why == "" && endn + 0 != nrun)
        why = "END n=" endn " but " nrun " RUN lines"
    if (why == "" && (ri[1] != 0 || ri[nrun] != nrun - 1))
        why = "the run numbers are not 0.." (nrun - 1)
    for (i = 2; i <= nrun && why == ""; i++)
        if (("x" rfnv[i]) != ("x" rfnv[1]))
            why = "the checksum changes within the block (" rfnv[1] ", " rfnv[i] ")"
    # Every run draws the same frame, the warm-up too.
    for (i = 2; i <= nrun && why == ""; i++)
        if (("x" rlit[i]) != ("x" rlit[1]))
            why = "the lit value changes within the block (" rlit[1] ", " rlit[i] ")"
    kept = 0
    for (i = 1; i <= nrun && i <= maxrun; i++)
        if (ri[i] != 0) v[++kept] = rt[i] + 0
    if (why == "" && kscn ~ /^k_/ && kept < 20)
        why = "only " kept " kept runs, a kernel block needs 20"
    if (why == "" && kept < 1) why = "no kept run"

    key = kboard SUBSEP kcfg
    if (why != "") {
        refuse(key, kname, why, where(start))
        note("refused " kname " at " where(start) ": " why)
        if (key in n) passed_over[key] = 1
        return
    }
    delete passed_over[key]
    # fnvof and at outlive a failed run, which only deletes n.
    was = ""
    if ((key in fnvof) && ("x" fnvof[key]) != ("x" rfnv[1]))
        was = "; the earlier block at " at[key] " had a different checksum (" fnvof[key] ", now " rfnv[1] ")"
    if (key in n) note("rerun " kname ": using the last valid block, at " where(start) " (not " at[key] ")" was)
    else if (was != "") waschanged[key] = waschanged[key] was
    sort(v, kept)
    n[key] = kept
    at[key] = where(start)
    med[key] = (kept % 2) ? v[(kept + 1) / 2] : (v[kept / 2] + v[kept / 2 + 1]) / 2
    min[key] = v[1]
    spread[key] = v[kept] - v[1]
    # A character lost on the serial line can cut a number.
    if (2 * v[1] < med[key] || v[kept] > 2 * med[key])
        note("WARNING: " kname " at " where(start) ": a time is less than half or more than twice the median (" num(v[1]) " to " num(v[kept]) ", median " num(med[key]) "): a damaged number? look at the block, rerun it if so")
    if (kscn !~ /^k_/ && kept < 4)
        note("WARNING: " kname " at " where(start) " has only " kept " kept runs, the guide asks for \"run 5\"")
    fnvof[key] = rfnv[1]
    stack = ""
    lit = ""
    for (i = 1; i <= nrun; i++) {
        if (ri[i] == 0) continue
        if (rstack[i] != "" && (stack == "" || rstack[i] + 0 > stack + 0)) stack = rstack[i]
        lit = rlit[i]
    }
    stackof[key] = stack
    litof[key] = lit
}

function refuse(key, name, why, place) {
    if (!(key in refused)) { refkey[++nrefkey] = key; refname[key] = name }
    refused[key] = refused[key] (refused[key] == "" ? "" : "; ") why " (" place ")"
}

# "ERR draw failed" lines that no RUN line followed: a chart run that failed as a
# whole. The last "OK scn=" reply names the scenario; its earlier row is dropped.
function failed_run(board,    key, name, why, msg) {
    if (lastscn !~ /^(line|bar|pie)$/) {
        note("WARNING: ERR draw failed at " failat " with no RUN line and no \"OK scn=\" reply naming a chart scenario: an earlier line, bar or pie row may be out of date, rerun the chart scenarios")
        unnamed_failure = 1
        return
    }
    key = board SUBSEP lastscn
    name = (board == "frdm" ? "FRDM-MCXA153 " : "M5Stack ") lastscn
    why = "the run failed (ERR draw failed) and printed no RUN line"
    msg = "refused " name " at " failat ": " why
    if (key in n) {
        msg = msg "; the earlier block at " at[key] " is no longer valid"
        delete n[key]
    }
    refuse(key, name, why, failat)
    note(msg)
    failed[key] = 1
}

# Insertion sort: not every awk has asort().
function sort(v, c,    i, j, x) {
    for (i = 2; i <= c; i++) {
        x = v[i]
        for (j = i - 1; j >= 1 && v[j] > x; j--) v[j + 1] = v[j]
        v[j + 1] = x
    }
}

function isnum(s) { return s ~ /^[0-9]+$/ }

# A RUN line that is not "RUN key=value ...": no field of it can be trusted.
function broken_line(    why) {
    why = "damaged RUN line (not key=value fields) at " where(FNR)
    if (open) {
        bad = why
        nrun++
        if (nrun <= maxrun) { ri[nrun] = lasti; rfnv[nrun] = rfnv[1] }
    } else {
        note("ignored " why)
        # It may be the warm-up of the next block, see run_line.
        pending_bad = why
    }
}

function run_line(s,    part, c, i, eq, f, board, scn, sw, cfg, t, why) {
    c = split(s, part, /[ \t]+/)
    for (i = 2; i <= c; i++) {
        eq = index(part[i], "=")
        if (eq > 1) f[substr(part[i], 1, eq - 1)] = substr(part[i], eq + 1)
    }
    scn = f["scn"]
    if ("us" in f || "platform" in f) board = "m5"
    else if ("cycles" in f || "sqrt" in f) board = "frdm"
    else board = ""

    why = ""
    if (scn !~ /^(k_sqrt|k_sin|k_cos|k_line|k_rect|line|bar|pie)$/) why = "unknown scenario"
    t = (board == "m5") ? f["us"] : f["cycles"]
    if (board == "" || !isnum(f["i"]) || !isnum(t) ||
        length(f["fnv"]) != 8 || f["fnv"] ~ /[^0-9a-f]/) why = "damaged RUN line"
    # No run takes no time, and the counters have 32 bits.
    if (why == "" && (t + 0 < 1 || t + 0 > 4294967295)) why = "impossible time " t
    if (board == "frdm" && (!isnum(f["stack"]) || !isnum(f["lit"]))) why = "damaged RUN line"

    sw = ""
    cfg = scn
    if (why == "" && scn ~ /^k_/) {
        if (board == "frdm") {
            sw = f[substr(scn, 3)]
            if (sw != "on" && sw != "off") why = "damaged RUN line"
        } else if (f["renderer"] == "tft") {
            sw = "tft"
        } else {
            sw = f["platform"]
            if (sw !~ /^(native|generic|math)$/) why = "damaged RUN line"
        }
        cfg = scn " " sw
    }

    if (why != "") {
        # Inside a block it refuses the block. Before one, END n= will not match.
        if (open) {
            bad = why " at " where(FNR)
            nrun++
            if (nrun <= maxrun) { ri[nrun] = lasti; rfnv[nrun] = rfnv[1] }
        }
        else note("ignored " why " at " where(FNR))
        return
    }

    # A new configuration or a run number that does not rise starts a block.
    if (open && (board != kboard || cfg != kcfg || f["i"] + 0 <= lasti))
        close_block("")
    if (!open) {
        open = 1
        nrun = 0
        errs = pending_err
        pending_err = 0
        failboard = ""
        # A block without its run 0 lost it to the broken line before it.
        bad = (f["i"] + 0 != 0) ? pending_bad : ""
        pending_bad = ""
        start = FNR
    }
    if (nrun == 0) {
        kboard = board
        kcfg = cfg
        kscn = scn
        kname = (board == "frdm" ? "FRDM-MCXA153 " : "M5Stack ") cfg
    }
    present[board] = 1
    hasrun[FILENAME] = 1
    nrun++
    lasti = f["i"] + 0
    # Past the limit the block is refused: count on, store nothing more.
    if (nrun > maxrun + 1) return
    ri[nrun] = lasti
    rt[nrun] = t
    rfnv[nrun] = f["fnv"]
    rstack[nrun] = (board == "frdm") ? f["stack"] : ""
    rlit[nrun] = (board == "frdm") ? f["lit"] : ""
}

function stray_err() {
    if (failboard != "") failed_run(failboard)
    else if (pending_err) note("ERR line without RUN lines before " where(FNR))
    pending_err = 0
    failboard = ""
    pending_bad = ""
}

# The largest "run <n>" of the firmware.
BEGIN { maxrun = 1000 }

FNR == 1 {
    if (NR > 1) { close_block(""); stray_err() }
    curfile = FILENAME
    sub(/^\.\//, "", curfile)
    lastscn = ""
    ready = ""
}

{
    gsub(/\033\[[0-9;?]*[A-Za-z@~]/, "")
    # A fault can cut off the line being printed: give its word, or the message
    # of probe-rs, a piece of its own. Not in a comment, which with bare CR line
    # ends is only a part of $0.
    pieces = split($0, piece, "\r")
    line = ""
    for (p = 1; p <= pieces; p++) {
        s = piece[p]
        if (s !~ /^#/) gsub(/PANIC|HARDFAULT|Firmware exited unexpectedly:|Run loop exited due to a locked up core/, "\r&", s)
        line = line s "\r"
    }
    pieces = split(line, piece, "\r")
    for (p = 1; p <= pieces; p++) {
        s = piece[p]
        # Per piece: with bare CR line ends one input line holds many records.
        if (s ~ /^#/) continue
        if (!match(s, /(^|[ >])(RUN|END|ERR|OK|SCN|OPT|READY|PANIC|HARDFAULT|Firmware exited unexpectedly:|Run loop exited due to a locked up core)([ \t]|$)/)) continue
        s = substr(s, RSTART)
        sub(/^[ >]/, "", s)
        sub(/[ \t]+$/, "", s)
        if (s ~ /^RUN board=/) { close_block(""); stray_err() }
        else if (s ~ /^RUN([ \t]|$)/) {
            if (s !~ /^RUN( [a-z]+=[A-Za-z0-9_-]+)+$/) broken_line()
            else if (s ~ /^RUN scn=/) run_line(s)
        }
        else if (s ~ /^END n=[0-9]+$/) {
            if (open) close_block(substr(s, 7))
            stray_err()
        }
        else if (s ~ /^ERR([ \t]|$)/) {
            if (open) errs = 1
            else {
                pending_err = 1
                # Only the M5 numbers the failed run.
                if (s ~ /^ERR draw failed( i=[0-9]+)?$/ && failboard == "") {
                    failboard = (s ~ / i=/) ? "m5" : "frdm"
                    failat = where(FNR)
                }
            }
        }
        else if (s ~ /^(PANIC|HARDFAULT|Firmware exited|Run loop exited)/) {
            fault = (s ~ /^PANIC/) ? "the firmware panicked" : (s ~ /^HARDFAULT/) ? "the firmware hit a hard fault" : "probe-rs stopped the firmware"
            if (open) bad = fault
            else {
                note("WARNING: " fault " at " where(FNR) ", outside a block: a run may be missing, start a new log after the reset")
                stopped = 1
            }
            close_block("")
            stray_err()
        }
        else if (s ~ /^OK scn=/) {
            close_block("")
            stray_err()
            lastscn = substr(s, 8)
        }
        # A restart resets the settings.
        else if (s ~ /^READY([ \t]|$)/) {
            close_block("")
            stray_err()
            lastscn = ""
            ready = "another"
            if (s ~ /^READY (board=)?frdm-mcxa153( |$)/) ready = "frdm"
            else if (s ~ /^READY (board=)?m5stack-core-basic( |$)/) ready = "m5"
            if (!(ready in readyat)) { readyat[ready] = where(FNR); readyline[ready] = s }
            if (match(s, / backend=[^ ]+/)) {
                s = substr(s, RSTART + 9, RLENGTH - 9)
                if (!(ready in backend)) backend[ready] = s
                else if (backend[ready] != s && !mixed[ready]++)
                    note("WARNING: math backend " s " at " where(FNR) ", but " backend[ready] " before: the times are of different builds")
            }
        }
        else { close_block(""); stray_err() }
    }
}

# ------------------------------------------------------------------ results

function num(x) { return (x == int(x)) ? sprintf("%.0f", x) : sprintf("%.1f", x) }

function row(board, scn, label, value, cfg,    key, cells) {
    key = board SUBSEP cfg
    cells = "| " (board == "frdm" ? "FRDM-MCXA153" : "M5Stack Core Basic") " | " scn " | " label " | " value " | "
    if (key in n) {
        cells = cells n[key] " | " num(med[key]) " | " num(min[key]) " | " num(spread[key]) " | "
        if (board == "frdm") cells = cells stackof[key] " | " fnvof[key] " | " litof[key] " |"
        else cells = cells fnvof[key] " |  |"
    } else {
        cells = cells (board == "frdm" ? " |  |  |  |  |  |  |" : " |  |  |  |  |  |")
        unfilled[++nunfilled] = (board == "frdm" ? "FRDM-MCXA153 " : "M5Stack ") cfg ": " \
            ((key in refused) ? "refused, " refused[key] : "not in the logs")
    }
    print cells
}

function backends(board) {
    if (!(board in backend)) return "not in the logs"
    return mixed[board] ? "different ones, see the log notes" : backend[board]
}

function frdm_table(    i, s, sw) {
    print ""
    print "### FRDM-MCXA153 (cycles)"
    print ""
    print "Math backend: " backends("frdm")
    print ""
    print "| Board | Scenario | Switch | Value | N | Median cycles | Min cycles | Spread | Stack | fnv | lit |"
    print "|---|---|---|---|---|---|---|---|---|---|---|"
    for (i = 1; i <= 5; i++) {
        s = "k_" opt[i]
        row("frdm", s, opt[i], "off", s " off")
        row("frdm", s, opt[i], "on", s " on")
    }
    for (i = 1; i <= 3; i++) row("frdm", chart[i], "-", "-", chart[i])
}

function m5_table(    i, s, label) {
    print ""
    print "### M5Stack Core Basic (us)"
    print ""
    print "Math backend: " backends("m5")
    print ""
    print "| Board | Scenario | Switch | Value | N | Median us | Min us | Spread | fnv | Label read on the panel |"
    print "|---|---|---|---|---|---|---|---|---|---|"
    for (i = 1; i <= 5; i++) {
        s = "k_" opt[i]
        label = (i <= 3) ? "platform" : "platform (renderer none)"
        row("m5", s, label, "native", s " native")
        row("m5", s, label, "generic", s " generic")
        row("m5", s, label, "math", s " math")
        if (i > 3) row("m5", s, "renderer", "tft", s " tft")
    }
    for (i = 1; i <= 3; i++) row("m5", chart[i], "-", "-", chart[i])
}

# Judges one optimization on one board. Sets verdict (keep, remove, nodata),
# wrong (correctness failure) and returns the text of the line.
# check: "bits" (not decided), "exact" or "pixel".
function judge(board, scn, refcfg, optcfg, check,    r, o, why, gain, pct, text, extra, speed) {
    r = board SUBSEP refcfg
    o = board SUBSEP optcfg
    wrong = 0
    unproven = ""
    if (!(r in n) || !(o in n)) {
        verdict = "nodata"
        why = ""
        if (!(r in n)) why = "reference \"" refcfg "\" " ((r in refused) ? "refused" : "missing")
        if (!(o in n)) why = why (why == "" ? "" : ", ") "\"" optcfg "\" " ((o in refused) ? "refused" : "missing")
        return why
    }
    if (med[r] <= 0) {
        verdict = "nodata"
        return "the reference median is 0"
    }
    gain = med[r] - med[o]
    pct = 100 * gain / med[r]
    # Exact: medians are multiples of 0.5.
    speed = (100 * gain >= 5 * med[r] && gain > spread[r] && gain > spread[o])
    verdict = speed ? "keep" : "remove"
    text = sprintf("gain %.2f%% (median ref %s, opt %s; spread ref %s, opt %s; N %d/%d)", \
        pct, num(med[r]), num(med[o]), num(spread[r]), num(spread[o]), n[r], n[o])
    if (100 * gain < 5 * med[r]) text = text "; gain under 5%"
    else if (!speed) text = text "; gain not larger than the spread"
    extra = "fnv ref " fnvof[r] ", opt " fnvof[o]
    if (board == "frdm") extra = extra "; lit ref " litof[r] ", opt " litof[o]
    if (check == "bits") {
        unproven = "bits"
        text = text "; note: fnv hashes result bits, correctness is not decided by the log (" extra ")"
    } else if (("x" fnvof[r]) == ("x" fnvof[o])) {
        text = text "; fnv equal " fnvof[o]
    } else if (check == "exact") {
        wrong = 1
        verdict = "remove"
        text = text "; CORRECTNESS FAILURE, exact fnv required (" extra "): fix before keeping"
    } else {
        unproven = "pixel"
        text = text "; note: fnv differs (" extra "), not a failure by itself: check the pixels (1 px allowed)"
    }
    return text
}

function word(v) { return (v == "nodata") ? "not enough data" : v }

function decide(board, boardname, scn, impl, ref, refcfg, optcfg, check,    text) {
    text = judge(board, scn, refcfg, optcfg, check)
    printf "- %s: %s %s %s vs %s: %s\n", word(verdict), boardname, scn, impl, ref, text
    if (verdict == "nodata") undecided = 1
    res[board, scn, impl] = verdict
    fail[board, scn, impl] = wrong
    doubt[board, scn, impl] = unproven
}

function both(scn,    a, b, wa, wb, da, db, v, why) {
    a = res["frdm", scn, "CortexM4Platform"]
    b = res["m5", scn, "ESP32Platform"]
    wa = fail["frdm", scn, "CortexM4Platform"]
    wb = fail["m5", scn, "ESP32Platform"]
    da = doubt["frdm", scn, "CortexM4Platform"]
    db = doubt["m5", scn, "ESP32Platform"]
    if (wa || wb) {
        v = "remove"
        why = "correctness failure on " (wa && wb ? "both boards" : (wa ? "the FRDM" : "the M5")) " (fix or remove)"
    } else if (a == "nodata" || b == "nodata") {
        v = "nodata"
        why = "a board has no result"
    } else if (a == "keep" && b == "keep") {
        v = "keep"
        why = "passes on both boards"
    } else if (a == "keep" || b == "keep") {
        v = "keep"
        why = "keep for the " (a == "keep" ? "FRDM-MCXA153" : "M5Stack") " only, fails on the other board"
    } else {
        v = "remove"
        why = "fails on both boards"
    }
    if (da == "bits" || db == "bits") why = why "; note: fnv hashes result bits, correctness is not decided by the log"
    # Only the M5 line can ask for pixels: the FRDM needs an exact fnv.
    if (db == "pixel") why = why "; note: M5 fnv differs, not a failure by itself: check the pixels (1 px allowed)"
    printf "- %s: %s: FRDM CortexM4Platform %s, M5 ESP32Platform %s: %s\n", word(v), scn, word(a), word(b), why
    if (v == "nodata") undecided = 1
}

END {
    close_block("")
    stray_err()
    split("sqrt sin cos line rect", opt, " ")
    split("line bar pie", chart, " ")
    for (i = 1; i <= nrefkey; i++)
        if (refkey[i] in n)
            note("rerun " refname[refkey[i]] ": using the last valid block, at " at[refkey[i]] waschanged[refkey[i]])
    stale = unnamed_failure || stopped
    for (key in readyat)
        if (!present[key]) {
            note("WARNING: \"" readyline[key] "\" at " readyat[key] ", but no RUN scn= line of that board: is this the right log?")
            stale = 1
        }

    for (i = 1; i < ARGC; i++)
        if (!(ARGV[i] in hasrun)) {
            note("WARNING: " ARGV[i] " has no RUN scn= line")
            stale = 1
        }
    if (mixed["frdm"] || mixed["m5"]) stale = 1

    print "## Measurement tables"
    if (!present["frdm"] && !present["m5"]) {
        print ""
        for (i = 1; i <= nnotes; i++) print "- " notes[i]
        print "- not enough data: no RUN scn= line in the logs"
        exit 1
    }
    if (present["frdm"]) frdm_table()
    if (present["m5"]) m5_table()

    print ""
    print "## Log notes"
    print ""
    for (i = 1; i <= nnotes; i++) print "- " notes[i]
    for (i = 1; i <= nunfilled; i++) print "- no valid block: " unfilled[i]
    if (nnotes + nunfilled == 0) print "- none"

    print ""
    print "## Decisions (chart scenarios are baselines and are not judged)"
    if (present["frdm"]) {
        print ""
        for (i = 1; i <= 5; i++) {
            s = "k_" opt[i]
            decide("frdm", "FRDM-MCXA153", s, "CortexM4Platform", "off", s " off", s " on", i <= 3 ? "bits" : "exact")
        }
    }
    if (present["m5"]) {
        print ""
        for (i = 1; i <= 5; i++) {
            s = "k_" opt[i]
            decide("m5", "M5Stack", s, "ESP32Platform", "math", s " math", s " native", i <= 3 ? "bits" : "pixel")
            decide("m5", "M5Stack", s, "GenericPlatform", "math", s " math", s " generic", i <= 3 ? "bits" : "exact")
            if (i > 3)
                decide("m5", "M5Stack", s, "TFTRenderer", "renderer=none platform=math", s " math", s " tft", "exact")
        }
    }
    print ""
    print "## Both boards (section 5 rule 3)"
    print ""
    if (present["frdm"] && present["m5"]) {
        for (i = 1; i <= 5; i++) both("k_" opt[i])
    } else {
        print "- not applied: the logs hold only " (present["frdm"] ? "FRDM-MCXA153" : "M5Stack") " runs; the results above are per board"
    }
    for (key in failed)
        if (!(key in n)) stale = 1
    for (key in passed_over)
        if (key in n) stale = 1
    exit (undecided || nunfilled > 0 || stale) ? 1 : 0
}
' "${files[@]}"
