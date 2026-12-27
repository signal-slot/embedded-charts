#!/usr/bin/env bash
# Make the documentation pictures, unattended and without a screen: runs each
# example with SDL_VIDEODRIVER=dummy and a time limit, collects what it wrote,
# and prints a summary table. Goes on after a failing example and exits
# non-zero when any picture was not made or is a single colour; such a picture
# is not copied, so an older one in the output directory stays as it was.
#
# Usage: scripts/generate_assets.sh [--gifs-only] [--only <picture>]... [<output-dir>]
#        scripts/generate_assets.sh --check-readme
#
#   <output-dir>      where the pictures go (default: docs/assets of the repository)
#   --gifs-only       make only the animations (what scripts/capture_gifs.sh does)
#   --only <picture>  make only this picture; may be repeated. <picture> is a name
#                     from the table below, e.g. line_chart_example.png or
#                     v0.3.0/dashboard_layouts.gif. An unknown name stops the
#                     script before anything is made and lists the valid names.
#                     With --gifs-only the picture has to be an animation.
#   --check-readme    make nothing: compare the table with the pictures README.md
#                     refers to under docs/assets, and print the pictures without
#                     a row and the rows README.md does not use. Exits non-zero
#                     only for a picture without a row. Takes no other argument
#                     and needs neither cargo nor SDL2.
#
# Needs cargo, the SDL2 development files, `timeout` (coreutils) and python3
# (standard library only, to check the pictures).
#
# How an example is captured:
#   - examples with capture code (examples/common) write their picture to
#     docs/assets/ under the current directory, named after the window title.
#     Each one runs in its own scratch directory. SIGTERM at the time limit
#     reaches SDL as "close the window", which is when animations are saved.
#   - the others are given EG_SIMULATOR_DUMP: the simulator saves the first
#     window update and exits.
set -euo pipefail

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"

# picture (relative to the output directory)|example|features|mode|time limit (s)|file the example writes
#   window  capture code of the example; it writes docs/assets/<file>
#   dump    no capture code; EG_SIMULATOR_DUMP
# The features include each example's required-features (Cargo.toml).
rows=(
    "theme_showcase_-_all_themes.png|theme_showcase|std,capture,line,bar,pie|window|8|theme_showcase_-_all_themes.png"
    "line_chart_example.png|line_chart|std,capture,line|window|8|line_chart_example.png"
    "bar_chart_example.png|bar_chart|std,capture,bar|window|8|bar_chart_example.png"
    "pie_chart_example.png|pie_chart|std,capture,pie|window|8|pie_chart_example.png"
    "donut_chart_examples_-_storage_usage.png|donut_chart|std,capture,pie|window|8|donut_chart_examples_-_storage_usage.png"
    "temperature_over_time_-_smooth_curve.png|smooth_curve_demo|std,capture,line|window|8|temperature_over_time_-_smooth_curve.png"
    "basic_gauge_chart.png|gauge_chart|std,capture,gauge|window|8|basic_gauge_chart.png"
    "scatter_chart_demo_-_auto-cycling_between_basic_and_clustered_modes.gif|scatter_chart|std,capture,scatter|window|12|scatter_chart_demo_-_auto-cycling_between_basic_and_clustered_modes.gif"
    "production_ready_demo_-_auto_redraw.gif|production_ready_demo|std,capture,line|window|30|production_ready_demo_-_auto_redraw.gif"
    "system_dashboard.gif|multi_series_dashboard|std,capture,line,bar,animations|window|8|system_dashboard.gif"
    "iot_sensor_dashboard.gif|real_time_dashboard|std,capture,line,gauge,animations|window|12|iot_sensor_dashboard.gif"
    "streaming_animation_demo.gif|streaming_animation_demo|std,capture,line,animations|window|20|streaming_animation_demo.gif"
    "ring_buffer_demo.gif|ring_buffer_demo|std,line|window|120|ring_buffer_demo.gif"
    # 8 layouts, 3 s each.
    "v0.3.0/dashboard_layouts.gif|dashboard_layouts_showcase|std,capture|window|25|dashboard_layouts_showcase.gif"
    "v0.3.0/gradient_showcase.png|gradient_showcase|std,capture,bar,color-support|dump|30|-"
)

gifs_only=0
check_readme=0
only=()
out=""
while [ $# -gt 0 ]; do
    case "$1" in
        --gifs-only) gifs_only=1; shift ;;
        --only)
            [ $# -ge 2 ] || { echo "error: --only needs a picture name" >&2; exit 2; }
            only+=("$2"); shift 2 ;;
        --check-readme) check_readme=1; shift ;;
        -h|--help) sed -n '2,/^set /p' "$0" | sed '$d; s/^# \{0,1\}//'; exit 0 ;;
        -*) echo "error: unknown argument: $1" >&2; exit 2 ;;
        *)
            [ -z "$out" ] || { echo "error: more than one output directory" >&2; exit 2; }
            out="$1"; shift ;;
    esac
done

pictures=()
for row in "${rows[@]}"; do
    pictures+=("${row%%|*}")
done

# is_one_of name list...
is_one_of() {
    local name=$1 item
    shift
    for item in "$@"; do
        [ "$item" != "$name" ] || return 0
    done
    return 1
}

if [ "$check_readme" -eq 1 ]; then
    if [ "$gifs_only" -eq 1 ] || [ ${#only[@]} -gt 0 ] || [ -n "$out" ]; then
        echo "error: --check-readme takes no other argument" >&2
        exit 2
    fi
    # grep exits 1 when nothing matches, 2 when it cannot read README.md.
    refs=$(grep -oE "docs/assets/[^\"'()<> ]+\.(png|gif|jpe?g|svg|webp)" "$root/README.md" |
        sed 's|^docs/assets/||' | LC_ALL=C sort -u) || [ $? -eq 1 ]
    used=()
    [ -z "$refs" ] || mapfile -t used <<<"$refs"
    no_row=0 unused=0
    for picture in "${used[@]}"; do
        is_one_of "$picture" "${pictures[@]}" && continue
        echo "error: README.md refers to docs/assets/$picture, which has no row" >&2
        no_row=$((no_row + 1))
    done
    for picture in "${pictures[@]}"; do
        is_one_of "$picture" "${used[@]}" && continue
        echo "note: README.md does not use the row $picture"
        unused=$((unused + 1))
    done
    echo "README.md pictures: ${#used[@]}, without a row: $no_row; rows: ${#pictures[@]}, unused: $unused"
    [ "$no_row" -eq 0 ]
    exit
fi

for name in "${only[@]}"; do
    if ! is_one_of "$name" "${pictures[@]}"; then
        {
            echo "error: unknown picture: $name"
            echo "valid names:"
            printf '  %s\n' "${pictures[@]}"
        } >&2
        exit 2
    fi
    if [ "$gifs_only" -eq 1 ] && [[ "$name" != *.gif ]]; then
        echo "error: --gifs-only makes no still picture: $name" >&2
        exit 2
    fi
done
out="${out:-$root/docs/assets}"

missing=()
for tool in cargo timeout python3; do
    command -v "$tool" >/dev/null 2>&1 || missing+=("$tool")
done
if [ ${#missing[@]} -gt 0 ]; then
    echo "error: missing tool(s): ${missing[*]}" >&2
    exit 2
fi

mkdir -p "$out/v0.3.0"
out="$(cd "$out" && pwd)"
[ -n "${TMPDIR:-}" ] || mkdir -p "$root/target"
work="$(mktemp -d "${TMPDIR:-$root/target}/generate_assets.XXXXXX")"

export SDL_VIDEODRIVER=dummy
unset CAPTURE_GIF EG_SIMULATOR_CHECK EG_SIMULATOR_CHECK_RAW EG_SIMULATOR_DUMP EG_SIMULATOR_DUMP_RAW

# Prints "ok" or "blank" (one colour in the whole PNG, or in all GIF frames);
# fails on a file it cannot read, e.g. a truncated one.
check_picture() {
    python3 -I - "$1" <<'PY'
import struct, sys, zlib

def png_is_blank(d):
    assert d[:8] == b"\x89PNG\r\n\x1a\n", "not a PNG"
    i, idat, ihdr, palette = 8, b"", None, b""
    while True:
        n, kind = struct.unpack(">I4s", d[i:i + 8])
        body = d[i + 8:i + 8 + n]
        i += n + 12
        if kind == b"IHDR":
            ihdr = struct.unpack(">IIBBBBB", body)
        elif kind == b"IDAT":
            idat += body
        elif kind == b"IEND":
            break
    w, h, depth, color, _, _, interlace = ihdr
    assert depth == 8 and interlace == 0, "unsupported PNG layout"
    bpp = {0: 1, 2: 3, 3: 1, 4: 2, 6: 4}[color]
    raw, stride = zlib.decompress(idat), w * bpp
    prev, first = bytearray(stride), None
    for y in range(h):
        start = y * (stride + 1)
        f, line = raw[start], bytearray(raw[start + 1:start + 1 + stride])
        assert len(line) == stride, "short PNG data"
        for x in range(stride):
            a = line[x - bpp] if x >= bpp else 0
            b = prev[x]
            c = prev[x - bpp] if x >= bpp else 0
            if f == 1:
                p = a
            elif f == 2:
                p = b
            elif f == 3:
                p = (a + b) // 2
            elif f == 4:
                e = a + b - c
                p = min((a, b, c), key=lambda v: abs(e - v))
            else:
                p = 0
            line[x] = (line[x] + p) & 255
        first = first or bytes(line[:bpp])
        if line != first * w:
            return False
        prev = line
    return True

def gif_frames(d):
    assert d[:3] == b"GIF", "not a GIF"
    i, global_table = 13, b""
    if d[10] & 0x80:
        size = 3 << ((d[10] & 7) + 1)
        global_table, i = d[i:i + size], i + size

    def blocks(i):
        data = bytearray()
        while d[i]:
            data += d[i + 1:i + 1 + d[i]]
            i += d[i] + 1
        return bytes(data), i + 1

    frames = []
    while d[i] != 0x3B:
        if d[i] == 0x21:
            _, i = blocks(i + 2)
            continue
        assert d[i] == 0x2C, "bad GIF block"
        flags, table, i = d[i + 9], global_table, i + 10
        if flags & 0x80:
            size = 3 << ((flags & 7) + 1)
            table, i = d[i:i + size], i + size
        min_size = d[i]
        data, i = blocks(i + 1)
        frames.append((table, min_size, data))
    assert frames, "GIF without frames"
    return frames

def lzw_indices(min_size, data):
    clear = 1 << min_size
    bits = n = 0
    size, entries, prev = min_size + 1, None, None
    for byte in data:
        bits |= byte << n
        n += 8
        while n >= size:
            code = bits & ((1 << size) - 1)
            bits >>= size
            n -= size
            if code == clear:
                entries = [bytes([v]) for v in range(clear)] + [b"", b""]
                size, prev = min_size + 1, None
                continue
            if code == clear + 1:
                return
            entry = entries[code] if code < len(entries) else prev + prev[:1]
            if prev is not None and len(entries) < 4096:
                entries.append(prev + entry[:1])
                if len(entries) == 1 << size and size < 12:
                    size += 1
            prev = entry
            yield entry

def gif_is_blank(d):
    colors = set()
    for table, min_size, data in gif_frames(d):
        seen = set()
        for entry in lzw_indices(min_size, data):
            for v in set(entry) - seen:
                seen.add(v)
                colors.add(table[3 * v:3 * v + 3])
            if len(colors) > 1:
                return False
    return True

with open(sys.argv[1], "rb") as f:
    d = f.read()
blank = (gif_is_blank if sys.argv[1].endswith(".gif") else png_is_blank)(d)
print("blank" if blank else "ok")
PY
}

# A debug build on purpose: the capture code records one frame per loop and
# stamps it as 100 ms, so a release build (about 40 frames a second) gives
# animations several times too long and large. Only the crates that encode the
# GIF are optimised.
cargo_config=()
for crate in image gif color_quant weezl; do
    cargo_config+=(--config "profile.dev.package.$crate.opt-level=3")
done

results=()
failed=0

# record picture status [reason]
record() {
    results+=("$2|$1|${3:-}")
    [ "$2" = MADE ] || failed=1
    echo "    $2 $1${3:+: $3}"
}

# The log of a failed step stays in $work/<example>.log.
make_picture() {
    local picture=$1 example=$2 features=$3 mode=$4 limit=$5 file=$6
    local log="$work/$example.log" stage="$work/$example" build exe made status=0

    echo "==> $picture (cargo run --example $example --features $features)"
    if ! build=$(cd "$root" && cargo build "${cargo_config[@]}" --example "$example" \
        --features "$features" --message-format=json-render-diagnostics 2>"$log"); then
        tail -n 15 "$log" | sed 's/^/    /'
        record "$picture" FAILED "does not build"
        return
    fi
    exe=$(sed -n 's/.*"executable":"\([^"]*\)".*/\1/p' <<<"$build" | tail -n 1)

    mkdir -p "$stage/docs/assets"
    local env_args=()
    if [ "$mode" = dump ]; then
        made="$stage/dump.png"
        env_args=("EG_SIMULATOR_DUMP=$made")
    else
        made="$stage/docs/assets/$file"
        [[ "$file" != *.gif ]] || env_args=("CAPTURE_GIF=1")
    fi

    # The second limit covers the encoding of an animation after SIGTERM.
    (cd "$stage" && env "${env_args[@]}" timeout --foreground --preserve-status --kill-after=300 "$limit" "$exe") \
        >>"$log" 2>&1 </dev/null || status=$?

    if [ "$status" -ne 0 ]; then
        tail -n 15 "$log" | sed 's/^/    /'
        record "$picture" FAILED "the example exited with status $status"
    elif [ ! -s "$made" ]; then
        local others
        others=$(cd "$stage" && find . -type f \( -name '*.png' -o -name '*.gif' \) -printf '%f ')
        record "$picture" FAILED "no ${file/#-/dump} written${others:+ (wrote $others)}"
    elif ! status=$(check_picture "$made" 2>>"$log"); then
        record "$picture" FAILED "the file written cannot be read"
    elif [ "$status" = blank ]; then
        record "$picture" BLANK "single colour"
    elif ! cp "$made" "$out/$picture" 2>>"$log"; then
        record "$picture" FAILED "cannot write $out/$picture"
    else
        record "$picture" MADE
    fi
    rm -rf "$stage"
}

for row in "${rows[@]}"; do
    IFS='|' read -r picture example features mode limit file <<<"$row"
    if [ "$gifs_only" -eq 1 ] && [[ "$picture" != *.gif ]]; then
        continue
    fi
    if [ ${#only[@]} -gt 0 ] && ! is_one_of "$picture" "${only[@]}"; then
        continue
    fi
    make_picture "$picture" "$example" "$features" "$mode" "$limit" "$file"
done

echo
printf '%-7s %s\n' RESULT PICTURE
for r in "${results[@]}"; do
    IFS='|' read -r status picture reason <<<"$r"
    printf '%-7s %s\n' "$status" "$picture${reason:+  ($reason)}"
done
echo
echo "Output directory: $out"

if [ "$failed" -ne 0 ]; then
    echo "Some pictures were not made; logs are in $work" >&2
    exit 1
fi
rm -rf "$work"
