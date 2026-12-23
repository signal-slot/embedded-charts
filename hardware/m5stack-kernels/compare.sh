#!/usr/bin/env bash
# Compares the kernel checksums (fnv=) in a serial log of the
# hardware/m5stack-core-basic firmware with expected.txt. us= is never compared.
#
#   hardware/m5stack-kernels/compare.sh <serial log>
#
# Exit codes: 0 all variants present and equal; 1 a variant differs, is missing
# or is not in expected.txt; 2 wrong arguments, an unreadable file, or a log
# whose READY line names another math backend than floating-point.
set -euo pipefail

prog=${0##*/}
here=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
expected=$here/expected.txt

die() {
    printf '%s: %s\n' "$prog" "$1" >&2
    exit 2
}

[ $# -eq 1 ] || die "usage: $prog <serial log>"
log=$1
if [ ! -r "$expected" ] || ! grep -q '^scn=' "$expected"; then
    die "cannot read $expected"
fi
if [ -d "$log" ] || [ ! -r "$log" ]; then
    die "cannot read the log '$log'"
fi

# The log is untrusted: awk only compares its fields as strings, and what is
# echoed from it is reduced to a few harmless characters.
tr -d '\r\000' <"$log" | LC_ALL=C awk -v prog="$prog" '
function clean(s) {
    gsub(/[^A-Za-z0-9_.-]/, "?", s)
    return substr(s, 1, 32)
}
function parse(    i, eq) {
    split("", f)
    for (i = 1; i <= NF; i++) {
        eq = index($i, "=")
        if (eq > 1) f[substr($i, 1, eq - 1)] = substr($i, eq + 1)
    }
}
# expected.txt
FNR == NR {
    if ($0 ~ /^scn=/) {
        parse()
        k = f["scn"] " " f["platform"] " " f["renderer"]
        order[++n] = k
        want[k] = f["fnv"]
    }
    next
}
# Boot noise may precede READY on its line.
match($0, /READY board=[^ ]* backend=[^ ]*/) {
    b = substr($0, RSTART, RLENGTH)
    sub(/.* backend=/, "", b)
    ready = 1
    if (b != "floating-point") other = clean(b)
}
$1 == "RUN" {
    parse()
    if (index(f["scn"], "k_") != 1) next
    k = f["scn"] " " f["platform"] " " f["renderer"]
    if (!(k in want)) k = clean(f["scn"]) " " clean(f["platform"]) " " clean(f["renderer"])
    runs[k]++
    if (!(k in want)) {
        if (!(k in unknown)) { unknown[k] = 1; extra[++nextra] = k }
    } else if (f["fnv"] "" != want[k] "") {
        differ[k]++
        got[k] = (f["fnv"] == "") ? "(none)" : clean(f["fnv"])
    }
}
function label(k,    p) {
    split(k, p, " ")
    return "scn=" p[1] " platform=" p[2] " renderer=" p[3]
}
END {
    if (other != "") {
        printf "%s: the log is from backend=%s; expected.txt holds floating-point values only\n", prog, other | "cat >&2"
        exit 2
    }
    if (!ready)
        printf "%s: warning: no READY line, assuming backend=floating-point\n", prog | "cat >&2"
    for (i = 1; i <= n; i++) {
        k = order[i]
        if (!(k in runs)) { print "MISSING " label(k); bad++; missing++ }
        else if (k in differ) {
            printf "DIFF %s fnv=%s expected=%s (%d of %d runs differ)\n", label(k), got[k], want[k], differ[k], runs[k]
            bad++
        } else { printf "MATCH %s fnv=%s runs=%d\n", label(k), want[k], runs[k]; good++ }
    }
    for (i = 1; i <= nextra; i++) { print "UNKNOWN " label(extra[i]); bad++ }
    printf "kernels: %d match, %d bad (%d missing)\n", good, bad, missing
    exit (bad > 0) ? 1 : 0
}' "$expected" -
