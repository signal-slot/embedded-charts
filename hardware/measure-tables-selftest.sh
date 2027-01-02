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
has "--help: a refused rerun is exit 1" 'a later rerun block was refused so that an older valid block is'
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
# The firmware stops when no block is open.
{ cat "$frdm"; echo PANIC; } >"$tmp/panicend.log"
{ cat "$m5"; echo 'PANIC src/main.rs:1'; } >"$tmp/m5panicend.log"
{ cat "$frdm"; echo 'HARDFAULT pc=00000000 lr=00000000 cfsr=00000000 bfar=00000000 frame=00000000'; } >"$tmp/faultend.log"
{ echo PANIC; cat "$frdm"; } >"$tmp/panicfirst.log"
# What probe-rs prints when it catches a fault, and a panic that cut off a line.
{ cat "$frdm"; echo 'Firmware exited unexpectedly: Exception'; } >"$tmp/exitedend.log"
{ cat "$frdm"; echo 'Run loop exited due to a locked up core'; } >"$tmp/lockupend.log"
{ cat "$frdm"; echo 'us=12PANIC panicked at src/main.rs:1'; } >"$tmp/gluedend.log"
# The same with bare CR line ends: the first line, a comment, is then not alone.
tr -d '\r' <"$tmp/gluedend.log" | tr '\n' '\r' >"$tmp/gluedcr.log"
# A probe-rs stop line glued to a cut line, inside the first block (above its
# third RUN line) and after the last END. A "Error: " before the message has a
# space, so only a cut RUN line shows that one.
stops=('Firmware exited unexpectedly: Exception'
    'Run loop exited due to a locked up core'
    'Error: Run loop exited due to a locked up core')
third=$(grep -n '^RUN scn=' "$frdm" | sed -n '3s/:.*//p')
cutrun=$(grep -m 1 '^RUN scn=' "$frdm" | cut -c 1-60)
for m in 0 1; do
    L="us=12${stops[m]}" awk -v n="$third" 'NR == n { print ENVIRON["L"] } { print }' \
        "$frdm" >"$tmp/stop$m-inside.log"
    { cat "$frdm"; echo "us=12${stops[m]}"; } >"$tmp/stop$m-after.log"
done
for m in 0 1 2; do
    L="$cutrun${stops[m]}" awk -v n="$third" 'NR == n { print ENVIRON["L"]; next } { print }' \
        "$frdm" >"$tmp/cutrun$m-inside.log"
    { cat "$frdm"; echo "$cutrun${stops[m]}"; } >"$tmp/cutrun$m-after.log"
done
# Bare CR line ends, the first line is a comment.
for f in stop0-inside stop0-after stop1-inside stop1-after; do
    tr -d '\r' <"$tmp/$f.log" | tr '\n' '\r' >"$tmp/$f-cr.log"
done
# A comment that only quotes the messages is no fault.
{ cat "$frdm"; printf '# us=12%s\n' "${stops[@]}"; } >"$tmp/quoted.log"

# READY lines of the wrong board: instead of the right ones, or as well.
sed 's/^READY .*/READY board=m5stack-core-basic backend=floating-point/' "$frdm" >"$tmp/frdmasm5.log"
sed 's/^READY .*/READY frdm-mcxa153/' "$m5" >"$tmp/m5asfrdm.log"
{ cat "$frdm"; echo 'READY board=m5stack-core-basic backend=floating-point'; } >"$tmp/readyend.log"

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

# ------------------------------------- built logs (SYNTHETIC: invented values)
syn() { echo '# SYNTHETIC: invented values, not measurements'; }
# rep <n> <value>: the value n times.
rep() {
    local k=$1
    while ((k--)); do printf '%s ' "$2"; done
}
# frdm <k_scn> <off|on> <fnv> <kept cycles>...: warm-up (stack 999), runs, END.
frdm() {
    local s=$1 w=$2 fnv=$3 i=0 c st
    shift 3
    for c in 999999 "$@"; do
        st=100
        [ "$i" = 0 ] && st=999
        echo "RUN scn=$s ${s#k_}=$w i=$i cycles=$c stack=$st fnv=$fnv lit=0"
        i=$((i + 1))
    done
    echo "END n=$i"
}
# m5b <k_scn> <platform> <renderer> <fnv> <kept us>...
m5b() {
    local s=$1 p=$2 r=$3 fnv=$4 i=0 c
    shift 4
    for c in 999999 "$@"; do
        echo "RUN scn=$s platform=$p renderer=$r i=$i us=$c fnv=$fnv"
        i=$((i + 1))
    done
    echo "END n=$i"
}
# The usual block: k_sqrt off, 20 kept runs of 1000.
# shellcheck disable=SC2046 # rep prints one argument per value.
good() { frdm k_sqrt off 00000001 $(rep 20 1000); }
noend() { good | sed '$d'; }

# shellcheck disable=SC2046
{
    { syn; good; } >"$tmp/g-stack.log"
    { syn; frdm k_rect off 00000001 $(rep 19 1000); } >"$tmp/g-rect19.log"
    { syn; frdm k_line off 00000001 $(rep 19 1000); } >"$tmp/g-line19.log"
    { syn; printf 'ERR unknown command\nEND\n'; good; } >"$tmp/g-errend.log"
    { syn; echo 'ERR bad value'; noend; frdm k_sqrt on 00000002 $(rep 20 500); } >"$tmp/g-erronce.log"
    { syn; good | sed '/ i=3 /a ERR uart'; frdm k_sqrt on 00000002 $(rep 20 500); } >"$tmp/g-errblock.log"
    { syn; good | sed 's/^END n=21$/END n=2/'; } >"$tmp/g-endlow.log"
    { syn; good | sed 's/ i=20 / i=21 /'; } >"$tmp/g-gap.log"
    { syn; good | sed 's/ i=5 / i=4 /'; } >"$tmp/g-twice.log"
    { syn; noend | head -n 12; frdm k_sqrt on 00000001 $(rep 20 1000) | sed '1,12d'; } >"$tmp/g-merge.log"
    { syn; noend | head -n 5; good; } >"$tmp/g-restart.log"
    { syn; good | sed '/ i=0 /s/fnv=00000001/fnv=00000002/'; } >"$tmp/g-warmfnv.log"
    { syn; good | sed '/ i=3 /i RUN scn=k_sqrt sqrt=off i=3'; } >"$tmp/g-fragment.log"
    { syn; good | sed 's/fnv=00000001/fnv=1/'; } >"$tmp/g-fnvshort.log"
    { syn; good | sed 's/fnv=00000001/fnv=0000000g/'; } >"$tmp/g-fnvhex.log"
    { syn; good | sed '/ i=5 /s/ lit=0$//'; } >"$tmp/g-nolit.log"
    { syn; echo 'ERR x'; echo 'RUN scn=sqrt sqrt=off i=0 cycles=1 stack=1 fnv=00000001 lit=0'; good; } >"$tmp/g-badscn.log"
    { syn; echo 'ERR x'; echo 'RUN scn=k_sqrt sqrt=of i=0 cycles=1 stack=1 fnv=00000001 lit=0'; good; } >"$tmp/g-badsw.log"
    {
        syn
        echo 'ERR x'
        echo 'RUN scn=k_sqrt platform=mat renderer=none i=0 us=1 fnv=00000001'
        m5b k_sqrt math none 00000001 $(rep 20 1000)
    } >"$tmp/g-badplat.log"
    { syn; noend; echo 'PANIC at src/main.rs'; } >"$tmp/g-panic.log"
    { syn; noend; } >"$tmp/g-split1.log"
    { syn; echo 'END n=21'; } >"$tmp/g-split2.log"
    { syn; frdm k_sqrt off 00000001 $(rep 10 900) 1000 $(rep 10 1100); } >"$tmp/g-odd.log"
    { syn; frdm k_sqrt off 00000001 $(rep 20 20000); frdm k_sqrt on 00000002 $(rep 20 19002); } >"$tmp/g-499.log"
    {
        syn
        frdm k_sqrt off 00000001 $(rep 10 950) $(rep 10 1050)
        frdm k_sqrt on 00000002 $(rep 20 900)
    } >"$tmp/g-refspread.log"
    {
        syn
        frdm k_sqrt off 00000001 $(rep 10 970) $(rep 10 1030)
        frdm k_sqrt on 00000002 $(rep 10 870) $(rep 10 930)
    } >"$tmp/g-twospreads.log"
    {
        syn
        m5b k_line math none aaaaaaaa $(rep 20 1000)
        m5b k_line generic none bbbbbbbb $(rep 20 500)
    } >"$tmp/g-genline.log"
    {
        syn
        m5b k_line math none aaaaaaaa $(rep 20 1000)
        m5b k_line - tft bbbbbbbb $(rep 20 500)
    } >"$tmp/g-tftline.log"
    {
        syn
        m5b k_sqrt math none 00000001 $(rep 20 1000)
        m5b k_sqrt native none 00000002 $(rep 20 500)
        good
    } >"$tmp/g-frdmhalf.log"
    {
        syn
        good
        frdm k_sqrt on 00000002 $(rep 20 500)
        m5b k_sqrt math none 00000001 $(rep 20 1000)
        m5b k_sqrt native none 00000002 $(rep 20 990)
    } >"$tmp/g-frdmonly.log"
    # Both boards: k_rect differs on the M5 only, k_line nowhere.
    {
        syn
        for s in k_line k_rect; do
            frdm "$s" off aaaaaaaa $(rep 20 1000)
            frdm "$s" on aaaaaaaa $(rep 20 500)
            m5b "$s" math none aaaaaaaa $(rep 20 1000)
        done
        m5b k_line native none aaaaaaaa $(rep 20 500)
        m5b k_rect native none bbbbbbbb $(rep 20 500)
    } >"$tmp/g-pixels.log"
    # Valid reruns: the checksum changes for k_rect on, not for k_rect off.
    {
        syn
        frdm k_rect off aaaaaaaa $(rep 20 1000)
        frdm k_rect on bbbbbbbb $(rep 20 500)
        frdm k_rect off aaaaaaaa $(rep 20 1000)
        frdm k_rect on aaaaaaaa $(rep 20 500)
    } >"$tmp/g-fnvrerun.log"
}
# Broken RUN lines. The space in "9 0" stands for a damaged digit.
# shellcheck disable=SC2046
{
    { syn; good | sed '/ i=7 /s/cycles=1000 /cycles=9 0 /'; } >"$tmp/s-digit.log"
    { syn; good | sed '/ i=0 /s/cycles=999999 /cycles=9 9999 /'; } >"$tmp/s-warmup.log"
    { syn; good | sed '/ i=20 /s/$/ 0 /'; } >"$tmp/s-last.log"
    { syn; good | sed '/ i=7 /s/^RUN scn=/RUN  scn=/'; } >"$tmp/s-spaces.log"
    { syn; good | sed '/ i=7 /s/^RUN scn=/RUN sc =/'; } >"$tmp/s-key.log"
    { syn; good | sed '/ i=7 /s/fnv=00000001/fnv=0000.001/'; } >"$tmp/s-char.log"
    { syn; echo 'RUN scn=k_sqrt sqrt=off i 0'; good; } >"$tmp/s-before.log"
    { syn; m5b k_sqrt math none 00000001 $(rep 20 1000) | sed '/ i=7 /s/us=1000 /us=1 00 /'; } >"$tmp/s-m5.log"
    { syn; good | sed '/ i=0 /s/lit=0$/lit=30/'; } >"$tmp/l-warmup.log"
    { syn; good | sed '/ i=7 /s/lit=0$/lit=30/'; } >"$tmp/l-kept.log"
}
# Long blocks: <runs> RUN lines of k_sqrt off with rising run numbers and
# falling times, the slowest order to sort.
long() {
    awk -v n="$1" 'BEGIN {
        for (i = 0; i < n; i++)
            printf "RUN scn=k_sqrt sqrt=off i=%d cycles=%d stack=100 fnv=00000001 lit=0\n", i, 100000 - i
        printf "END n=%d\n", n
    }'
}
{ syn; long 1000; long 1001; } >"$tmp/long.log"
{ syn; long 50000; } >"$tmp/huge.log"

# Refused reruns after the full log. lit differs: refused. ERR: refused.
# shellcheck disable=SC2046
{
    bad_sqrt() { frdm k_sqrt off 00000001 $(rep 20 1000) | sed '/ i=7 /s/lit=0$/lit=9/'; }
    bad_line() { grep '^RUN scn=line \|^END n=' "$frdm" | grep -B5 '^END n=5' | sed '/ i=1 /a ERR uart'; }
    { cat "$frdm"; syn; bad_sqrt; } >"$tmp/p-kernel.log"
    { cat "$frdm"; syn; bad_line; } >"$tmp/p-chart.log"
    # The k_sqrt rerun is repaired, the line rerun is not.
    { cat "$tmp/p-kernel.log"; bad_line; frdm k_sqrt off 00000001 $(rep 20 2000); } >"$tmp/p-one.log"
    { cat "$tmp/p-kernel.log"; frdm k_sqrt off 00000001 $(rep 20 2000); } >"$tmp/p-cleared.log"
}

grep -v '^RUN scn=pie ' "$frdm" >"$tmp/g-nopie.log"
sed '/scn=k_sqrt .*sqrt=off /s/cycles=[0-9]*/cycles=0/' "$frdm" >"$tmp/g-zeroref.log"
# A chart rerun with another checksum, after a run that failed as a whole.
{
    cat "$frdm" "$frdmfail"
    grep '^RUN scn=line \|^END n=' "$frdm" | grep -B5 '^END n=5' | sed 's/fnv=0072c9ca/fnv=0072c9cb/'
} >"$tmp/g-failfnv.log"

# Numbers that lost a digit, and times that no run can have.
on5='/scn=k_sqrt .*sqrt=on .* i=5 /'
sed "${on5}s/cycles=\\([0-9]*\\)[0-9] /cycles=\\1 /" "$frdm" >"$tmp/digit.log"
sed "${on5}s/cycles=[0-9]*/cycles=0/" "$frdm" >"$tmp/zero.log"
sed "${on5}s/cycles=[0-9]*/cycles=4294967296/" "$frdm" >"$tmp/overflow.log"
# A chart block that is too short.
{ cat "$frdm"; grep 'RUN scn=line .* i=[01] ' "$frdm"; echo 'END n=2'; } >"$tmp/short.log"
# A second boot with another math backend; a second log without RUN lines.
{ cat "$frdm"; echo 'READY board=frdm-mcxa153 backend=libm-math'; } >"$tmp/backends.log"
: >"$tmp/empty.log"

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
    has "table head" '| Board | Scenario | Switch | Value | N | Median us | Min us | Spread | fnv | Label read on the panel |'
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

    # ------------------------------------------------------------ single rules
    # gap <log> <wanted exit> <fixed string of the output>
    gap() {
        run "gap $1" "$2" "${t[@]}" "$tmp/g-$1.log"
        has "gap $1" "$3"
    }
    off20='| FRDM-MCXA153 | k_sqrt | sqrt | off | 20 | 1000 | 1000 | 0 | 100 |'
    gap stack 1 "$off20"
    gap rect19 1 'refused FRDM-MCXA153 k_rect off at '
    has "gap rect19 reason" 'only 19 kept runs, a kernel block needs 20'
    gap line19 1 'refused FRDM-MCXA153 k_line off at '
    has "gap line19 reason" 'only 19 kept runs, a kernel block needs 20'
    gap errend 1 "$off20"
    gap erronce 1 '| FRDM-MCXA153 | k_sqrt | sqrt | on | 20 | 500 |'
    gap errblock 1 '| FRDM-MCXA153 | k_sqrt | sqrt | on | 20 | 500 |'
    has "gap errblock refuses its own block" '- no valid block: FRDM-MCXA153 k_sqrt off: refused, it has an ERR line'
    gap endlow 1 'END n=2 but 21 RUN lines'
    gap gap 1 'the run numbers are not 0..20'
    gap twice 1 '- no valid block: FRDM-MCXA153 k_sqrt off: refused'
    gap merge 1 '- no valid block: FRDM-MCXA153 k_sqrt off: refused'
    gap restart 1 "$off20"
    gap warmfnv 1 'the checksum changes within the block (00000002, 00000001)'
    gap fragment 1 'refused FRDM-MCXA153 k_sqrt off at '
    gap fnvshort 1 'not enough data: no RUN scn= line in the logs'
    gap fnvhex 1 'not enough data: no RUN scn= line in the logs'
    gap nolit 1 'damaged RUN line'
    gap badscn 1 'refused FRDM-MCXA153 k_sqrt off at '
    gap badsw 1 'refused FRDM-MCXA153 k_sqrt off at '
    gap badplat 1 'refused M5Stack k_sqrt math at '
    gap panic 1 'the firmware panicked'
    run "gap split" 1 "${t[@]}" "$tmp/g-split1.log" "$tmp/g-split2.log"
    has "gap split" 'END n= is missing'
    gap odd 1 '| FRDM-MCXA153 | k_sqrt | sqrt | off | 21 | 1000 | 900 | 200 |'
    gap 499 1 '- remove: FRDM-MCXA153 k_sqrt CortexM4Platform vs off: gain 4.99%'
    gap refspread 1 '- remove: FRDM-MCXA153 k_sqrt CortexM4Platform vs off: gain 10.00% (median ref 1000, opt 900; spread ref 100, opt 0; N 20/20); gain not larger than the spread'
    gap twospreads 1 '- keep: FRDM-MCXA153 k_sqrt CortexM4Platform vs off: gain 10.00%'
    gap zeroref 1 '- not enough data: FRDM-MCXA153 k_sqrt CortexM4Platform vs off: reference "k_sqrt off" missing'
    gap nopie 1 '- no valid block: FRDM-MCXA153 pie: not in the logs'
    gap genline 1 '- remove: M5Stack k_line GenericPlatform vs math: gain 50.00% (median ref 1000, opt 500; spread ref 0, opt 0; N 20/20); CORRECTNESS FAILURE'
    gap tftline 1 '- remove: M5Stack k_line TFTRenderer vs renderer=none platform=math: gain 50.00% (median ref 1000, opt 500; spread ref 0, opt 0; N 20/20); CORRECTNESS FAILURE'
    gap frdmhalf 1 '- not enough data: k_sqrt: FRDM CortexM4Platform not enough data, M5 ESP32Platform keep'
    gap frdmonly 1 '- keep: k_sqrt: FRDM CortexM4Platform keep, M5 ESP32Platform remove: keep for the FRDM-MCXA153 only'

    # ----------------------------------------- unproven correctness is carried
    # whole <name> <line>: a line of the last output is exactly this.
    whole() {
        if grep -qxF -- "$2" "$tmp/out"; then
            pass "$1"
        else
            fail "$1: no line equal to '$2'"
        fi
    }
    bits='; note: fnv hashes result bits, correctness is not decided by the log'
    pixels='; note: M5 fnv differs, not a failure by itself: check the pixels (1 px allowed)'
    run "both boards notes" 0 "${t[@]}" "$frdm" "$m5"
    whole "both: sqrt is unproven" "- keep: k_sqrt: FRDM CortexM4Platform keep, M5 ESP32Platform keep: passes on both boards$bits"
    whole "both: sin is unproven" "- remove: k_sin: FRDM CortexM4Platform remove, M5 ESP32Platform remove: fails on both boards$bits"
    whole "both: cos is unproven" "- keep: k_cos: FRDM CortexM4Platform remove, M5 ESP32Platform keep: keep for the M5Stack only, fails on the other board$bits"
    whole "both: line asks for pixels" "- keep: k_line: FRDM CortexM4Platform keep, M5 ESP32Platform keep: passes on both boards$pixels"
    run "both boards, pixels" 1 "${t[@]}" "$tmp/g-pixels.log"
    whole "both: rect asks for pixels" "- keep: k_rect: FRDM CortexM4Platform keep, M5 ESP32Platform keep: passes on both boards$pixels"
    whole "both: equal fnv has no note" '- keep: k_line: FRDM CortexM4Platform keep, M5 ESP32Platform keep: passes on both boards'
    run "both boards, one side without data" 1 "${t[@]}" "$tmp/g-frdmhalf.log"
    whole "both: the note of the side with data" "- not enough data: k_sqrt: FRDM CortexM4Platform not enough data, M5 ESP32Platform keep: a board has no result$bits"
    whole "both: no data, no note" '- not enough data: k_sin: FRDM CortexM4Platform not enough data, M5 ESP32Platform not enough data: a board has no result'

    # ------------------------------------------ reruns with another checksum
    run "rerun with another checksum" 1 "${t[@]}" "$tmp/g-fnvrerun.log"
    whole "the earlier checksum is said" "- rerun FRDM-MCXA153 k_rect on: using the last valid block, at $tmp/g-fnvrerun.log:68 (not $tmp/g-fnvrerun.log:24); the earlier block at $tmp/g-fnvrerun.log:24 had a different checksum (bbbbbbbb, now aaaaaaaa)"
    whole "same checksum, plain note" "- rerun FRDM-MCXA153 k_rect off: using the last valid block, at $tmp/g-fnvrerun.log:46 (not $tmp/g-fnvrerun.log:2)"
    has "the rerun decides" '- keep: FRDM-MCXA153 k_rect CortexM4Platform vs off: gain 50.00%'
    run "other checksum after a failed run" 0 "${t[@]}" "$tmp/g-failfnv.log"
    has "said after a failed run" 'had a different checksum (0072c9ca, now 0072c9cb)'

    # -------------------------------------------------------- broken RUN lines
    why='damaged RUN line (not key=value fields) at '
    # broken <name>: the only block of s-<name>.log is refused for the line.
    broken() {
        run "broken $1" 1 "${t[@]}" "$tmp/s-$1.log"
        has "broken $1: block and reason" "- refused FRDM-MCXA153 k_sqrt off at "
        has "broken $1: reason" "$why$tmp/s-$1.log:"
        has "broken $1: no row" '| FRDM-MCXA153 | k_sqrt | sqrt | off |  |  |  |  |  |  |  |'
    }
    for x in digit warmup last spaces key char; do broken "$x"; done
    run "broken M5" 1 "${t[@]}" "$tmp/s-m5.log"
    has "broken M5: block and reason" "- refused M5Stack k_sqrt math at $tmp/s-m5.log:2: $why"
    # A broken line before a complete block is not part of it.
    run "broken line before a block" 1 "${t[@]}" "$tmp/s-before.log"
    has "it is noted" "- ignored $why$tmp/s-before.log:2"
    has "the complete block stays" "$off20"

    # ------------------------------------------------------------- lit changes
    run "lit of the warm-up" 1 "${t[@]}" "$tmp/l-warmup.log"
    has "lit of the warm-up: refused" "- refused FRDM-MCXA153 k_sqrt off at $tmp/l-warmup.log:2: the lit value changes within the block (30, 0)"
    run "lit of a kept run" 1 "${t[@]}" "$tmp/l-kept.log"
    has "lit of a kept run: refused" "- refused FRDM-MCXA153 k_sqrt off at $tmp/l-kept.log:2: the lit value changes within the block (0, 30)"

    # -------------------------------------------------------------- run limit
    over='it has more than 1000 RUN lines, the limit of run <n>'
    run "1000 then 1001 runs" 1 "${t[@]}" "$tmp/long.log"
    has "1001 runs are refused" "- refused FRDM-MCXA153 k_sqrt off at $tmp/long.log:1003: $over"
    has "1000 runs are used" '| FRDM-MCXA153 | k_sqrt | sqrt | off | 999 | 99500 | 99001 | 998 | 100 |'
    run "50000 runs within 10 s" 1 timeout 10 "${t[@]}" "$tmp/huge.log"
    has "50000 runs: refused" "- refused FRDM-MCXA153 k_sqrt off at $tmp/huge.log:2: $over"

    # ------------------------------------------------------ refused reruns
    run "refused kernel rerun" 1 "${t[@]}" "$tmp/p-kernel.log"
    has "older kernel block is used" '| FRDM-MCXA153 | k_sqrt | sqrt | off | 24 | 2011.5 |'
    has "older kernel block is said" 'rerun FRDM-MCXA153 k_sqrt off: using the last valid block'
    run "refused chart rerun" 1 "${t[@]}" "$tmp/p-chart.log"
    has "older chart block is said" 'rerun FRDM-MCXA153 line: using the last valid block'
    run "one of two reruns repaired" 1 "${t[@]}" "$tmp/p-one.log"
    has "the repaired one decides" '| FRDM-MCXA153 | k_sqrt | sqrt | off | 20 | 2000 |'
    run "refused rerun repaired" 0 "${t[@]}" "$tmp/p-cleared.log"
    has "the refusal stays in the notes" 'the lit value changes within the block (0, 9)'

    # ----------------------------------------------- a fault outside a block
    run "PANIC after all blocks" 1 "${t[@]}" "$tmp/panicend.log"
    has "PANIC after all blocks: warning" '- WARNING: the firmware panicked at '
    run "M5 PANIC after all blocks" 1 "${t[@]}" "$tmp/m5panicend.log"
    run "HARDFAULT after all blocks" 1 "${t[@]}" "$tmp/faultend.log"
    has "HARDFAULT after all blocks: warning" '- WARNING: the firmware hit a hard fault at '
    run "PANIC before all blocks" 1 "${t[@]}" "$tmp/panicfirst.log"
    run "probe-rs exit after all blocks" 1 "${t[@]}" "$tmp/exitedend.log"
    has "probe-rs exit after all blocks: warning" '- WARNING: probe-rs stopped the firmware at '
    run "probe-rs lockup after all blocks" 1 "${t[@]}" "$tmp/lockupend.log"
    has "probe-rs lockup after all blocks: warning" '- WARNING: probe-rs stopped the firmware at '
    run "PANIC glued to a cut line" 1 "${t[@]}" "$tmp/gluedend.log"
    has "PANIC glued to a cut line: warning" '- WARNING: the firmware panicked at '
    run "PANIC glued to a cut line, bare CR" 1 "${t[@]}" "$tmp/gluedcr.log"
    has "PANIC glued to a cut line, bare CR: warning" '- WARNING: the firmware panicked at '
    for c in stop0 stop1 cutrun0 cutrun1 cutrun2 stop0-cr stop1-cr; do
        case $c in
        *-cr) inside=$tmp/${c%-cr}-inside-cr.log after=$tmp/${c%-cr}-after-cr.log ;;
        *) inside=$tmp/$c-inside.log after=$tmp/$c-after.log ;;
        esac
        run "glued probe-rs $c inside a block" 1 "${t[@]}" "$inside"
        has "glued probe-rs $c inside a block: refused" ': probe-rs stopped the firmware'
        run "glued probe-rs $c after the last END" 1 "${t[@]}" "$after"
        has "glued probe-rs $c after the last END: warning" '- WARNING: probe-rs stopped the firmware at '
    done
    run "comment quoting the probe-rs messages" 0 "${t[@]}" "$tmp/quoted.log"
    hasnt "comment quoting the probe-rs messages: no fault" 'probe-rs stopped'

    # ------------------------------------------------- READY of another board
    run "FRDM blocks after an M5 READY" 1 "${t[@]}" "$tmp/frdmasm5.log"
    has "FRDM blocks after an M5 READY: reason" 'the READY line before it is of another board'
    run "M5 blocks after an FRDM READY" 1 "${t[@]}" "$tmp/m5asfrdm.log"
    has "M5 blocks after an FRDM READY: reason" 'the READY line before it is of another board'
    run "READY of a board without RUN lines" 1 "${t[@]}" "$tmp/readyend.log"
    has "READY of a board without RUN lines: warning" 'but no RUN scn= line of that board'

    # ------------------------------------------------- damage that looks valid
    run "a time lost a digit" 0 "${t[@]}" "$tmp/digit.log"
    has "a time lost a digit: warning" 'a time is less than half or more than twice the median'
    run "a time of 0" 1 "${t[@]}" "$tmp/zero.log"
    has "a time of 0: reason" 'impossible time 0'
    run "a time above 32 bits" 1 "${t[@]}" "$tmp/overflow.log"
    has "a time above 32 bits: reason" 'impossible time 4294967296'
    run "a short chart block" 0 "${t[@]}" "$tmp/short.log"
    has "a short chart block: warning" 'has only 1 kept runs, the guide asks for "run 5"'
    run "two math backends" 1 "${t[@]}" "$tmp/backends.log"
    has "two math backends: warning" '- WARNING: math backend libm-math at '
    run "an empty second log" 1 "${t[@]}" "$frdm" "$tmp/empty.log"
    has "an empty second log: warning" 'empty.log has no RUN scn= line'
    run "the good log again" 0 "${t[@]}" "$frdm"
    has "the math backend is named" 'Math backend: micromath'
    hasnt "no warning for the good log" 'WARNING'

    # Every awk prints the same report.
    "${t[@]}" "$frdm" "$m5" >"$tmp/this"
    "${t[@]}" "$frdmfail" "$m5fail" >>"$tmp/this" || true
    "${t[@]}" "$tmp/frdmnoscn.log" "$hardfault" >>"$tmp/this" || true
    "${t[@]}" "$tmp/g-pixels.log" "$tmp/g-fnvrerun.log" >>"$tmp/this" || true
    "${t[@]}" "$tmp/g-failfnv.log" >>"$tmp/this" || true
    for x in digit warmup spaces before m5; do
        "${t[@]}" "$tmp/s-$x.log" >>"$tmp/this" || true
    done
    "${t[@]}" "$tmp/l-warmup.log" >>"$tmp/this" || true
    "${t[@]}" "$tmp/long.log" >>"$tmp/this" || true
    "${t[@]}" "$tmp/p-one.log" >>"$tmp/this" || true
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
