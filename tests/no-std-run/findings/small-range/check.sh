#!/usr/bin/env bash
# Measures the last right and first wrong data range of every chart on the host
# and compares them with the table in README.md.
#
#   check.sh [--backend <name>]... [--readme <file>]
#
# Without --backend all five maths backends run. --readme compares with the
# table of another file, for example a copy with one limit changed.
#
# Exit status:
#   0  every limit is as the table says, and a changed limit is noticed
#   1  a limit, a row or a column differs
#   2  wrong usage, or a tool is missing
#   3  build error
#   5  unexpected result: the program failed, ran with another maths backend,
#      or the comparison does not notice a changed limit
set -Eeuo pipefail
export LC_ALL=C
trap 'echo "check.sh: line $LINENO failed" >&2; exit 5' ERR

here=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
# The order of the table's columns.
all=(floating-point libm-math fixed-point cordic-math integer-math)
declare -A types=(
    [floating-point]=FloatingPointBackend
    [libm-math]=LibmBackend
    [fixed-point]=FixedPointBackend
    [cordic-math]=CordicBackend
    [integer-math]=IntegerBackend
)

die() {
    echo "check.sh: $*" >&2
    exit 2
}

backends=()
readme=$here/README.md
while [ $# -gt 0 ]; do
    case $1 in
        --backend)
            if [ $# -lt 2 ] || [[ " ${all[*]} " != *" $2 "* ]]; then
                die "--backend needs one of: ${all[*]}"
            fi
            backends+=("$2")
            shift
            ;;
        --readme)
            if [ $# -lt 2 ] || [ ! -f "$2" ]; then
                die "--readme needs a file"
            fi
            readme=$2
            shift
            ;;
        -h | --help)
            sed -n '2,/^set /{/^set /d;s/^# \{0,1\}//;p}' "${BASH_SOURCE[0]}"
            exit 0
            ;;
        *) die "unknown argument '$1'" ;;
    esac
    shift
done
[ "${#backends[@]}" -gt 0 ] || backends=("${all[@]}")
command -v cargo >/dev/null || die "cargo not found"

# Settings from outside that would change what is built.
unset CARGO_BUILD_TARGET RUSTFLAGS CARGO_ENCODED_RUSTFLAGS CARGO_BUILD_RUSTFLAGS

out=$here/target/check
rm -rf "${here:?}/target/check"
mkdir -p "$out"

for backend in "${backends[@]}"; do
    echo "== $backend"
    (cd "$here" && cargo build --quiet --release --locked --no-default-features \
        --features "$backend" --target-dir "target/$backend") || exit 3
    "$here/target/$backend/release/small-range" >"$out/$backend.tsv" || exit 5
    line=$(head -n 1 "$out/$backend.tsv")
    if [[ $line != backend=*"::${types[$backend]}" ]]; then
        echo "check.sh: not the backend asked for: $line" >&2
        exit 5
    fi
done

# measured <backend>: one line "chart axis centre cell f32" per probe. A cell is
# "last right / first wrong", with * if a smaller range is right again, or
# "none" if every range down to 1e-6 is right.
measured() {
    awk -F'\t' 'NR > 2 {
        cell = $5 == "-" ? "none" : $4 " / " $5 ($7 > 0 ? "*" : "")
        print $1 "|" $2 "|" $3 "|" cell "|" ($6 == "-" ? "none" : $6)
    }' "$out/$1.tsv"
}

# documented <file> <backend>: the same lines, read from the table of <file>.
documented() {
    local column=0 i
    for i in "${!all[@]}"; do
        [ "${all[$i]}" != "$2" ] || column=$((i + 5))
    done
    awk -F'|' -v column="$column" '
        /^<!-- limits -->$/ { table = 1; next }
        /^<!-- end of limits -->$/ { table = 0 }
        # The first two lines are the head of the table.
        table && /^\|/ && ++row > 2 {
            for (i = 2; i < NF; i++) { gsub(/^ +| +$/, "", $i); gsub(/\\\*/, "*", $i) }
            print $2 "|" $3 "|" $4 "|" $column "|" $10
        }' "$1"
}

# compare <file>: whether the table of <file> holds what was measured.
compare() {
    local backend status=0
    for backend in "${backends[@]}"; do
        if ! diff <(documented "$1" "$backend") <(measured "$backend") >"$out/$backend.diff"; then
            echo "$backend: the table (<) differs from the measurement (>):"
            cat "$out/$backend.diff"
            status=1
        fi
    done
    return "$status"
}

if ! compare "$readme"; then
    echo "check.sh: limits differ"
    exit 1
fi

# The comparison must notice a changed limit in each column.
for backend in "${backends[@]}"; do
    for i in "${!all[@]}"; do
        [ "${all[$i]}" = "$backend" ] || continue
        awk -F'|' -v OFS='|' -v column="$((i + 5))" '
            /^<!-- limits -->$/ { table = 1 }
            table && /^\|/ && ++row == 3 { $column = " 7e7 / 7e6 " }
            { print }' "$readme" >"$out/changed.md"
        if compare "$out/changed.md" >/dev/null; then
            echo "check.sh: a changed limit of $backend goes unnoticed" >&2
            exit 5
        fi
    done
done

echo "check.sh: every limit is as documented (${backends[*]})"
