#!/usr/bin/env bash
# Tests the --compare-doc option of stack_usage_data.sh. Needs neither QEMU nor
# a Rust build.
#
# Usage: scripts/test_stack_data_compare.sh [<directory of the stack script>]
#
# The script is run as it is, from a scratch tree (so that nothing in the
# repository is built or touched), with stand-ins for cargo, rustc, rustup and
# QEMU. The scratch tree is made under $TMPDIR, else under target/ in the
# repository.
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
SRC="${1:-$ROOT/scripts}"
base="${TMPDIR:-$ROOT/target}"
mkdir -p "$base"
WORK="$(mktemp -d "$base/stack-compare.XXXXXX")"
trap 'rm -rf "$WORK"' EXIT

BIN="$WORK/bin"
mkdir -p "$BIN" "$WORK/tree/scripts" "$WORK/tree/docs" \
    "$WORK/tree/tests/stack-usage-data"
cp "$SRC/stack_usage_data.sh" "$WORK/tree/scripts/"

stub() {
    cat >"$1"
    chmod +x "$1"
}

stub "$BIN/cargo" <<'EOF'
#!/usr/bin/env bash
EOF

stub "$BIN/rustc" <<EOF
#!/usr/bin/env bash
echo "$WORK/sysroot"
EOF

stub "$BIN/rustup" <<'EOF'
#!/usr/bin/env bash
echo thumbv8m.main-none-eabi
EOF

# QEMU: 34 scenarios s1..s34; sN uses 100+N bytes and has the check 0000000N
# (in hex).
stub "$BIN/qemu" <<'EOF'
#!/usr/bin/env bash
case "$*" in
    "-machine help") echo "mps2-an505           ARM MPS2"; exit 0 ;;
    --version) echo "stub QEMU"; exit 0 ;;
esac
for ((i = 1; i <= 34; i++)); do
    printf 's%d ok=true stack=%d check=%08x\n' "$i" $((100 + i)) "$i"
done
echo DONE
EOF

# A document whose table has a row for each of the 34 scenarios. The Path cells
# hold a "|". The table after it must not be read.
write_doc() {
    local i
    {
        echo "## Peak stack per scenario (dynamic)"
        echo
        echo "| Scenario | Path | Before (B) | After (B) | Check |"
        echo "|---|---|---:|---:|---|"
        for ((i = 1; i <= 34; i++)); do
            printf '| s%d | `path \\| %d` | n/a | %d | %08x |\n' "$i" "$i" $((100 + i)) "$i"
        done
        echo
        echo "| Type | Before (B) | After (B) |"
        echo "|---|---:|---:|"
        echo "| s1 | 1 | 2 |"
    } >"$1"
}

DOC="$WORK/tree/docs/STACK_DATA_PATHS.md"
OTHER="$WORK/other.md"

# run [<argument>...]: exit status in $status, output in $WORK/out and err.
run() {
    status=0
    env PATH="$BIN:$PATH" QEMU_SYSTEM_ARM="$BIN/qemu" \
        bash "$WORK/tree/scripts/stack_usage_data.sh" "$@" \
        >"$WORK/out" 2>"$WORK/err" || status=$?
}

failures=0
fail() {
    echo "FAIL: $case_name: $*" >&2
    sed 's/^/    stdout: /' "$WORK/out" | tail -n 5 >&2
    sed 's/^/    stderr: /' "$WORK/err" | tail -n 5 >&2
    failures=$((failures + 1))
}

# expect <exit status> <line>...: the lines after the "Comparison with" heading
# are exactly these, and the normal tables are printed before them.
expect() {
    local want="$1"
    shift
    [ "$status" -eq "$want" ] || fail "exit status $status, expected $want"
    printf '%s\n' "$@" >"$WORK/expected"
    sed -n '/^Comparison with /,$p' "$WORK/out" | sed '1,2d' >"$WORK/lines"
    cmp -s "$WORK/expected" "$WORK/lines" || fail "expected the comparison: $*"
    grep -q '^| s34: s34 | 134 | 00000022 |$' "$WORK/out" || fail "the normal table is missing"
}

# expect_error <message>: fails with the message and without a comparison.
expect_error() {
    [ "$status" -eq 2 ] || fail "exit status $status, expected 2"
    grep -qF -- "$1" "$WORK/err" || fail "expected the message: $1"
    ! grep -q '^Comparison with \|no differences' "$WORK/out" || fail "printed a comparison"
}

CHANGE_CHECK='s/^\(| s3 .*\) 00000003 |$/\1 deadbeef |/'
CHANGE_PEAK='s/^\(| s4 .*\) 104 |/\1 999 |/'
DROP_ROW='/^| s5 |/d'
CHECK_LINE="s3: check differs: documented deadbeef, measured 00000003 (peak: documented 103 B, measured 103 B)"
PEAK_LINE="s4: peak differs: documented 999 B, measured 104 B (same check 00000004)"
MISSING_LINE="s5: no row in the document: measured 105 B, check 00000005"

case_name="everything equal (default file)"
write_doc "$DOC"
run --compare-doc
expect 0 "no differences"

case_name="everything equal (--compare-doc before another option)"
run --compare-doc --max 1000
expect 0 "no differences"

case_name="changed check"
write_doc "$OTHER"
sed -i "$CHANGE_CHECK" "$OTHER"
run --compare-doc "$OTHER"
expect 1 "$CHECK_LINE" "1 difference(s)"

case_name="changed peak"
write_doc "$OTHER"
sed -i "$CHANGE_PEAK" "$OTHER"
run "--compare-doc=$OTHER"
expect 1 "$PEAK_LINE" "1 difference(s)"

case_name="scenario missing from the document"
write_doc "$OTHER"
sed -i "$DROP_ROW" "$OTHER"
run --compare-doc "$OTHER"
expect 1 "$MISSING_LINE" "1 difference(s)"

case_name="documented row that is not in the run"
write_doc "$OTHER"
sed -i '/^| s34 |/a | pool | `MemoryPool` | 136 | 136 | 358e4a3d |' "$OTHER"
run --compare-doc "$OTHER"
expect 0 "note: pool: documented (136 B, check 358e4a3d) but not in this run" \
    "no differences"

case_name="all differences at once"
write_doc "$OTHER"
sed -i -e "$CHANGE_CHECK" -e "$CHANGE_PEAK" -e "$DROP_ROW" "$OTHER"
run --compare-doc "$OTHER"
expect 1 "$CHECK_LINE" "$PEAK_LINE" "$MISSING_LINE" "3 difference(s)"

case_name="missing file"
run --compare-doc "$WORK/nowhere.md"
expect_error "cannot read $WORK/nowhere.md"

case_name="file without the table"
printf '# Title\n\n| Type | size_of (bytes) |\n|---|---:|\n| s1 | 1 |\n' >"$OTHER"
run --compare-doc "$OTHER"
expect_error "has no table"

case_name="table without rows"
printf '| Scenario | Path | Before (B) | After (B) | Check |\n|---|---|---:|---:|---|\n' >"$OTHER"
run --compare-doc "$OTHER"
expect_error "has no table"

case_name="two rows for one scenario"
write_doc "$OTHER"
sed -i '/^| s34 |/a | s1 | again | 1 | 1 | 00000000 |' "$OTHER"
run --compare-doc "$OTHER"
expect_error "two rows for s1"

# The output without the option is what precedes the comparison of a run with
# it, whether the document differs or does not exist.
case_name="run without the option"
write_doc "$DOC"
run --compare-doc
sed '/^Comparison with /,$d' "$WORK/out" | sed '$d' >"$WORK/normal"
sed -i "$CHANGE_CHECK" "$DOC"
run
[ "$status" -eq 0 ] || fail "exit status $status"
cmp -s "$WORK/normal" "$WORK/out" || fail "the output is not that of the tables alone"
rm "$DOC"
run
[ "$status" -eq 0 ] || fail "without the document: exit status $status"
cmp -s "$WORK/normal" "$WORK/out" || fail "without the document: the output changed"

if [ "$failures" -ne 0 ]; then
    echo "$failures check(s) failed" >&2
    exit 1
fi
echo "stack data comparison: all checks passed"
