#!/usr/bin/env bash
# Measures the stack the three FRDM-MCXA153 board scenarios (line, bar, pie)
# and the anti-aliased and smoothed draw paths (aa_*, smooth_line) use,
# without a board: builds tests/stack-usage for thumbv8m.main-none-eabi
# (Cortex-M33 without FPU, release, opt-level "s", LTO) twice, without and
# with its `paths` feature, and runs both on QEMU mps2-an505 (Cortex-M33).
# The firmware paints the free stack before each scenario and scans it
# afterwards, and reports over semihosting.
#
# Usage: scripts/stack_usage.sh [--max <bytes>] [--max-paths <bytes>] [--frames <n>]
#
#   --max <bytes>  exit non-zero when line32, bar6 or pie5 uses more than
#                  <bytes> of stack beyond its 2092-byte
#                  StaticDataSeries<Point2D, 256>
#   --max-paths <bytes>
#                  the same limit for the aa_* and smooth_line scenarios
#   --frames <n>   also list the <n> largest stack frames of each firmware
#                  (from the disassembly; needs `rustup component add
#                  llvm-tools`, installed on demand)
#
# QEMU is taken from, in order: $QEMU_SYSTEM_ARM, `qemu-system-arm` on PATH,
# or a copy unpacked from the distribution's .deb packages into the
# dependency directory (no root needed; Debian/Ubuntu with apt-get only).
# The dependency directory is $STACK_USAGE_DEPS_DIR, else
# $CONNECTED_DEPS_DIR, else target/stack-usage-deps in the repository.
#
# See tests/stack-usage/README.md for the method and the baseline numbers.
set -euo pipefail

SERIES_BYTES=2092
TARGET=thumbv8m.main-none-eabi

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
CRATE="$ROOT/tests/stack-usage"
DEPS="${STACK_USAGE_DEPS_DIR:-${CONNECTED_DEPS_DIR:-$ROOT/target/stack-usage-deps}}"

max=""
max_paths=""
frames=""
while [ $# -gt 0 ]; do
    case "$1" in
        --max)
            [ $# -ge 2 ] || { echo "error: --max needs a value" >&2; exit 2; }
            max="$2"; shift 2 ;;
        --max=*) max="${1#--max=}"; shift ;;
        --max-paths)
            [ $# -ge 2 ] || { echo "error: --max-paths needs a value" >&2; exit 2; }
            max_paths="$2"; shift 2 ;;
        --max-paths=*) max_paths="${1#--max-paths=}"; shift ;;
        --frames)
            [ $# -ge 2 ] || { echo "error: --frames needs a value" >&2; exit 2; }
            frames="$2"; shift 2 ;;
        --frames=*) frames="${1#--frames=}"; shift ;;
        -h|--help) sed -n '2,27p' "$0" | sed 's/^# \{0,1\}//'; exit 0 ;;
        *) echo "error: unknown argument: $1" >&2; exit 2 ;;
    esac
done
for v in "$max" "$max_paths" "$frames"; do
    if [ -n "$v" ] && ! [[ "$v" =~ ^[0-9]+$ ]]; then
        echo "error: expected a number of bytes/frames, got '$v'" >&2
        exit 2
    fi
done

log() { echo "$*" >&2; }

# For a firmware that did not finish: without link.x all code is
# garbage-collected and QEMU boots an empty image, which locks up.
check_linker_script() {
    grep -aq '\.vector_table' "$1" ||
        log "error: $1 has no .vector_table section: the image was linked without cortex-m-rt's linker script link.x."
}

# --- QEMU -------------------------------------------------------------------

# The output is captured first: `grep -q` on a pipe exits at the first match,
# and under pipefail the writer's SIGPIPE would then read as "not found".
qemu_works() {
    local machines
    machines="$("$@" -machine help 2>/dev/null)" || return 1
    grep -q '^mps2-an505 ' <<<"$machines"
}

# Unpacks qemu-system-arm and the libraries it needs that are not installed
# into $DEPS/qemu-debs/root, from the distribution's packages.
install_qemu_debs() {
    command -v apt-get >/dev/null && command -v dpkg >/dev/null || {
        log "error: no usable qemu-system-arm (with mps2-an505) found, and no apt-get"
        log "       to fetch one. Install QEMU >= 6 or set QEMU_SYSTEM_ARM."
        exit 1
    }
    local dir="$DEPS/qemu-debs"
    mkdir -p "$dir/debs" "$dir/root"
    log "Fetching qemu-system-arm packages into $dir (no root needed)..."
    local pkgs=(qemu-system-arm)
    local p
    while read -r p; do
        case "$p" in
            lib*)
                if ! dpkg-query -W -f='${Status}' "$p" 2>/dev/null | grep -q 'install ok installed'; then
                    pkgs+=("$p")
                fi ;;
        esac
    done < <(apt-cache depends --recurse --no-recommends --no-suggests --no-conflicts \
        --no-breaks --no-replaces --no-enhances qemu-system-arm 2>/dev/null \
        | grep -v '[<:]' | sort -u)
    (cd "$dir/debs" && apt-get download "${pkgs[@]}" >&2)
    local deb
    for deb in "$dir"/debs/*.deb; do
        dpkg -x "$deb" "$dir/root"
    done
}

find_qemu() {
    if [ -n "${QEMU_SYSTEM_ARM:-}" ]; then
        QEMU=("$QEMU_SYSTEM_ARM")
        qemu_works "${QEMU[@]}" || { log "error: $QEMU_SYSTEM_ARM has no mps2-an505 machine"; exit 1; }
        return
    fi
    if command -v qemu-system-arm >/dev/null && qemu_works qemu-system-arm; then
        QEMU=(qemu-system-arm)
        return
    fi
    local root="$DEPS/qemu-debs/root"
    local libs="$root/usr/lib/x86_64-linux-gnu:$root/lib/x86_64-linux-gnu:$root/usr/lib/$(uname -m)-linux-gnu"
    QEMU=(env "LD_LIBRARY_PATH=$libs${LD_LIBRARY_PATH:+:$LD_LIBRARY_PATH}" "$root/usr/bin/qemu-system-arm")
    if [ -x "$root/usr/bin/qemu-system-arm" ] && qemu_works "${QEMU[@]}"; then
        return
    fi
    install_qemu_debs
    qemu_works "${QEMU[@]}" || {
        log "error: the unpacked qemu-system-arm in $root does not run:"
        "${QEMU[@]}" --version >&2 || true
        exit 1
    }
}

# --- Build ------------------------------------------------------------------

# Captured first for the same reason as in qemu_works.
if command -v rustup >/dev/null &&
    ! { targets="$(rustup target list --installed)" && grep -qx "$TARGET" <<<"$targets"; }; then
    log "Installing the $TARGET target..."
    rustup target add "$TARGET" >&2
fi

# Two builds: the base scenarios (line32, bar6, pie5) with the board's chart
# features, and the anti-aliased/smoothed paths with the `paths` feature,
# whose extra chart features would change the base scenarios' code. The
# crate's .cargo/config.toml (target) is found from the working directory, so
# build from inside the crate. The linker script comes from its build.rs.
# --target and --target-dir override CARGO_BUILD_TARGET, CARGO_TARGET_DIR and
# cargo's configuration, so that the images are where ELF and ELF_PATHS point.
log "Building tests/stack-usage (release, $TARGET)..."
(cd "$CRATE" && cargo build --release --locked --quiet --target "$TARGET" \
    --target-dir "$CRATE/target" >&2)
ELF="$CRATE/target/$TARGET/release/stack-usage"
log "Building tests/stack-usage --features paths (release, $TARGET)..."
(cd "$CRATE" && cargo build --release --locked --quiet --target "$TARGET" \
    --target-dir "$CRATE/target/paths" --features paths >&2)
ELF_PATHS="$CRATE/target/paths/$TARGET/release/stack-usage"

find_qemu
log "Running on $("${QEMU[@]}" --version | head -1), machine mps2-an505..."
run_firmware() {
    local out status
    set +e
    out="$(timeout 300 "${QEMU[@]}" -machine mps2-an505 -cpu cortex-m33 -nographic \
        -monitor none -serial none \
        -semihosting-config enable=on,target=native -kernel "$1" 2>&1)"
    status=$?
    set -e
    if [ $status -ne 0 ] || ! grep -q '^DONE$' <<<"$out"; then
        log "error: the firmware $1 did not finish (qemu exit status $status). Output:"
        log "$out"
        check_linker_script "$1"
        exit 1
    fi
    printf '%s\n' "$out"
}
OUT="$(run_firmware "$ELF")"
OUT_PATHS="$(run_firmware "$ELF_PATHS")"

# --- Report -----------------------------------------------------------------

describe() {
    case "$1" in
        line32) echo "line chart, 32 points" ;;
        bar6) echo "bar chart, 6 bars, BarWidth::Fixed(12)" ;;
        pie5) echo "pie chart, 5 slices, radius 28" ;;
        aa_line_*) echo "line32, line width 2, anti-aliased" ;;
        aa_pie_bw) echo "pie5, radius 28, anti-aliased" ;;
        aa_pie_565) echo "pie5, radius 100, anti-aliased" ;;
        aa_donut_bw) echo "pie5, radius 28, donut 14, anti-aliased" ;;
        aa_donut_565) echo "pie5, radius 100, donut 50, anti-aliased" ;;
        aa_scatter_*) echo "32 circle markers, size 6, 1-px border, anti-aliased" ;;
        smooth_line_*) echo "line32, smooth, 8 subdivisions" ;;
        *) echo "$1" ;;
    esac
}

# The 0.4.0 baselines (stack/FNV) of the three base scenarios, from the
# README "before" section. The script fails when the FNV differs or the stack
# is higher; other rows have no reference. The bar6 FNV is newer than 0.4.0
# (there 20baa026): bars now start at zero. pie5's FNV is newer than 0.4.0
# (1d158da2): the centre pixel now has a slice colour.
reference() {
    case "$1" in
        line32) echo "3700/0072c9ca" ;;
        bar6) echo "2352/e7dd3be0" ;;
        pie5) echo "3424/0a974213" ;;
        *) echo "-" ;;
    esac
}

sizes="$(grep '^sizes ' <<<"$OUT" || true)"
paths_sizes="$(grep '^paths sizes ' <<<"$OUT_PATHS" || true)"
echo "Stack used by one draw into a 128x64 BinaryColor frame buffer, and for"
echo "the *_565 scenarios a 320x240 Rgb565 one"
echo "(QEMU mps2-an505, $TARGET, opt-level \"s\", LTO; ${sizes#sizes };"
echo "paths build: ${paths_sizes#paths sizes })"
echo
echo "| Scenario | OK | Peak stack (bytes) | Beyond the ${SERIES_BYTES}-byte series (bytes) | Frame FNV-1a | Lit pixels | Reference (0.4.0) stack/FNV |"
echo "|---|---|---:|---:|---|---:|---|"
over=0
failed=0
rows=0
while read -r name ok stack fnv lit; do
    ok="${ok#ok=}"; stack="${stack#stack=}"; fnv="${fnv#fnv=}"; lit="${lit#lit=}"
    beyond=$((stack - SERIES_BYTES))
    ref="$(reference "$name")"
    echo "| $name: $(describe "$name") | ok=$ok | $stack | $beyond | $fnv | $lit | $ref |"
    if [ "$ref" != "-" ]; then
        if [ "$fnv" != "${ref#*/}" ]; then
            log "FAIL: $name frame FNV $fnv differs from the 0.4.0 reference ${ref#*/}"
            over=1
        fi
        if [ "$stack" -gt "${ref%%/*}" ]; then
            log "FAIL: $name peak stack $stack is above the 0.4.0 reference ${ref%%/*}"
            over=1
        fi
    fi
    rows=$((rows + 1))
    [ "$ok" = "true" ] || { log "error: $name: draw returned an error"; failed=1; }
    case "$name" in
        aa_*|smooth_line_*) limit="$max_paths" ;;
        *) limit="$max" ;;
    esac
    if [ -n "$limit" ] && [ "$beyond" -gt "$limit" ]; then
        log "FAIL: $name uses $beyond bytes beyond the series, limit is $limit"
        over=1
    fi
done < <(grep -hE '^[a-z0-9_]+ ok=(true|false) stack=[0-9]+ ' <<<"$OUT"$'\n'"$OUT_PATHS")
[ "$rows" -eq 13 ] || { log "error: expected 13 scenarios, got $rows"; failed=1; }

if [ -n "$frames" ]; then
    sysroot="$(rustc --print sysroot)"
    objdump="$(ls "$sysroot"/lib/rustlib/*/bin/llvm-objdump 2>/dev/null | head -1 || true)"
    if [ -z "$objdump" ] && command -v rustup >/dev/null; then
        rustup component add llvm-tools >&2
        objdump="$(ls "$sysroot"/lib/rustlib/*/bin/llvm-objdump 2>/dev/null | head -1 || true)"
    fi
    if [ -z "$objdump" ]; then
        log "error: --frames needs llvm-objdump (rustup component add llvm-tools)"
        exit 1
    fi
    list_frames() {
    "$objdump" -d --no-show-raw-insn -C "$1" | awk '
        function hex(s,  i, v) { v = 0; s = tolower(s); for (i = 1; i <= length(s); i++) v = v * 16 + index("0123456789abcdef", substr(s, i, 1)) - 1; return v }
        function flush() { if (fn != "") print frame "\t" fn }
        /^[0-9a-f]+ </ { flush(); fn = $0; sub(/^[0-9a-f]+ </, "", fn); sub(/>:$/, "", fn); frame = 0; n = 0; next }
        fn != "" && n < 12 {
            n++
            if ($0 ~ /\tpush(\.w)?\t\{/) { r = $0; sub(/.*\{/, "", r); sub(/\}.*/, "", r); frame += 4 * split(r, a, ",") }
            else if ($0 ~ /\tstr(\.w)?\t[a-z0-9]+, \[sp, #-4\]!/) { frame += 4 }
            else if ($0 ~ /\tsubw?(\.w)?\tsp, (sp, )?#0x/) { v = $0; sub(/.*#0x/, "", v); sub(/[^0-9a-fA-F].*/, "", v); frame += hex(v) }
        }
        END { flush() }' | sort -rn \
        | awk -F '\t' -v n="$frames" 'NR <= n { f = $2; if (length(f) > 160) f = substr(f, 1, 157) "..."; gsub(/\|/, "\\|", f); printf "| %s | `%s` |\n", $1, f }'
    }
    echo
    echo "Largest stack frames (push + sub sp in each prologue; LTO inlines the"
    echo "chart's draw into the scenario functions draw_line/draw_bars/draw_pie):"
    echo
    echo "| Frame (bytes) | Function |"
    echo "|---:|---|"
    list_frames "$ELF"
    echo
    echo "Largest stack frames of the paths build (the scenario functions are"
    echo "draw_aa_line/draw_aa_pie/draw_aa_scatter/draw_smooth_line, one per"
    echo "color type):"
    echo
    echo "| Frame (bytes) | Function |"
    echo "|---:|---|"
    list_frames "$ELF_PATHS"
fi

[ "$failed" -eq 0 ] || exit 1
[ "$over" -eq 0 ] || exit 1
