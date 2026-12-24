#!/usr/bin/env bash
# Compares the output of an emulated run with the output of the host program
# built from the same commit with the same maths backend.
#
#   tests/no-std-run/compare.sh <target-output> <host-output> [<required>]
#
# Prints one MATCH or DIFF line per scenario and for the BEGIN and END lines,
# and a DIFF line for everything wrong with one of the two files: a missing or
# repeated BEGIN, RUN or END line, lines out of place, a malformed line, a wrong
# count, ok=0, a panic, no scenario at all. Other lines (emulator messages) are
# ignored. Scenarios are matched by name.
#
# <required> lists scenarios that must be there, so that one lost on both sides
# is noticed: one name per line, with an optional second word, a backend name,
# that limits the line to that backend. A DIFF line is printed for a required
# name the host output does not have, for a second word that is no backend and
# for a file that names nothing.
#
# Exit status: 0 everything matches, 1 any DIFF, 2 wrong usage.
set -euo pipefail
export LC_ALL=C

if [ "$#" -ne 2 ] && [ "$#" -ne 3 ]; then
    echo "usage: $0 <target-output> <host-output> [<required>]" >&2
    exit 2
fi
for f in "$@"; do
    if [ ! -f "$f" ] || [ ! -r "$f" ]; then
        echo "compare.sh: cannot read $f" >&2
        exit 2
    fi
done

diffs=0
diff_line() {
    printf 'DIFF %s\n' "$*"
    diffs=$((diffs + 1))
}

begin_re='^BEGIN backend=([a-z0-9-]+)$'
run_re='^RUN name=([a-z0-9_]+) (ok=[01] sum=[0-9a-f]{8} lit=(-|[0-9]+))$'
end_re='^END count=([0-9]+)$'

# Filled by parse: the fields of each scenario, "<side>:<name>" -> "ok= sum= lit=",
# and the backend and count of each side.
declare -A runs=() backend=() count=()
target_names=()
host_names=()

# parse <target|host> <file>: reads one output and reports what is wrong with it
# on its own.
parse() {
    local side=$1 file=$2 line name n=0 ended=0
    local -n names="${side}_names"
    while IFS= read -r line || [ -n "$line" ]; do
        line=${line%$'\r'}
        if [[ $line == *PANIC* || $line == *"panicked at"* ]]; then
            diff_line "$side: panic: $line"
        elif [[ $line =~ $begin_re ]]; then
            if [ -n "${backend[$side]:-}" ]; then
                diff_line "$side: more than one BEGIN line"
            elif [ "$n" -ne 0 ] || [ "$ended" -ne 0 ]; then
                diff_line "$side: BEGIN is not the first line"
            fi
            backend[$side]=${BASH_REMATCH[1]}
        elif [[ $line =~ $run_re ]]; then
            name=${BASH_REMATCH[1]}
            n=$((n + 1))
            if [ "$ended" -ne 0 ]; then
                diff_line "$side: $name comes after END"
            fi
            if [ -n "${runs[$side:$name]:-}" ]; then
                diff_line "$side: duplicate scenario $name"
                continue
            fi
            runs[$side:$name]=${BASH_REMATCH[2]}
            names+=("$name")
        elif [[ $line =~ $end_re ]]; then
            if [ "$ended" -ne 0 ]; then
                diff_line "$side: more than one END line"
            fi
            ended=1
            count[$side]=${BASH_REMATCH[1]}
            if [ "${count[$side]}" != "$n" ]; then
                diff_line "$side: END count=${count[$side]}, but $n RUN lines"
            fi
        elif [[ $line =~ ^(BEGIN|RUN|END)([^A-Za-z]|$) ]]; then
            diff_line "$side: malformed line: $line"
        fi
    done <"$file"
    [ -n "${backend[$side]:-}" ] || diff_line "$side: no BEGIN line"
    [ "$ended" -ne 0 ] || diff_line "$side: no END line"
    [ "$n" -ne 0 ] || diff_line "$side: no scenarios"
}

parse target "$1"
parse host "$2"

# A side without the line was reported above.
if [ -n "${backend[target]:-}" ] && [ -n "${backend[host]:-}" ]; then
    if [ "${backend[target]}" = "${backend[host]}" ]; then
        echo "MATCH BEGIN backend=${backend[host]}"
    else
        diff_line "BEGIN backend: target=${backend[target]} host=${backend[host]}"
    fi
fi

for name in "${host_names[@]}"; do
    h=${runs[host:$name]}
    t=${runs[target:$name]:-}
    if [ -z "$t" ]; then
        diff_line "$name: missing in the target output (host: $h)"
    elif [ "$t" != "$h" ]; then
        diff_line "$name: target: $t host: $h"
    elif [[ $t == ok=0* ]]; then
        diff_line "$name: failed on both sides: $t"
    else
        echo "MATCH $name $t"
    fi
done
for name in "${target_names[@]}"; do
    if [ -z "${runs[host:$name]:-}" ]; then
        diff_line "$name: not in the host output (target: ${runs[target:$name]})"
    fi
done

# A name lost on the target side only was reported above, so the host is enough.
if [ "$#" -eq 3 ]; then
    required=0
    while read -r name only || [ -n "$name" ]; do
        name=${name%$'\r'}
        only=${only%$'\r'}
        [ -n "$name" ] || continue
        required=$((required + 1))
        case $only in
        "") ;;
        floating-point | libm-math | fixed-point | cordic-math | integer-math)
            [ "$only" = "${backend[host]:-}" ] || continue
            ;;
        *)
            diff_line "$name: required for an unknown backend: $only"
            continue
            ;;
        esac
        [ -n "${runs[host:$name]:-}" ] || diff_line "$name: required, but not in the host output"
    done <"$3"
    [ "$required" -ne 0 ] || diff_line "$3 names no scenario"
fi

if [ -n "${count[target]:-}" ] && [ -n "${count[host]:-}" ]; then
    if [ "${count[target]}" = "${count[host]}" ]; then
        echo "MATCH END count=${count[host]}"
    else
        diff_line "END count: target=${count[target]} host=${count[host]}"
    fi
fi

if [ "$diffs" -ne 0 ]; then
    echo "== $diffs difference(s)"
    exit 1
fi
echo "== all ${#host_names[@]} scenarios match"
