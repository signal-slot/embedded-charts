#!/usr/bin/env bash
# Compares every function of embedded_charts::math::Math with f64 results, for
# all five maths backends, and fails on a fault that README.md does not list.
#
#   check.sh [--faults] [backend...]   check (default: all five backends)
#                                      --faults also prints the listed faults and
#                                      the largest error without them
#   check.sh --examples [backend...]   print the smallest call of each fault and
#                                      what charts make of it
#   check.sh --self-test               prove that the check can fail
#
# Environment: CARGO_TARGET_DIR (default: target/ here).
#
# Exit status: 0 only listed faults, 1 an unlisted fault, a grown error, a lost
# function or a failed build or run, 2 wrong arguments.
set -euo pipefail
export LC_ALL=C

cd "$(dirname "${BASH_SOURCE[0]}")"
library=../../../..

declare -A types=(
    [floating-point]=FloatingPointBackend
    [libm-math]=LibmBackend
    [fixed-point]=FixedPointBackend
    [integer-math]=IntegerBackend
    [cordic-math]=CordicBackend
)
backends=()
mode=check
faults=0
for argument in "$@"; do
    case $argument in
        --faults) faults=1 ;;
        --examples) mode=examples ;;
        --self-test) mode=self-test ;;
        -h | --help)
            sed -n '2,/^set /{/^#/s/^# \{0,1\}//p}' check.sh
            exit 0
            ;;
        *)
            if [ -z "${types[$argument]:-}" ]; then
                echo "check.sh: unknown option or backend: $argument" >&2
                exit 2
            fi
            backends+=("$argument")
            ;;
    esac
done
[ "${#backends[@]}" -gt 0 ] ||
    backends=(floating-point libm-math fixed-point integer-math cordic-math)

target=${CARGO_TARGET_DIR:-$PWD/target}
unset CARGO_BUILD_TARGET
results=$target/maths-accuracy-results
mkdir -p "$results"

# build BACKEND: builds the program and copies it to $results/BACKEND.
build() {
    # Never run the program of an earlier build.
    rm -f "${results:?}/${1:?}"
    CARGO_TARGET_DIR=$target cargo build --quiet --locked --release \
        --no-default-features --features "$1" &&
        cp "$target/release/maths-accuracy" "$results/$1"
}

# listed README: the rows of its list of faults.
listed() {
    sed -n '/^<!-- faults -->$/,/^<!-- end of faults -->$/p' "$1" |
        grep -E '^(floating-point|libm-math|fixed-point|integer-math|cordic-math) ' || true
}

# judge BACKEND OUTPUT README: prints what is wrong; fails if anything is.
judge() {
    local backend=$1 output=$2 readme=$3 name status=0
    if [ "$(head -n 1 "$output")" != "BACKEND $backend ${types[$backend]}" ]; then
        echo "FAILED $backend: wrong backend: $(head -n 1 "$output")"
        status=1
    fi
    if ! tail -n 1 "$output" | grep -q '^END '; then
        echo "FAILED $backend: no END line"
        status=1
    fi
    # The names come from the source, so a new function is noticed.
    while read -r name; do
        if ! grep -qE "^LINE $backend $name calls=[0-9]{3,} " "$output"; then
            echo "MISSING $backend $name: a public function without a line"
            status=1
        fi
    done < <(sed -n 's/^    pub fn \([a-z0-9_]*\).*/\1/p' "$library/src/math/mod.rs" |
        grep -vx backend | sort -u)
    # List: backend function kind groups error id. Output: FAULT backend function
    # kind groups count= abs= ...
    awk '
        function larger(a, b) {
            if (a == b || b == "inf") return 0
            return a == "inf" || a + 0 > b * 1.01
        }
        FILENAME == "-" { groups[$1, $2, $3] = "," $4 ","; most[$1, $2, $3] = $5; next }
        $1 != "FAULT" { next }
        !(($2, $3, $4) in groups) { print "UNLISTED " $0; bad = 1; next }
        {
            n = split($5, found, ",")
            for (i = 1; i <= n; i++)
                if (!index(groups[$2, $3, $4], "," found[i] ",")) {
                    print "UNLISTED for " found[i] " inputs: " $0; bad = 1
                }
            error = substr($7, 5)
            if (larger(error, most[$2, $3, $4])) {
                print "GREW above " most[$2, $3, $4] ": " $0; bad = 1
            }
        }
        END { exit bad }' - "$output" < <(listed "$readme") || status=1
    return "$status"
}

# gone BACKEND OUTPUT: listed faults that were not found. Not a failure, so that
# a fix in the library does not break the check.
gone() {
    listed README.md | awk -v backend="$1" '
        FILENAME != "-" { if ($1 == "FAULT") found[$2, $3, $4] = 1; next }
        $1 == backend && !(($1, $2, $3) in found) {
            print "GONE " $1 " " $2 " " $3 " (" $6 "): not found any more, take it off README.md"
        }' "$2" -
}

check_backend() {
    local backend=$1 output=$results/$1.txt status=0
    build "$backend" || {
        echo "FAILED $backend: build"
        return 1
    }
    "$results/$backend" >"$output" 2>"$output.stderr" || {
        echo "FAILED $backend: exit status $?, last output:"
        tail -n 3 "$output" "$output.stderr"
        return 1
    }
    if [ "$faults" -eq 1 ]; then
        grep -E '^(LINE|REST|FAULT) ' "$output" || true
    else
        grep '^LINE ' "$output" || true
    fi
    judge "$backend" "$output" README.md || status=1
    gone "$backend" "$output"
    return "$status"
}

# expect NAME PATTERN BACKEND README [ARGUMENT...]: the check of that run must
# fail with a line that matches; with an empty pattern it must pass.
expect() {
    local name=$1 want=$2 backend=$3 readme=$4 code=0
    shift 4
    "$results/$backend" "$@" >"$results/self.txt" 2>/dev/null || true
    judge "$backend" "$results/self.txt" "$readme" >"$results/self.verdict" || code=$?
    if [ -z "$want" ] && [ "$code" -eq 0 ]; then
        echo "ok   $name: passes"
    elif [ -n "$want" ] && [ "$code" -ne 0 ] && grep -qE "$want" "$results/self.verdict"; then
        echo "ok   $name: $(grep -m 1 -E "$want" "$results/self.verdict")"
    else
        echo "FAIL $name: status $code, output:"
        sed 's/^/    /' "$results/self.verdict"
        return 1
    fi
}

self_test() {
    local status=0 changed=$results/README.md
    build libm-math || return 1
    build floating-point || return 1
    expect "no change, libm-math" "" libm-math README.md || status=1
    expect "no change, floating-point" "" floating-point README.md || status=1
    expect "a NaN" "^UNLISTED FAULT libm-math ln nan " \
        libm-math README.md --inject ln=nan || status=1
    expect "a wrong value" "^UNLISTED FAULT libm-math cos large " \
        libm-math README.md --inject cos=large || status=1
    expect "a panic" "^UNLISTED FAULT libm-math tan panic " \
        libm-math README.md --inject tan=panic || status=1
    expect "a lost function" "^MISSING libm-math sin:" \
        libm-math README.md --inject sin=missing || status=1
    expect "a listed fault for other inputs" \
        "^UNLISTED for chart inputs: FAULT floating-point sqrt large " \
        floating-point README.md --inject sqrt=large || status=1
    sed '/^floating-point sqrt large /d' README.md >"$changed"
    expect "a row taken off README.md" "^UNLISTED FAULT floating-point sqrt large " \
        floating-point "$changed" || status=1
    sed 's/^\(floating-point sqrt large zero\) *[^ ]*/\1 1.0/' README.md >"$changed"
    expect "a larger error than listed" "^GREW above 1.0: FAULT floating-point sqrt large " \
        floating-point "$changed" || status=1
    return "$status"
}

status=0
case $mode in
    self-test) self_test || status=1 ;;
    examples)
        for backend in "${backends[@]}"; do
            echo "== $backend"
            { build "$backend" && "$results/$backend" --examples; } || status=1
        done
        ;;
    check)
        for backend in "${backends[@]}"; do
            check_backend "$backend" || status=1
        done
        ;;
esac
if [ "$status" -eq 0 ]; then
    echo "== passed"
else
    echo "== FAILED"
fi
exit "$status"
