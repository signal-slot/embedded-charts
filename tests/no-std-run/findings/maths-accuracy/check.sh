#!/usr/bin/env bash
# Compares every function of embedded_charts::math::Math with f64 results, for
# all five maths backends, and fails on a fault that README.md does not list.
#
#   check.sh [--faults] [backend...]   check (default: all five backends)
#                                      --faults also prints the listed faults and
#                                      the largest errors without them
#   check.sh --tables [backend...]     print the error tables and the list of
#                                      faults for README.md
#   check.sh --examples [backend...]   print the smallest call of each fault and
#                                      what charts make of it
#   check.sh --self-test               prove that the check can fail
#   check.sh --patch PART [...]        run one of the above, without --self-test,
#                                      on a scratch copy with a patch of this
#                                      directory applied, and say for each backend
#                                      which listed faults are gone. PART is
#                                      atan2-pow-ceil, sqrt-zero or large-angles
#                                      (not recommended); --patch can be repeated.
#
# Environment: CARGO_TARGET_DIR (default: target/ here). With --patch, the copy
# and its build go to $TMPDIR (default: target/ here) and are removed at the end,
# and CARGO_TARGET_DIR is not used.
#
# Exit status: 0 only listed faults, 1 an unlisted fault, a grown error, a lost
# function, a patch that does not apply or a failed build or run, 2 wrong
# arguments.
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
declare -A patches=(
    [atan2-pow-ceil]=atan2-pow-ceil.patch
    [sqrt-zero]=sqrt-zero.patch
    [large-angles]=large-angles.not-recommended.patch
)
backends=()
parts=()
passed_on=() # the arguments without --patch
mode=check
faults=0
while [ "$#" -gt 0 ]; do
    argument=$1
    shift
    if [ "$argument" = --patch ]; then
        if [ "$#" -eq 0 ] || [ -z "$1" ] || [ -z "${patches[$1]:-}" ]; then
            echo "check.sh: --patch needs one of: ${!patches[*]}" >&2
            exit 2
        fi
        parts+=("$1")
        shift
        continue
    fi
    passed_on+=("$argument")
    case $argument in
        --faults) faults=1 ;;
        --examples) mode=examples ;;
        --tables) mode=tables ;;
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
if [ "${#parts[@]}" -gt 0 ] && [ "$mode" = self-test ]; then
    echo "check.sh: --self-test does not take --patch" >&2
    exit 2
fi
[ "${#backends[@]}" -gt 0 ] ||
    backends=(floating-point libm-math fixed-point integer-math cordic-math)

# With --patch: copy the tracked files, with their uncommitted changes, apply the
# patches there and run the check.sh of the copy.
if [ "${#parts[@]}" -gt 0 ]; then
    parent=${TMPDIR:-$PWD/target}
    mkdir -p "$parent"
    scratch=$(mktemp -d "$parent/maths-accuracy.XXXXXX")
    trap 'rm -rf "${scratch:?}"' EXIT
    scratch=$(cd "$scratch" && pwd) # absolute, also with a relative TMPDIR
    tree=$scratch/tree
    mkdir "$tree"
    git -C "$library" ls-files -z |
        tar -C "$library" --null -T - -cf - |
        tar -C "$tree" -xf -
    # Without its own repository, `git apply` below a checkout skips every file.
    git init --quiet "$tree"
    for part in "${parts[@]}"; do
        if ! git -C "$tree" apply "$PWD/${patches[$part]}"; then
            echo "FAILED patch $part: ${patches[$part]} does not apply"
            echo "== FAILED"
            exit 1
        fi
        echo "applied ${patches[$part]} to a scratch copy"
    done
    code=0
    MATHS_ACCURACY_PATCHED=1 CARGO_TARGET_DIR=$scratch/target \
        "$tree/tests/no-std-run/findings/maths-accuracy/check.sh" \
        ${passed_on[@]+"${passed_on[@]}"} || code=$?
    exit "$code"
fi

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
    # List: backend function kind groups abs rel id. Output: FAULT backend
    # function kind groups count= abs= rel= ...
    awk '
        # Whether error a is larger than b; "-" is none, "inf" not a number.
        function larger(a, b) {
            if (a == b || a == "-" || b == "inf") return 0
            return b == "-" || a == "inf" || a + 0 > b * 1.01
        }
        function grew(field, listed) {
            if (!larger(substr(field, 5), listed)) return
            print "GREW above " substr(field, 1, 4) listed ": " $0; bad = 1
        }
        FILENAME == "-" {
            groups[$1, $2, $3] = "," $4 ","
            absolute[$1, $2, $3] = $5; relative[$1, $2, $3] = $6
            next
        }
        $1 != "FAULT" { next }
        !(($2, $3, $4) in groups) { print "UNLISTED " $0; bad = 1; next }
        {
            n = split($5, found, ",")
            for (i = 1; i <= n; i++)
                if (!index(groups[$2, $3, $4], "," found[i] ",")) {
                    print "UNLISTED for " found[i] " inputs: " $0; bad = 1
                }
            grew($7, absolute[$2, $3, $4])
            grew($8, relative[$2, $3, $4])
        }
        END { exit bad }' - "$output" < <(listed "$readme") || status=1
    return "$status"
}

# gone BACKEND OUTPUT: listed faults that were not found. Not a failure, so that
# a fix in the library does not break the check.
gone() {
    local advice="not found any more, take it off README.md"
    [ -z "${MATHS_ACCURACY_PATCHED:-}" ] || advice="not found with the patch"
    listed README.md | awk -v backend="$1" -v advice="$advice" '
        FILENAME != "-" { if ($1 == "FAULT") found[$2, $3, $4] = 1; next }
        $1 == backend && !(($1, $2, $3) in found) {
            print "GONE " $1 " " $2 " " $3 " (" $7 "): " advice
        }' "$2" -
}

# summary BACKEND OUTPUT: the ids of its listed faults, sorted into gone and
# present. An id with several rows is gone only if none of them is found.
summary() {
    listed README.md | sort -k7,7V | awk -v backend="$1" '
        FILENAME != "-" { if ($1 == "FAULT") found[$2, $3, $4] = 1; next }
        $1 == backend {
            if (!($7 in present)) { order[++n] = $7; present[$7] = 0 }
            if (($1, $2, $3) in found) present[$7] = 1
        }
        END {
            for (i = 1; i <= n; i++)
                if (present[order[i]]) there = there " " order[i]
                else away = away " " order[i]
            print "PATCHED " backend ": gone" (away == "" ? " none" : away) \
                "; present" (there == "" ? " none" : there)
        }' "$2" -
}

# measure BACKEND: builds and runs the program, output to $results/BACKEND.txt.
measure() {
    local backend=$1 output=$results/$1.txt
    build "$backend" || {
        echo "FAILED $backend: build"
        return 1
    }
    "$results/$backend" >"$output" 2>"$output.stderr" || {
        echo "FAILED $backend: exit status $?, last output:"
        tail -n 3 "$output" "$output.stderr"
        return 1
    }
}

# tables BACKEND: its part of "Largest errors" in README.md, then its rows of the
# list of faults. The ids come from the list; a new fault gets "?".
tables() {
    measure "$1" || return 1
    listed README.md | awk -v backend="$1" '
        FILENAME == "-" {
            id[$1, $2, $3] = $7
            if ($1 == backend && !index(ids[$2] ",", $7 ","))
                ids[$2] = ids[$2] (ids[$2] == "" ? "" : ", ") $7
            next
        }
        # The call after "; NAME at ".
        function call(name, part) {
            part = substr($0, index($0, "; " name " at ") + length(name) + 6)
            sub(/; .*/, "", part)
            return part == "-" ? "" : "`" part "`"
        }
        function number(field) {
            return field ~ /=(0.00e0|-)$/ ? "0" : substr(field, 5)
        }
        FNR == 1 {
            print "### `" backend "`\n"
            print "| Function | Absolute | At | Relative | At | Faults |"
            print "|---|---|---|---|---|---|"
        }
        $1 == "REST" {
            print "| `" $3 "` | " number($4) " | " call("abs") " | " \
                number($5) " | " call("rel") " | " ids[$3] " |"
        }
        $1 == "FAULT" {
            key = $2 SUBSEP $3 SUBSEP $4
            rows = rows $2 " " $3 " " $4 " " $5 " " substr($7, 5) " " \
                substr($8, 5) " " (key in id ? id[key] : "?") "\n"
        }
        END { printf "\nList:\n%s\n", rows }' - "$results/$1.txt"
}

check_backend() {
    local backend=$1 output=$results/$1.txt status=0
    measure "$backend" || return 1
    if [ "$faults" -eq 1 ]; then
        grep -E '^(LINE|REST|FAULT) ' "$output" || true
    else
        grep '^LINE ' "$output" || true
    fi
    judge "$backend" "$output" README.md || status=1
    gone "$backend" "$output"
    [ -z "${MATHS_ACCURACY_PATCHED:-}" ] || summary "$backend" "$output"
    return "$status"
}

examples() {
    echo "== $1"
    build "$1" && "$results/$1" --examples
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

# unit_tests BACKEND: how the largest errors are chosen.
unit_tests() {
    CARGO_TARGET_DIR=$target cargo test --quiet --locked --release \
        --no-default-features --features "$1"
}

self_test() {
    local status=0 changed=$results/README.md
    build libm-math || return 1
    build floating-point || return 1
    unit_tests libm-math || status=1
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
    expect "a larger error than listed" "^GREW above abs=1.0: FAULT floating-point sqrt large " \
        floating-point "$changed" || status=1
    sed 's/^\(floating-point sin large [^ ]* [^ ]*\) [^ ]*/\1 0.001/' README.md >"$changed"
    expect "a larger relative error than listed" \
        "^GREW above rel=0.001: FAULT floating-point sin large " \
        floating-point "$changed" || status=1
    return "$status"
}

status=0
case $mode in
    self-test) self_test || status=1 ;;
    *)
        for backend in "${backends[@]}"; do
            case $mode in
                check) check_backend "$backend" ;;
                examples) examples "$backend" ;;
                tables) tables "$backend" ;;
            esac || status=1
        done
        ;;
esac
if [ "$status" -eq 0 ]; then
    echo "== passed"
else
    echo "== FAILED"
fi
exit "$status"
