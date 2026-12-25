#!/usr/bin/env bash
# Proves on small synthetic logs that compare.sh accepts equal outputs and
# fails on every kind of difference it promises to find.
#
#   tests/no-std-run/compare-selftest.sh
set -euo pipefail

here=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
tmp=$(mktemp -d "${TMPDIR:-/tmp}/compare-selftest.XXXXXX")
trap 'rm -rf "$tmp"' EXIT

fails=0
# expect <name> <wanted exit status> <line the output must contain> <args...>
expect() {
    local name=$1 want=$2 line=$3 rc=0
    shift 3
    "$here/compare.sh" "$@" >"$tmp/out" 2>&1 || rc=$?
    if [ "$rc" -eq "$want" ] && grep -qxF -- "$line" "$tmp/out"; then
        echo "ok   $name"
    else
        echo "FAIL $name: exit $rc, wanted $want and the line: $line"
        sed 's/^/     | /' "$tmp/out"
        fails=$((fails + 1))
    fi
}

good=$tmp/good
cat >"$good" <<'EOF'
BEGIN backend=libm-math
RUN name=line_a ok=1 sum=0123abcd lit=77
RUN name=pie_b ok=1 sum=89abcdef lit=1200
RUN name=ring_c ok=1 sum=00000001 lit=-
END count=3
EOF

# changed <file> <sed script>: the good log with an edit; fails if the edit
# changes nothing.
changed() {
    sed "$2" "$good" >"$tmp/$1"
    if cmp -s "$good" "$tmp/$1"; then
        echo "FAIL the edit for $1 changed nothing"
        fails=$((fails + 1))
    fi
}

# ---------------------------------------------------------------- accepted
expect "equal outputs" 0 "== all 3 scenarios match" "$good" "$good"
expect "a scenario prints MATCH" 0 "MATCH pie_b ok=1 sum=89abcdef lit=1200" "$good" "$good"
expect "BEGIN prints MATCH" 0 "MATCH BEGIN backend=libm-math" "$good" "$good"
expect "END prints MATCH" 0 "MATCH END count=3" "$good" "$good"
{
    echo "qemu-system-arm: warning: some message"
    sed 's/$/\r/' "$good"
} >"$tmp/noise"
expect "CR line ends and emulator messages" 0 "== all 3 scenarios match" "$tmp/noise" "$good"

# ----------------------------------------------------------- changed fields
changed sum 's/89abcdef/89abcdee/'
expect "changed sum" 1 \
    "DIFF pie_b: target: ok=1 sum=89abcdee lit=1200 host: ok=1 sum=89abcdef lit=1200" "$tmp/sum" "$good"
expect "the other scenarios still match" 1 "MATCH line_a ok=1 sum=0123abcd lit=77" "$tmp/sum" "$good"
changed lit 's/lit=77/lit=78/'
expect "changed lit" 1 \
    "DIFF line_a: target: ok=1 sum=0123abcd lit=78 host: ok=1 sum=0123abcd lit=77" "$tmp/lit" "$good"
changed dash 's/lit=-/lit=0/'
expect "lit=0 instead of lit=-" 1 \
    "DIFF ring_c: target: ok=1 sum=00000001 lit=0 host: ok=1 sum=00000001 lit=-" "$tmp/dash" "$good"
changed backend 's/libm-math/fixed-point/'
expect "changed backend" 1 "DIFF BEGIN backend: target=fixed-point host=libm-math" "$tmp/backend" "$good"

# --------------------------------------------------------------------- ok=0
changed ok0 '/pie_b/s/ok=1/ok=0/'
expect "ok=0 on the target" 1 \
    "DIFF pie_b: target: ok=0 sum=89abcdef lit=1200 host: ok=1 sum=89abcdef lit=1200" "$tmp/ok0" "$good"
expect "ok=0 on both sides" 1 "DIFF pie_b: failed on both sides: ok=0 sum=89abcdef lit=1200" \
    "$tmp/ok0" "$tmp/ok0"

# -------------------------------------- missing, extra, duplicate scenarios
changed missing '/pie_b/d; s/count=3/count=2/'
expect "missing scenario" 1 \
    "DIFF pie_b: missing in the target output (host: ok=1 sum=89abcdef lit=1200)" "$tmp/missing" "$good"
expect "missing scenario changes the count" 1 "DIFF END count: target=2 host=3" "$tmp/missing" "$good"
expect "extra scenario" 1 \
    "DIFF pie_b: not in the host output (target: ok=1 sum=89abcdef lit=1200)" "$good" "$tmp/missing"
changed duplicate '/pie_b/p; s/count=3/count=4/'
expect "duplicate scenario" 1 "DIFF target: duplicate scenario pie_b" "$tmp/duplicate" "$good"
expect "duplicate scenario on both sides" 1 "DIFF host: duplicate scenario pie_b" \
    "$tmp/duplicate" "$tmp/duplicate"

# --------------------------------------------------------- BEGIN, END, count
changed nobegin '/^BEGIN/d'
expect "missing BEGIN" 1 "DIFF target: no BEGIN line" "$tmp/nobegin" "$good"
expect "missing BEGIN on both sides" 1 "DIFF host: no BEGIN line" "$tmp/nobegin" "$tmp/nobegin"
changed twobegin '/^BEGIN/p'
expect "repeated BEGIN" 1 "DIFF target: more than one BEGIN line" "$tmp/twobegin" "$good"
changed latebegin '1{h;d}; /line_a/G'
expect "BEGIN after a scenario" 1 "DIFF target: BEGIN is not the first line" "$tmp/latebegin" "$good"
changed noend '/^END/d'
expect "missing END (timeout)" 1 "DIFF target: no END line" "$tmp/noend" "$good"
expect "missing END on both sides" 1 "DIFF host: no END line" "$tmp/noend" "$tmp/noend"
changed twoend '/^END/p'
expect "repeated END" 1 "DIFF target: more than one END line" "$tmp/twoend" "$good"
changed earlyend '/ring_c/{h;d}; /^END/{s/3/2/;G}'
expect "a scenario after END" 1 "DIFF target: ring_c comes after END" "$tmp/earlyend" "$good"
# Nothing else is wrong with these two files, so only that message can fail them.
expect "a scenario after END on both sides" 1 "DIFF target: ring_c comes after END" \
    "$tmp/earlyend" "$tmp/earlyend"
changed count 's/count=3/count=4/'
expect "wrong count" 1 "DIFF target: END count=4, but 3 RUN lines" "$tmp/count" "$good"
expect "wrong count on both sides" 1 "DIFF host: END count=4, but 3 RUN lines" "$tmp/count" "$tmp/count"

# --------------------------------------- panic, malformed lines, no scenario
changed panic '/ring_c/s/.*/PANIC/; /^END/d'
expect "panic" 1 "DIFF target: panic: PANIC" "$tmp/panic" "$good"
changed paniclast '/^END/a PANIC in the exit code'
expect "panic after END" 1 "DIFF target: panic: PANIC in the exit code" "$tmp/paniclast" "$good"
expect "panic on both sides" 1 "DIFF host: panic: PANIC in the exit code" \
    "$tmp/paniclast" "$tmp/paniclast"
changed malformed 's/sum=0123abcd/sum=123abcd/'
expect "malformed line on both sides" 1 \
    "DIFF host: malformed line: RUN name=line_a ok=1 sum=123abcd lit=77" "$tmp/malformed" "$tmp/malformed"
{
    cat "$good"
    echo "RUN name=late ok=1 sum=12"
} >"$tmp/extra"
expect "malformed line after complete output" 1 \
    "DIFF target: malformed line: RUN name=late ok=1 sum=12" "$tmp/extra" "$good"
changed cut '/ring_c/s/ sum.*//; /^END/d'
expect "output cut off inside a line" 1 "DIFF target: malformed line: RUN name=ring_c ok=1" \
    "$tmp/cut" "$good"
changed zero '/^RUN/d; s/count=3/count=0/'
expect "no scenarios on either side" 1 "DIFF target: no scenarios" "$tmp/zero" "$tmp/zero"
: >"$tmp/empty"
expect "empty files" 1 "DIFF host: no scenarios" "$tmp/empty" "$tmp/empty"

# ------------------------------------------------------- required scenarios
# aa_x is not in the log: its line is for another backend than the log's.
printf 'line_a\n\npie_b libm-math\naa_x floating-point\nring_c' >"$tmp/required"
expect "required scenarios are there" 0 "== all 3 scenarios match" "$good" "$good" "$tmp/required"
expect "a required scenario is missing on both sides" 1 \
    "DIFF pie_b: required, but not in the host output" "$tmp/missing" "$tmp/missing" "$tmp/required"
sed 's/$/\r/' "$tmp/required" >"$tmp/required-crlf"
expect "a list with CR line ends" 1 \
    "DIFF pie_b: required, but not in the host output" \
    "$tmp/missing" "$tmp/missing" "$tmp/required-crlf"
echo "line_a libm_math" >"$tmp/required-typo"
expect "an unknown backend in the list" 1 \
    "DIFF line_a: required for an unknown backend: libm_math" "$good" "$good" "$tmp/required-typo"
expect "an empty list of required scenarios" 1 "DIFF $tmp/empty names no scenario" \
    "$good" "$good" "$tmp/empty"

# -------------------------------------------------------------------- usage
expect "one argument" 2 "usage: $here/compare.sh <target-output> <host-output> [<required>]" "$good"
expect "unreadable file" 2 "compare.sh: cannot read $tmp/none" "$tmp/none" "$good"
expect "unreadable list" 2 "compare.sh: cannot read $tmp/none" "$good" "$good" "$tmp/none"

if [ "$fails" -ne 0 ]; then
    echo "== $fails check(s) failed"
    exit 1
fi
echo "== all checks passed"
