#!/usr/bin/env bash
# Searches the y limits of every chart again with all five maths backends and
# compares the result with the table in README.md.
#
#   check.sh [--print]
#
# --print writes the table that was found instead of comparing it.
#
# Environment: RUN_TIMEOUT (seconds for one backend's search, default 900).
#
# Exit status:
#   0  the table in README.md is what the search finds
#   1  it is not
#   2  wrong usage, or a tool is missing
#   3  build error
#   5  a judge failed its self-test, or a search did not finish
set -Eeuo pipefail
export LC_ALL=C
trap 'echo "check.sh: line $LINENO failed" >&2; exit 5' ERR

here=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
backends=(floating-point libm-math fixed-point cordic-math integer-math)
print=false
case $#:${1-} in
    0:) ;;
    1:--print) print=true ;;
    1:-h | 1:--help)
        sed -n '2,/^set /{/^set /d;s/^# \{0,1\}//;p}' "${BASH_SOURCE[0]}"
        exit 0
        ;;
    *)
        echo "usage: check.sh [--print]" >&2
        exit 2
        ;;
esac
command -v cargo >/dev/null || {
    echo "check.sh: cargo not found" >&2
    exit 2
}

# Settings from outside that would change what is built.
unset CARGO_BUILD_TARGET CARGO_TARGET_DIR RUSTFLAGS CARGO_ENCODED_RUSTFLAGS CARGO_BUILD_RUSTFLAGS

out=$here/target/check
rm -rf "${here:?}/target/check"
mkdir -p "$out"

for b in "${backends[@]}"; do
    (cd "$here" && cargo build --quiet --release --locked --no-default-features --features "$b" \
        --target-dir "$here/target/$b") || {
        echo "check.sh: build error ($b)" >&2
        exit 3
    }
    cp "$here/target/$b/release/large-y" "$out/$b"
    "$out/$b" --self-test >&2 || {
        echo "check.sh: self-test failed ($b)" >&2
        exit 5
    }
done

declare -A pid
for b in "${backends[@]}"; do
    timeout -k 5 "${RUN_TIMEOUT:-900}" "$out/$b" >"$out/$b.out" &
    pid[$b]=$!
done
for b in "${backends[@]}"; do
    wait "${pid[$b]}" || {
        echo "check.sh: the search did not finish ($b)" >&2
        exit 5
    }
    [ "$(head -n 1 "$out/$b.out")" = "backend|$b" ] || {
        echo "check.sh: the program built for $b reports another backend" >&2
        exit 5
    }
done

# One row per chart and shape, one column per backend. Input lines:
# chart|shape|library|f32 alone|source|why
files=()
for b in "${backends[@]}"; do files+=("$out/$b.out"); done
awk -F'|' -v names="${backends[*]}" '
    BEGIN { n = split(names, backend, " ") }
    FNR == 1 { file++; next }
    {
        key = "| " $1 " | " $2
        if (file == 1) { order[++rows] = key; alone[key] = $4 }
        else if (alone[key] != $4) { print "f32 alone differs: " key > "/dev/stderr"; bad = 1 }
        cell[key, file] = $3
        source[key, file] = $5
        seen[key]++
    }
    END {
        printf "| chart | y values |"
        for (i = 1; i <= n; i++) printf " %s |", backend[i]
        print " `f32` alone | source of the limit |"
        printf "|---|---|"
        for (i = 1; i <= n + 1; i++) printf "---|"
        print "---|"
        for (r = 1; r <= rows; r++) {
            key = order[r]
            if (seen[key] != n) bad = 1
            line = key " |"
            text = ""
            split("", who)
            kinds = 0
            for (i = 1; i <= n; i++) {
                line = line " " cell[key, i] " |"
                s = source[key, i]
                if (s == "") continue
                if (!(s in who)) { kind[++kinds] = s; who[s] = backend[i] }
                else who[s] = who[s] ", " backend[i]
                count[key]++
            }
            for (k = 1; k <= kinds; k++) {
                s = kind[k]
                part = "`src/" s "`"
                if (kinds > 1 || count[key] < n) part = who[s] ": " part
                text = text (k > 1 ? "; " : "") part
            }
            print line " " alone[key] " | " (text == "" ? "-" : text) " |"
        }
        exit bad
    }
' "${files[@]}" >"$out/table.md" || {
    echo "check.sh: the outputs of the backends do not fit together" >&2
    exit 5
}

if [ "$print" = true ]; then
    cat "$out/table.md"
    exit 0
fi
sed -n '/^<!-- limits: begin -->$/,/^<!-- limits: end -->$/{/^<!--/d;p}' "$here/README.md" >"$out/readme.md"
if ! diff -u --label "README.md" --label "found now" "$out/readme.md" "$out/table.md"; then
    echo "check.sh: the limits in README.md are not the ones found" >&2
    exit 1
fi
echo "check.sh: the $(($(wc -l <"$out/table.md") - 2)) rows of README.md were found again for: ${backends[*]}"
