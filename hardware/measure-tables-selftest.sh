#!/usr/bin/env bash
# Self-test of hardware/measure-tables.sh on the invented logs in
# hardware/measure-tests/ (synthetic: no value in them is a measurement),
# with every awk found on the machine. Needs no board.
#
#   TMPDIR=<scratch dir> hardware/measure-tables-selftest.sh
#
# The expected numbers are worked out by hand. In the fixtures the 24 kept
# values of most kernel blocks are base + 0..23 in shuffled order, so the
# median is base+11.5, the minimum base and the spread 23. Run i=0 is 999999.
# A chart block keeps base, base+30, base+10, base+20: median base+15.
set -euo pipefail

here=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
tables=$here/measure-tables.sh
fix=$here/measure-tests
tmp=$(mktemp -d "${TMPDIR:?}/measure-selftest.XXXXXX")
trap 'rm -rf "$tmp"' EXIT

frdm=$fix/synthetic-frdm.log
m5=$fix/synthetic-m5.log
refused=$fix/synthetic-frdm-refused.log
rerun=$fix/synthetic-frdm-rerun.log
limits=$fix/synthetic-frdm-limits.log
frdmfail=$fix/synthetic-frdm-failed-rerun.log
m5fail=$fix/synthetic-m5-failed-rerun.log
hardfault=$fix/synthetic-frdm-hardfault.log
barecr=$fix/synthetic-frdm-bare-cr.log

fails=0
pass() { printf 'ok   %s\n' "$1"; }
fail() {
    printf 'FAIL %s\n' "$1"
    fails=$((fails + 1))
}

# run <name> <wanted exit code> <command...>: keeps stdout in $tmp/out.
run() {
    local name=$1 want=$2 rc=0
    shift 2
    "$@" >"$tmp/out" 2>"$tmp/err" || rc=$?
    if [ "$rc" = "$want" ]; then
        pass "$name: exit $rc"
    else
        fail "$name: exit $rc, wanted $want"
        sed 's/^/     | /' "$tmp/out" "$tmp/err"
    fi
}

# has <name> <fixed string>: some line of the last output contains it.
has() {
    if grep -qF -- "$2" "$tmp/out"; then
        pass "$1"
    else
        fail "$1: no line with '$2'"
    fi
}

hasnt() {
    if grep -qF -- "$2" "$tmp/out"; then
        fail "$1: unexpected '$2'"
    else
        pass "$1"
    fi
}

# ------------------------------------------------------------------- fixtures
for f in "$fix"/*; do
    case ${f##*/} in
    *synthetic*) ;;
    *) fail "fixture without 'synthetic' in its name: ${f##*/}" ;;
    esac
    case $(head -n 1 "$f") in
    '# SYNTHETIC'*'invented'*'not measurements'*) pass "${f##*/} is labelled" ;;
    *) fail "${f##*/}: the first line does not say it is invented" ;;
    esac
done
if grep -q $'\r' "$frdm" && grep -q $'\r' "$m5" && grep -q '^> ' "$frdm"; then
    pass "fixtures have CR line ends and prompts"
else
    fail "fixtures lost their CR line ends or prompts"
fi

if [ "$(wc -l <"$barecr")" -eq 0 ] && grep -q $'\r' "$barecr"; then
    pass "bare-CR fixture has no LF"
else
    fail "bare-CR fixture lost its bare CR line ends"
fi

# ---------------------------------------------------------------------- usage
run "--help" 0 "$tables" --help
for s in 'Input:' 'Rule (MEASURING.md section 5)' 'Checksums (how this script reads sections 2 and 5)' 'Exit codes:'; do
    has "--help has '$s'" "$s"
done
run "no arguments" 2 "$tables"
run "three logs" 2 "$tables" "$frdm" "$m5" "$frdm"
run "unknown option" 2 "$tables" --nope
run "unreadable log" 2 "$tables" "$tmp/none.log"
run "a directory" 2 "$tables" "$tmp"

# ------------------------------------------------------------- variant inputs
grep -v '^RUN\|RUN scn=' "$frdm" >"$tmp/norun.log"
# Checksums that are equal as numbers (100 and 1e2) but differ as text.
sed '/scn=k_line .*line=off /s/fnv=abcdef01/fnv=00000100/; /scn=k_line .*line=on /s/fnv=abcdef01/fnv=1e000002/' \
    "$frdm" >"$tmp/numeric.log"
# Counts above 2^31 are printed in full.
sed 's/cycles=2000 /cycles=4200000000 /; s/cycles=1900 /cycles=3000000000 /' "$limits" >"$tmp/big.log"
sed '/scn=k_sqrt .*sqrt=on .* i=5 /s/cycles=[0-9]*/cycles=12x/' "$frdm" >"$tmp/damaged.log"
sed '/scn=k_sqrt .*sqrt=on .* i=5 /s/$/\nERR uart rx error/' "$frdm" >"$tmp/errmid.log"
# M5: the ERR line of a failed first run comes before the block's RUN lines.
sed '0,/scn=k_sqrt platform=native .* i=0 /s/^.*scn=k_sqrt platform=native .* i=0 .*$/ERR draw failed i=0\r/' \
    "$m5" >"$tmp/m5err.log"
# One board has no result for k_sqrt and k_rect.
grep -v 'scn=k_sqrt platform=native\|scn=k_rect platform=native' "$m5" >"$tmp/m5part.log"
tr '\r' '\n' <"$barecr" >"$tmp/barecr-lf.log"
# The failed reruns without the reply that names the scenario: not sent, or
# given before a restart.
grep -v '^OK scn=' "$frdmfail" >"$tmp/frdmnoscn.log"
grep -v '^OK scn=' "$m5fail" >"$tmp/m5noscn.log"
sed 's/^ERR draw failed$/READY frdm-mcxa153\n&/' "$frdmfail" >"$tmp/frdmready.log"
sed 's/^ERR draw failed i=0$/READY board=m5stack-core-basic backend=floating-point\n&/' \
    "$m5fail" >"$tmp/m5ready.log"
# A later valid run of the same scenario.
{ cat "$frdmfail"; grep '^RUN scn=\|^END n=' "$frdmfail"; } >"$tmp/frdmagain.log"
{ cat "$m5fail"; grep '^RUN scn=\|^END n=[1-9]' "$m5fail"; } >"$tmp/m5again.log"
# A failed run with no earlier row, from a board with no RUN line at all.
grep -v '^RUN scn=\|^END n=[1-9]' "$m5fail" >"$tmp/m5only.log"
# Other ERR lines outside a block.
sed 's/^ERR draw failed$/ERR bad value\nEND\nERR bad count/' "$frdmfail" >"$tmp/otherr.log"

# NUL bytes (serial noise), before the last RUN line of the line block and
# inside its lit=371, which is the value the table prints.
k=$(grep -n '^RUN scn=line ' "$frdm" | tail -n 1 | cut -d: -f1)
l=$(sed -n "${k}p" "$frdm")
{
    head -n "$((k - 1))" "$frdm"
    printf '\000'
    tail -n "+$k" "$frdm"
} >"$tmp/nulrun.log"
{
    head -n "$((k - 1))" "$frdm"
    printf '%s\000%s\n' "${l%%lit=371*}lit=3" "71${l#*lit=371}"
    tail -n "+$((k + 1))" "$frdm"
} >"$tmp/nulvalue.log"

# Every awk on the machine, through an `awk` early in PATH.
awks=()
for a in awk gawk mawk nawk original-awk "busybox awk"; do
    read -r -a word <<<"$a"
    path=$(command -v "${word[0]}") || continue
    "$path" "${word[@]:1}" 'BEGIN { exit 0 }' </dev/null 2>/dev/null || continue
    word[0]=$path
    awks+=("${word[*]}")
done

first=
for a in "${awks[@]}"; do
    printf -- '--- %s\n' "$a"
    mkdir -p "$tmp/awkbin"
    # The absolute path: the wrapper must not run itself.
    printf '#!/bin/sh\nexec %s "$@"\n' "$a" >"$tmp/awkbin/awk"
    chmod +x "$tmp/awkbin/awk"
    t=(env "PATH=$tmp/awkbin:$PATH" "$tables")

    # ------------------------------------------------------------------- FRDM
    run "FRDM" 0 "${t[@]}" "$frdm"
    has "table head" '| Board | Scenario | Switch | Value | N | Median cycles | Min cycles | Spread | Stack | fnv | lit |'
    has "reference row" '| FRDM-MCXA153 | k_sqrt | sqrt | off | 24 | 2011.5 | 2000 | 23 | 520 | 00000001 | 0 |'
    has "spread row" '| FRDM-MCXA153 | k_cos | cos | on | 24 | 1810 | 1580 | 460 | 520 | 0000000d | 0 |'
    has "chart baseline, run 5" '| FRDM-MCXA153 | line | - | - | 4 | 115 | 100 | 30 | 512 | 0072c9ca | 371 |'
    has "keep" '- keep: FRDM-MCXA153 k_sqrt CortexM4Platform vs off: gain 49.71% (median ref 2011.5, opt 1011.5; spread ref 23, opt 23; N 24/24)'
    has "correctness not decided" 'note: fnv hashes result bits, correctness is not decided by the log'
    has "remove, low gain" '- remove: FRDM-MCXA153 k_sin CortexM4Platform vs off: gain 3.32% (median ref 3011.5, opt 2911.5; spread ref 23, opt 23; N 24/24); gain under 5%'
    has "remove, spread" '- remove: FRDM-MCXA153 k_cos CortexM4Platform vs off: gain 10.02% (median ref 2011.5, opt 1810; spread ref 23, opt 460; N 24/24); gain not larger than the spread'
    has "keep, equal fnv" '- keep: FRDM-MCXA153 k_line CortexM4Platform vs off: gain 19.95% (median ref 5011.5, opt 4011.5; spread ref 23, opt 23; N 24/24); fnv equal abcdef01'
    has "forbidden checksum difference" '- remove: FRDM-MCXA153 k_rect CortexM4Platform vs off: gain 49.90% (median ref 6011.5, opt 3011.5; spread ref 23, opt 23; N 24/24); CORRECTNESS FAILURE'
    hasnt "no chart is judged" ': FRDM-MCXA153 line '
    hasnt "chart-bench lines ignored" 'refused'
    has "one board only" '- not applied: the logs hold only FRDM-MCXA153 runs'
    hasnt "no M5 table" '### M5Stack'

    # --------------------------------------------------------------------- M5
    run "M5" 0 "${t[@]}" "$m5"
    has "table head" '| Board | Scenario | Switch | Value | N | Median us | Min us | Spread | fnv | Camera label confirmed |'
    has "tft row" '| M5Stack Core Basic | k_line | renderer | tft | 24 | 4111.5 | 4100 | 23 | aaaa0000 |  |'
    has "shape row" '| M5Stack Core Basic | k_rect | platform (renderer none) | math | 24 | 8011.5 | 8000 | 23 | bbbb0000 |  |'
    has "keep, ESP32" '- keep: M5Stack k_sqrt ESP32Platform vs math: gain 49.43%'
    has "low gain, Generic" '- remove: M5Stack k_sqrt GenericPlatform vs math: gain 0.99%'
    has "spread, ESP32" '- remove: M5Stack k_sin ESP32Platform vs math: gain 10.51% (median ref 2011.5, opt 1800; spread ref 23, opt 920; N 24/24); gain not larger than the spread'
    has "slower" '- remove: M5Stack k_cos GenericPlatform vs math: gain -24.86%'
    has "tolerated checksum difference" '- keep: M5Stack k_line ESP32Platform vs math: gain 49.86% (median ref 4011.5, opt 2011.5; spread ref 23, opt 23; N 24/24); note: fnv differs (fnv ref aaaa0000, opt aaaa0001), not a failure by itself: check the pixels'
    has "Generic needs exact fnv" '- remove: M5Stack k_rect GenericPlatform vs math: gain 49.93% (median ref 8011.5, opt 4011.5; spread ref 23, opt 23; N 24/24); CORRECTNESS FAILURE'
    has "tft needs exact fnv" '- remove: M5Stack k_rect TFTRenderer vs renderer=none platform=math: gain 24.96% (median ref 8011.5, opt 6011.5; spread ref 23, opt 23; N 24/24); CORRECTNESS FAILURE'
    has "tft, slower" '- remove: M5Stack k_line TFTRenderer vs renderer=none platform=math: gain -2.49%'

    # ------------------------------------------------------------ both boards
    run "both boards" 0 "${t[@]}" "$frdm" "$m5"
    cp "$tmp/out" "$tmp/both"
    has "both: keep" '- keep: k_sqrt: FRDM CortexM4Platform keep, M5 ESP32Platform keep: passes on both boards'
    has "both: fails on both" '- remove: k_sin: FRDM CortexM4Platform remove, M5 ESP32Platform remove: fails on both boards'
    has "both: one board pays" '- keep: k_cos: FRDM CortexM4Platform remove, M5 ESP32Platform keep: keep for the M5Stack only, fails on the other board'
    has "both: line" '- keep: k_line: FRDM CortexM4Platform keep, M5 ESP32Platform keep: passes on both boards'
    has "both: correctness on one" '- remove: k_rect: FRDM CortexM4Platform remove, M5 ESP32Platform keep: correctness failure on the FRDM'
    run "both boards, other order" 0 "${t[@]}" "$m5" "$frdm"
    if cmp -s "$tmp/out" "$tmp/both"; then pass "order of the logs"; else fail "order of the logs changes the output"; fi
    cat "$frdm" "$m5" >"$tmp/one.log"
    run "both boards in one log" 0 "${t[@]}" "$tmp/one.log"
    if cmp -s "$tmp/out" "$tmp/both"; then pass "one log, two boards"; else fail "one log with two boards differs"; fi
    run "both boards, M5 incomplete" 1 "${t[@]}" "$frdm" "$tmp/m5part.log"
    has "both: a side is missing" '- not enough data: k_sqrt: FRDM CortexM4Platform keep, M5 ESP32Platform not enough data: a board has no result'
    has "both: correctness is enough" '- remove: k_rect: FRDM CortexM4Platform remove, M5 ESP32Platform not enough data: correctness failure on the FRDM'

    # ---------------------------------------------------------- refused blocks
    run "refused blocks" 1 "${t[@]}" "$refused"
    has "ERR block" 'refused FRDM-MCXA153 k_sqrt on'
    has "ERR reason" 'it has an ERR line'
    has "19 kept runs" 'only 19 kept runs, a kernel block needs 20'
    has "END mismatch" 'END n=25 but 24 RUN lines'
    has "checksum changes" 'the checksum changes within the block (abcdef01, abcdef02)'
    has "END missing" 'END n= is missing'
    has "refused row is empty" '| FRDM-MCXA153 | k_sin | sin | off |  |  |  |  |  |  |  |'
    has "20 kept runs" '| FRDM-MCXA153 | k_sin | sin | on | 20 | 2012.5 | 2001 | 22 | 520 | 0000000b | 0 |'
    has "20 against 20" '- keep: FRDM-MCXA153 k_rect CortexM4Platform vs off: gain 49.90% (median ref 6012.5, opt 3012.5; spread ref 22, opt 22; N 20/20)'
    has "missing optimized side" '- not enough data: FRDM-MCXA153 k_sqrt CortexM4Platform vs off: "k_sqrt on" refused'
    has "missing reference side" '- not enough data: FRDM-MCXA153 k_sin CortexM4Platform vs off: reference "k_sin off" refused'

    # ------------------------------------------------------------------- reruns
    run "reruns" 1 "${t[@]}" "$rerun"
    has "valid after refused" '- keep: FRDM-MCXA153 k_sqrt CortexM4Platform vs off: gain 49.71%'
    has "rerun is said" 'rerun FRDM-MCXA153 k_sqrt on: using the last valid block'
    has "the later of two" '| FRDM-MCXA153 | k_sin | sin | off | 24 | 3011.5 | 3000 | 23 |'
    has "the later of two is said" 'rerun FRDM-MCXA153 k_sin off: using the last valid block'
    has "refused after valid" '| FRDM-MCXA153 | k_sin | sin | on | 24 | 1511.5 | 1500 | 23 |'
    has "refused after valid is said" 'rerun FRDM-MCXA153 k_sin on: using the last valid block'
    has "not in the logs" '- not enough data: FRDM-MCXA153 k_cos CortexM4Platform vs off: "k_cos on" missing'
    # A rerun in a second log replaces the refused block of the first.
    run "refused log then full log" 0 "${t[@]}" "$refused" "$frdm"
    has "rerun across files" 'rerun FRDM-MCXA153 k_sqrt on: using the last valid block'

    # ------------------------------------------------------- limits and damage
    run "limits" 1 "${t[@]}" "$limits"
    has "exactly 5% is kept" '- keep: FRDM-MCXA153 k_sqrt CortexM4Platform vs off: gain 5.00%'
    has "4.95% is removed" '- remove: FRDM-MCXA153 k_cos CortexM4Platform vs off: gain 4.95%'
    has "gain equal to the spread" '- remove: FRDM-MCXA153 k_sin CortexM4Platform vs off: gain 10.00% (median ref 1000, opt 900; spread ref 0, opt 100; N 24/24); gain not larger than the spread'
    run "large counts" 1 "${t[@]}" "$tmp/big.log"
    has "large count" '| FRDM-MCXA153 | k_sqrt | sqrt | off | 24 | 4200000000 | 4200000000 | 0 |'
    run "numeric-looking fnv" 0 "${t[@]}" "$tmp/numeric.log"
    has "fnv compared as text" 'CORRECTNESS FAILURE, exact fnv required (fnv ref 00000100, opt 1e000002'
    run "damaged RUN line" 1 "${t[@]}" "$tmp/damaged.log"
    has "damaged block refused" 'refused FRDM-MCXA153 k_sqrt on'
    has "damaged reason" 'damaged RUN line'
    has "next block unharmed" '| FRDM-MCXA153 | k_sin | sin | off | 24 |'
    run "ERR inside a block" 1 "${t[@]}" "$tmp/errmid.log"
    has "ERR inside a block refused" 'refused FRDM-MCXA153 k_sqrt on'
    run "ERR before the first RUN line" 1 "${t[@]}" "$tmp/m5err.log"
    has "M5 ERR block refused" 'refused M5Stack k_sqrt native'
    has "M5 ERR reason" 'it has an ERR line'
    run "log without RUN lines" 1 "${t[@]}" "$tmp/norun.log"
    has "no RUN line" 'not enough data: no RUN scn= line in the logs'

    # ------------------------------------------------------------ failed reruns
    frow='| FRDM-MCXA153 | line | - | - |  |  |  |  |  |  |  |'
    mrow='| M5Stack Core Basic | bar | - | - |  |  |  |  |  |'
    run "FRDM failed rerun" 1 "${t[@]}" "$frdm" "$frdmfail"
    has "FRDM old row is gone" "$frow"
    has "FRDM scenario refused" '- refused FRDM-MCXA153 line at '
    has "FRDM no valid block" '- no valid block: FRDM-MCXA153 line: refused, the run failed (ERR draw failed)'
    run "M5 failed rerun" 1 "${t[@]}" "$m5" "$m5fail"
    has "M5 old row is gone" "$mrow"
    has "M5 scenario refused" '- refused M5Stack bar at '
    has "M5 no valid block" '- no valid block: M5Stack bar: refused, the run failed (ERR draw failed)'
    for x in frdmnoscn frdmready; do
        run "$x" 1 "${t[@]}" "$frdm" "$tmp/$x.log"
        has "$x: warning" '- WARNING: ERR draw failed at '
        has "$x: row may be stale" 'an earlier line, bar or pie row may be out of date'
        has "$x: row is kept" '| FRDM-MCXA153 | line | - | - | 4 | 715 |'
    done
    for x in m5noscn m5ready; do
        run "$x" 1 "${t[@]}" "$m5" "$tmp/$x.log"
        has "$x: warning" '- WARNING: ERR draw failed at '
        has "$x: row is kept" '| M5Stack Core Basic | bar | - | - | 4 | 915 |'
    done
    # The reply of one log says nothing about the next one.
    printf 'ERR draw failed\nEND\n' >"$tmp/bare.log"
    run "scenario of another log" 1 "${t[@]}" "$frdm" "$tmp/bare.log"
    has "scenario of another log: warning" '- WARNING: ERR draw failed at '
    run "FRDM valid rerun after failure" 0 "${t[@]}" "$frdm" "$tmp/frdmagain.log"
    has "FRDM row is back" '| FRDM-MCXA153 | line | - | - | 4 | 715 |'
    run "M5 valid rerun after failure" 0 "${t[@]}" "$m5" "$tmp/m5again.log"
    has "M5 row is back" '| M5Stack Core Basic | bar | - | - | 4 | 915 |'
    run "failed run of a board without RUN lines" 1 "${t[@]}" "$frdm" "$tmp/m5only.log"
    has "it is named" '- refused M5Stack bar at '
    run "other ERR lines" 0 "${t[@]}" "$frdm" "$tmp/otherr.log"
    has "other ERR keeps the row" '| FRDM-MCXA153 | line | - | - | 4 | 715 |'
    has "other ERR note" '- ERR line without RUN lines before '

    # -------------------------------------------------------------- hard fault
    run "hard fault" 1 "${t[@]}" "$hardfault"
    has "hard fault reason" 'refused FRDM-MCXA153 k_sqrt off at '
    has "hard fault named" ': the firmware hit a hard fault'

    # ------------------------------------------- comments between bare CRs
    # The other rows are missing, hence exit 1. The comment that quotes a RUN
    # line would make a sixth run.
    run "bare CR with comments" 1 "${t[@]}" "$barecr"
    has "records after a comment are kept" '| FRDM-MCXA153 | line | - | - | 4 | 115 | 100 | 30 | 512 | 0072c9ca | 371 |'
    hasnt "a quoted RUN line is ignored" 'refused'
    cp "$tmp/out" "$tmp/barecr"
    run "the same log with LF" 1 "${t[@]}" "$tmp/barecr-lf.log"
    if cmp -s "$tmp/out" "$tmp/barecr"; then pass "bare CR and LF agree"; else fail "bare CR and LF differ"; fi

    # --------------------------------------------------------------- NUL bytes
    "${t[@]}" "$frdm" >"$tmp/clean"
    for x in nulrun nulvalue; do
        run "$x" 2 "${t[@]}" "$tmp/$x.log"
        if grep -qF -- "log '$tmp/$x.log' has NUL bytes" "$tmp/err" &&
            grep -qF -- "tr -d '\000'" "$tmp/err" && [ ! -s "$tmp/out" ]; then
            pass "$x: the message names the file and the removal command"
        else
            fail "$x: wrong message, or a report was printed"
        fi
        tr -d '\000' <"$tmp/$x.log" >"$tmp/$x-clean.log"
        run "$x without the NUL" 0 "${t[@]}" "$tmp/$x-clean.log"
        if cmp -s "$tmp/out" "$tmp/clean"; then
            pass "$x: same tables as the fixture"
        else
            fail "$x: tables differ from the fixture"
        fi
    done
    run "NUL in the second log" 2 "${t[@]}" "$m5" "$tmp/nulrun.log"
    # A redirected standard input is checked and then still read in full.
    run "NUL on standard input" 2 "${t[@]}" /dev/stdin <"$tmp/nulvalue.log"
    run "clean standard input" 0 "${t[@]}" /dev/stdin <"$frdm"
    if cmp -s "$tmp/out" "$tmp/clean"; then
        pass "standard input: same tables"
    else
        fail "standard input: tables differ"
    fi

    # Every awk prints the same report.
    "${t[@]}" "$frdm" "$m5" >"$tmp/this"
    "${t[@]}" "$frdmfail" "$m5fail" >>"$tmp/this" || true
    "${t[@]}" "$tmp/frdmnoscn.log" "$hardfault" >>"$tmp/this" || true
    if [ -z "$first" ]; then
        first=1
        cp "$tmp/this" "$tmp/first"
    elif cmp -s "$tmp/this" "$tmp/first"; then
        pass "same report as the first awk"
    else
        fail "report differs from the first awk"
    fi
done

if [ "$fails" = 0 ]; then
    echo "measure-tables-selftest: all passed"
else
    echo "measure-tables-selftest: $fails failed"
    exit 1
fi
