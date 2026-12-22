#!/usr/bin/env bash
# Run every desktop example listed in Cargo.toml without a screen.
#
# The examples are built once with all features (which covers the
# required-features of each) and the binaries are then run one after another.
# SDL uses its dummy video driver, and EG_SIMULATOR_DUMP makes
# embedded-graphics-simulator save the first updated frame and end the program.
# What an example does after that first update is therefore not run.
#
# The script fails, naming the example, when one
#   - panics or returns an error,
#   - is still running at the time limit,
#   - ends without saving a picture, or
#   - saves a picture of one single colour.
#
# Usage: scripts/run_examples.sh
# EXAMPLE_TIMEOUT sets the time limit per example in seconds (default 30).
# Needs: cargo, libsdl2-dev, python3 3.11 or newer (tomllib).
set -euo pipefail

# Examples that open no window, so save no picture. Ending without an error is
# all that can be asked of them.
NO_WINDOW=(
    memory_report      # prints type sizes only
    time_provider_demo # prints animation progress only
    simple_line_chart  # draws into memory and fails itself if nothing is drawn
    simple_bar_chart   # same
    simple_pie_chart   # same
)

# Examples whose first frame is of one colour. A panic, an error or a missing
# picture still fails them; only the check of the picture is left out.
MAY_BE_BLANK=(
    real_time_dashboard    # first frame holds one reading; nothing shows yet
    unified_streaming_demo # no data has arrived at time 0
    # Opens its own window and updates it before it draws anything. Remove
    # this line once the demo draws its data first.
    ring_buffer_demo
)

limit=${EXAMPLE_TIMEOUT:-30}
root=$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)
cd "$root"

work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT

# Prints nothing and succeeds if the PNG has at least two colours.
cat >"$work/one_colour.py" <<'EOF'
import struct, sys, zlib

data = open(sys.argv[1], "rb").read()
pos, idat = 8, b""
while pos < len(data):
    size, kind = struct.unpack(">I4s", data[pos : pos + 8])
    body = data[pos + 8 : pos + 8 + size]
    if kind == b"IHDR":
        width, height, depth, colour, _, _, interlace = struct.unpack(">IIBBBBB", body)
    elif kind == b"IDAT":
        idat += body
    pos += size + 12
if depth != 8 or colour not in (0, 2, 6) or interlace:
    sys.exit(f"unsupported PNG: depth {depth}, colour type {colour}")
bpp = {0: 1, 2: 3, 6: 4}[colour]
raw = zlib.decompress(idat)
stride = width * bpp
prev = bytearray(stride)
first = None
# Undo the PNG row filters, stopping at the first row with a second colour.
for y in range(height):
    start = y * (stride + 1)
    mode = raw[start]
    row = bytearray(raw[start + 1 : start + 1 + stride])
    for i in range(stride if mode else 0):
        a = row[i - bpp] if i >= bpp else 0
        b = prev[i]
        c = prev[i - bpp] if i >= bpp else 0
        if mode == 1:
            add = a
        elif mode == 2:
            add = b
        elif mode == 3:
            add = (a + b) // 2
        else:
            p = a + b - c
            pa, pb, pc = abs(p - a), abs(p - b), abs(p - c)
            add = a if pa <= pb and pa <= pc else b if pb <= pc else c
        row[i] = (row[i] + add) & 255
    if first is None:
        first = bytes(row[:bpp]) * width
    if row != first:
        sys.exit(0)
    prev = row
sys.exit("one single colour")
EOF

names=$(python3 -I -c '
import tomllib
with open("Cargo.toml", "rb") as f:
    for example in tomllib.load(f)["example"]:
        print(example["name"])
')

SECONDS=0
cargo build --examples --all-features
build_time=$SECONDS
bin_dir=$(cargo metadata --no-deps --format-version 1 |
    python3 -I -c 'import json, sys; print(json.load(sys.stdin)["target_directory"])')/debug/examples

listed() {
    local wanted=$1 item
    shift
    for item in "$@"; do
        [ "$item" = "$wanted" ] && return 0
    done
    return 1
}

failed=()
count=0
for name in $names; do
    count=$((count + 1))
    dir="$work/$name"
    mkdir "$dir"
    started=$SECONDS
    status=0
    # Run inside the example's own directory: with the `capture` feature some
    # examples write below docs/assets of the current directory.
    (cd "$dir" &&
        SDL_VIDEODRIVER=dummy EG_SIMULATOR_DUMP="$dir/dump.png" \
            timeout --kill-after=5 "$limit" "$bin_dir/$name") \
        </dev/null >"$dir/log" 2>&1 || status=$?

    problem=""
    if [ "$status" -eq 124 ] || [ "$status" -eq 137 ]; then
        problem="no end within ${limit} s (exit $status)"
    elif [ "$status" -eq 101 ]; then
        problem="panicked (exit 101)"
    elif [ "$status" -ne 0 ]; then
        problem="failed (exit $status)"
    elif listed "$name" "${NO_WINDOW[@]}"; then
        :
    elif [ ! -s "$dir/dump.png" ]; then
        problem="ended without saving a picture"
    elif ! listed "$name" "${MAY_BE_BLANK[@]}"; then
        problem=$(python3 -I "$work/one_colour.py" "$dir/dump.png" 2>&1) || true
        [ -z "$problem" ] || problem="bad picture: $problem"
    fi

    if [ -z "$problem" ]; then
        printf 'ok    %-28s %3ds\n' "$name" $((SECONDS - started))
    else
        printf 'FAIL  %-28s %3ds  %s\n' "$name" $((SECONDS - started)) "$problem"
        tail -n 20 "$dir/log" | sed 's/^/      | /'
        failed+=("$name")
    fi
done

echo "$count examples, ${#failed[@]} failed; build ${build_time} s, total ${SECONDS} s"
if [ "${#failed[@]}" -ne 0 ]; then
    echo "Failed: ${failed[*]}" >&2
    exit 1
fi
