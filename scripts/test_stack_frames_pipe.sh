#!/usr/bin/env bash
# Tests that the pipelines of the three stack scripts cannot fail through
# SIGPIPE under pipefail: the frame listing (--frames), the QEMU machine check
# and the installed-target check. Needs neither QEMU nor a Rust build.
#
# Usage: scripts/test_stack_frames_pipe.sh [<directory of the stack scripts>]
#
# Each stack script is run as it is, from a scratch tree (so that nothing in
# the repository is built or touched), with stand-ins for cargo, rustc, rustup,
# llvm-objdump and QEMU. The scratch tree is made under $TMPDIR, else under
# target/ in the repository.
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
SRC="${1:-$ROOT/scripts}"
base="${TMPDIR:-$ROOT/target}"
mkdir -p "$base"
WORK="$(mktemp -d "$base/stack-pipe.XXXXXX")"
trap 'rm -rf "$WORK"' EXIT

BIN="$WORK/bin"
mkdir -p "$BIN" "$WORK/tree/scripts" \
    "$WORK/tree/tests/stack-usage" "$WORK/tree/tests/stack-usage-charts" \
    "$WORK/tree/tests/stack-usage-data" "$WORK/sysroot/lib/rustlib/host/bin"

stub() {
    cat >"$1"
    chmod +x "$1"
}

# Creates the file that stack_usage_charts.sh copies after the build.
stub "$BIN/cargo" <<'EOF'
#!/usr/bin/env bash
case "$PWD" in
    */stack-usage-charts)
        mkdir -p target/thumbv8m.main-none-eabi/release
        : >target/thumbv8m.main-none-eabi/release/stack-usage-charts ;;
esac
EOF

stub "$BIN/rustc" <<EOF
#!/usr/bin/env bash
echo "$WORK/sysroot"
EOF

# STUB_TARGETS: "large" lists the target first and then much more than a pipe
# holds; "absent" does not list it. "target add" leaves a mark.
stub "$BIN/rustup" <<EOF
#!/usr/bin/env bash
if [ "\$1 \$2" = "target add" ]; then : >"$WORK/target-added"; exit 0; fi
case "\${STUB_TARGETS:-}" in
    absent) echo x86_64-unknown-linux-gnu ;;
    large) echo thumbv8m.main-none-eabi; seq 1 200000 ;;
    *) echo thumbv8m.main-none-eabi ;;
esac
EOF

# $FUNCTIONS functions; function i has a frame of i bytes.
stub "$WORK/sysroot/lib/rustlib/host/bin/llvm-objdump" <<'EOF'
#!/usr/bin/env bash
awk -v n="$FUNCTIONS" 'BEGIN { for (i = 1; i <= n; i++) printf "%08x <fn%d>:\n   0:\tsub\tsp, #0x%x\n", i, i, i }'
exit "${STUB_OBJDUMP_STATUS:-0}"
EOF

# awk and sort as they are, unless told to fail after their output.
for tool in awk sort; do
    real="$(command -v "$tool")"
    stub "$BIN/$tool" <<EOF
#!/usr/bin/env bash
if [ "\${STUB_FAIL:-}" = $tool ]; then
    # Only the awk of the listing that reads the disassembly, and sort.
    case "$tool \$*" in
        sort*|*"function hex"*) "$real" "\$@"; exit 3 ;;
    esac
fi
exec "$real" "\$@"
EOF
done

# QEMU. STUB_MACHINES: "large" lists mps2-an505 first and then much more than a
# pipe holds; "absent" does not list it. The firmware output depends on the
# name of the image.
stub "$BIN/qemu" <<'EOF'
#!/usr/bin/env bash
case "$*" in
    "-machine help")
        [ "${STUB_MACHINES:-}" = absent ] || echo "mps2-an505           ARM MPS2"
        # exec: a SIGPIPE must end the stub itself, as it would end QEMU.
        [ "${STUB_MACHINES:-}" != large ] || exec seq 1 200000
        exit 0 ;;
    --version) echo "stub QEMU"; exit 0 ;;
esac
kernel="${!#}"
rows() {
    local i
    for ((i = 1; i <= $1; i++)); do echo "$2$i ok=true stack=100 $3"; done
}
case "$kernel" in
    */paths/*) rows 10 p "fnv=00000000 lit=1" ;;
    */stack-usage) rows 3 b "fnv=00000000 lit=1" ;;
    */stack-usage-charts) rows 15 s "fnv=00000000 lit=1" ;;
    */stack-usage-charts-parts) ;; # its rows are counted in the 15 above
    */stack-usage-charts-*) rows 1 "${kernel##*-}" "fnv=00000000 lit=1" ;;
    */stack-usage-data) rows 34 s "check=00000000" ;;
esac
echo DONE
EOF

# run <script> <frames>: exit status in $status, output in $WORK/out and err.
run() {
    rm -f "$WORK/target-added"
    status=0
    env PATH="$BIN:$PATH" QEMU_SYSTEM_ARM="$BIN/qemu" \
        bash "$WORK/tree/scripts/$1" --frames "$2" \
        >"$WORK/out" 2>"$WORK/err" || status=$?
}

failures=0
fail() {
    echo "FAIL: $*" >&2
    sed 's/^/    stderr: /' "$WORK/err" | tail -n 5 >&2
    failures=$((failures + 1))
}

# The rows expected in one table: the $1 largest of $FUNCTIONS frames.
expected_table() {
    local i
    for ((i = FUNCTIONS; i > FUNCTIONS - $1 && i > 0; i--)); do
        printf '| %d | `fn%d` |\n' "$i" "$i"
    done
}

# check_listing <script> <number of tables> <frames>
check_listing() {
    local script="$1" tables="$2" n="$3" t
    run "$script" "$n"
    if [ "$status" -ne 0 ]; then
        fail "$script --frames $n with $FUNCTIONS functions: exit status $status"
        return
    fi
    for ((t = 0; t < tables; t++)); do expected_table "$n"; done >"$WORK/expected"
    grep '^| [0-9]* | `fn' "$WORK/out" >"$WORK/rows" || true
    cmp -s "$WORK/expected" "$WORK/rows" ||
        fail "$script --frames $n: expected $tables table(s) of the $n largest frames, in order"
}

for spec in stack_usage.sh:2 stack_usage_charts.sh:2 stack_usage_data.sh:1; do
    script="${spec%:*}"
    tables="${spec#*:}"
    cp "$SRC/$script" "$WORK/tree/scripts/$script"

    # A listing far larger than a pipe buffer.
    export FUNCTIONS=200000
    check_listing "$script" "$tables" 10

    # More lines asked for than there are.
    export FUNCTIONS=5
    check_listing "$script" "$tables" 10

    # A failing earlier stage of the listing fails the script.
    export FUNCTIONS=200000
    for stage in objdump awk sort; do
        if [ "$stage" = objdump ]; then
            export STUB_OBJDUMP_STATUS=3
        else
            export STUB_FAIL="$stage"
        fi
        run "$script" 10
        unset STUB_OBJDUMP_STATUS STUB_FAIL
        if [ "$status" -ne 3 ]; then
            fail "$script with a failing $stage: exit status $status, expected 3"
        elif ! grep -q '^Largest stack frames' "$WORK/out"; then
            fail "$script with a failing $stage: failed before the listing"
        fi
    done

    export FUNCTIONS=5

    # QEMU's machine list and rustup's target list go on after the match.
    STUB_MACHINES=large run "$script" 1
    [ "$status" -eq 0 ] || fail "$script with a long machine list: exit status $status"
    STUB_TARGETS=large run "$script" 1
    [ "$status" -eq 0 ] && [ ! -e "$WORK/target-added" ] ||
        fail "$script with a long target list: exit status $status, or the installed target was added again"

    # A missing machine or target is still noticed.
    STUB_MACHINES=absent run "$script" 1
    [ "$status" -eq 1 ] && grep -q 'has no mps2-an505 machine' "$WORK/err" ||
        fail "$script without mps2-an505: exit status $status"
    STUB_TARGETS=absent run "$script" 1
    [ "$status" -eq 0 ] && [ -e "$WORK/target-added" ] ||
        fail "$script without the target: exit status $status, or the target was not added"
done

if [ "$failures" -ne 0 ]; then
    echo "$failures check(s) failed" >&2
    exit 1
fi
echo "stack script pipelines: all checks passed"
