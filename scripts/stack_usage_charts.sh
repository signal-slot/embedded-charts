#!/usr/bin/env bash
# Measures the stack that the chart types the board harness does not cover
# (gauge, scatter, stacked bars/lines, curve, heatmap, box plot, error bars,
# legend + axes + grid, dashboard layout) use, without a board: builds
# tests/stack-usage-charts for thumbv8m.main-none-eabi
# (Cortex-M33 without FPU, release, opt-level "s", LTO) and runs it on QEMU
# mps2-an505 (Cortex-M33). The firmware paints the free stack before each
# scenario and scans it afterwards, and reports over semihosting.
#
# Usage: scripts/stack_usage_charts.sh [--max <bytes>] [--frames [<n>]]
#                                      [--backend <name>] [--target <triple>]
#                                      [--check]
#
#   --backend <name>  math backend of the library: floating-point (default),
#                  fixed-point, integer-math, cordic-math or libm-math
#   --target <triple>  thumbv8m.main-none-eabi (default), or
#                  thumbv6m-none-eabi: ARMv6-M code, run on the Cortex-M3
#                  model of mps2-an385 (emulated, not a Cortex-M0)
#   --max <bytes>  exit non-zero when any scenario uses more than <bytes> of
#                  stack in total
#   --check        exit non-zero when a scenario uses more stack than its limit
#                  in tests/stack-usage-charts/limits.txt, has no limit there,
#                  or a limit there has no scenario (floating-point and the
#                  default target only)
#   --frames [<n>] also list the <n> largest stack frames of the firmware
#                  (20 when <n> is omitted)
#                  (from the disassembly; needs `rustup component add
#                  llvm-tools`, installed on demand)
#
# QEMU is taken from, in order: $QEMU_SYSTEM_ARM, `qemu-system-arm` on PATH,
# or a copy unpacked from the distribution's .deb packages into the
# dependency directory (no root needed; Debian/Ubuntu with apt-get only).
# The dependency directory is $STACK_USAGE_DEPS_DIR, else
# $CONNECTED_DEPS_DIR, else target/stack-usage-deps in the repository.
#
# See tests/stack-usage-charts/README.md; the method is that of
# tests/stack-usage (scripts/stack_usage.sh).
set -euo pipefail

EXPECTED_ROWS=35
# Scenarios with a firmware image (a cargo feature) of their own. griddashed is
# the parts image with a dashed grid; only its own row is reported.
SOLO=(linetickgrid linedatagrid scattertickgrid stackedbarinplace stackedlineinplace
    legendbuilder legendnew gaugezones8 curvemax errorbarsonly legendbuilder16
    compactbuilder8 panelcustomgrid line32 line32panel curve16own curve16panel
    dashboard2x2own dashboard2x2panel griddashed)

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
CRATE="$ROOT/tests/stack-usage-charts"
LIMITS="$CRATE/limits.txt"
DEPS="${STACK_USAGE_DEPS_DIR:-${CONNECTED_DEPS_DIR:-$ROOT/target/stack-usage-deps}}"

max=""
frames=""
check=""
backend="floating-point"
TARGET=thumbv8m.main-none-eabi
while [ $# -gt 0 ]; do
    case "$1" in
        --max)
            [ $# -ge 2 ] || { echo "error: --max needs a value" >&2; exit 2; }
            max="$2"; shift 2 ;;
        --max=*) max="${1#--max=}"; shift ;;
        --frames)
            case "${2-}" in
                ""|-*) frames=20; shift ;;
                *) frames="$2"; shift 2 ;;
            esac ;;
        --frames=*) frames="${1#--frames=}"; shift ;;
        --check) check=1; shift ;;
        --backend)
            [ $# -ge 2 ] || { echo "error: --backend needs a value" >&2; exit 2; }
            backend="$2"; shift 2 ;;
        --backend=*) backend="${1#--backend=}"; shift ;;
        --target)
            [ $# -ge 2 ] || { echo "error: --target needs a value" >&2; exit 2; }
            TARGET="$2"; shift 2 ;;
        --target=*) TARGET="${1#--target=}"; shift ;;
        -h|--help) sed -n "2,37p" "$0" | sed 's/^# \{0,1\}//'; exit 0 ;;
        *) echo "error: unknown argument: $1" >&2; exit 2 ;;
    esac
done
case "$backend" in
    floating-point|fixed-point|integer-math|cordic-math|libm-math) ;;
    *) echo "error: unknown backend '$backend' (floating-point, fixed-point, integer-math, cordic-math, libm-math)" >&2; exit 2 ;;
esac
case "$TARGET" in
    thumbv8m.main-none-eabi) MACHINE=mps2-an505 CPU=cortex-m33 ;;
    thumbv6m-none-eabi) MACHINE=mps2-an385 CPU=cortex-m3 ;;
    *) echo "error: unknown target '$TARGET' (thumbv8m.main-none-eabi, thumbv6m-none-eabi)" >&2; exit 2 ;;
esac
for v in "$max" "$frames"; do
    if [ -n "$v" ] && ! [[ "$v" =~ ^[0-9]+$ ]]; then
        echo "error: expected a number of bytes/frames, got '$v'" >&2
        exit 2
    fi
done

log() { echo "$*" >&2; }

# Checked before the build, which takes a while.
if [ -n "$check" ]; then
    [ "$TARGET" = thumbv8m.main-none-eabi ] ||
        { log "error: --check has limits measured for ARMv8-M (thumbv8m.main-none-eabi) only, not $TARGET"; exit 2; }
    [ "$backend" = floating-point ] ||
        { log "error: --check has limits for the floating-point backend only, not $backend"; exit 2; }
    [ -r "$LIMITS" ] || { log "error: --check cannot read $LIMITS"; exit 2; }
fi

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
    grep -q "^$MACHINE " <<<"$machines"
}

# Unpacks qemu-system-arm and the libraries it needs that are not installed
# into $DEPS/qemu-debs/root, from the distribution's packages.
install_qemu_debs() {
    command -v apt-get >/dev/null && command -v dpkg >/dev/null || {
        log "error: no usable qemu-system-arm (with $MACHINE) found, and no apt-get"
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
        qemu_works "${QEMU[@]}" || { log "error: $QEMU_SYSTEM_ARM has no $MACHINE machine"; exit 1; }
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

log "Building tests/stack-usage-charts (release, $TARGET)..."
# The crate's .cargo/config.toml (target) is found from the working directory,
# so build from inside the crate. The linker script comes from its build.rs.
# Every build passes --target-dir, which overrides CARGO_TARGET_DIR and cargo's
# configuration, so that the image is where ELF points.
(cd "$CRATE" && cargo build --release --locked --quiet --target "$TARGET" --target-dir "$CRATE/target" --no-default-features --features "$backend" >&2)
ELF="$CRATE/target/$TARGET/release/stack-usage-charts"
# The legend/axes/grid part scenarios are a second image (feature "parts"):
# in the same image they would share one LineChart::draw with the combined
# scenario and change how LTO inlines it, moving the existing numbers.
PARTS_ELF="$CRATE/target/$TARGET/release/stack-usage-charts-parts"
cp "$ELF" "$ELF.main"
(cd "$CRATE" && cargo build --release --locked --quiet --target "$TARGET" --target-dir "$CRATE/target" --no-default-features --features "$backend,parts" >&2)
cp "$ELF" "$PARTS_ELF"
for name in "${SOLO[@]}"; do
    (cd "$CRATE" && cargo build --release --locked --quiet --target "$TARGET" --target-dir "$CRATE/target" --no-default-features --features "$backend,$name" >&2)
    cp "$ELF" "$CRATE/target/$TARGET/release/stack-usage-charts-$name"
done
mv "$ELF.main" "$ELF"

find_qemu
log "Running on $("${QEMU[@]}" --version | head -1), machine $MACHINE..."
set +e
OUT="$(timeout 300 "${QEMU[@]}" -machine "$MACHINE" -cpu "$CPU" -nographic \
    -monitor none -serial none \
    -semihosting-config enable=on,target=native -kernel "$ELF" 2>&1)"
status=$?
set -e
if [ $status -ne 0 ] || ! grep -q '^DONE$' <<<"$OUT"; then
    log "error: the firmware did not finish (qemu exit status $status). Output:"
    log "$OUT"
    check_linker_script "$ELF"
    exit 1
fi
set +e
POUT="$(timeout 300 "${QEMU[@]}" -machine "$MACHINE" -cpu "$CPU" -nographic \
    -monitor none -serial none \
    -semihosting-config enable=on,target=native -kernel "$PARTS_ELF" 2>&1)"
status=$?
set -e
if [ $status -ne 0 ] || ! grep -q '^DONE$' <<<"$POUT"; then
    log "error: the parts firmware did not finish (qemu exit status $status). Output:"
    log "$POUT"
    check_linker_script "$PARTS_ELF"
    exit 1
fi
OUT="$OUT"$'\n'"$POUT"
for name in "${SOLO[@]}"; do
    set +e
    SOUT="$(timeout 300 "${QEMU[@]}" -machine "$MACHINE" -cpu "$CPU" -nographic \
        -monitor none -serial none \
        -semihosting-config enable=on,target=native \
        -kernel "$CRATE/target/$TARGET/release/stack-usage-charts-$name" 2>&1)"
    status=$?
    set -e
    if [ $status -ne 0 ] || ! grep -q '^DONE$' <<<"$SOUT"; then
        log "error: the $name firmware did not finish (qemu exit status $status). Output:"
        log "$SOUT"
        check_linker_script "$CRATE/target/$TARGET/release/stack-usage-charts-$name"
        exit 1
    fi
    [ "$name" != griddashed ] || SOUT="$(grep '^griddashed' <<<"$SOUT" || true)"
    OUT="$OUT"$'\n'"$SOUT"
done

# --- Report -----------------------------------------------------------------

describe() {
    case "$1" in
        gauge) echo "semicircle, default style, 3 threshold zones" ;;
        scatter32) echo "scatter chart, 32 points" ;;
        stackedbar3x6) echo "stacked bars, 3 layers x 6" ;;
        stackedline3x16) echo "stacked lines/area, 3 layers x 16" ;;
        curve16) echo "curve chart, 16 points, default interpolation" ;;
        heatmap8x4) echo "heatmap, 8x4 grid" ;;
        boxplot5) echo "box plot, 5 categories" ;;
        errorbars8) echo "error bars, 8 points over a line chart" ;;
        legendaxesgrid) echo "line chart + linear axes + grid + 3-entry legend" ;;
        partsplain) echo "parts image: plain line chart (32 points)" ;;
        legendonly) echo "parts image: line chart + 3-entry legend only" ;;
        axesonly) echo "parts image: line chart + linear axes only" ;;
        gridonly) echo "parts image: line chart + grid only" ;;
        partsall) echo "parts image: line chart + axes + grid + legend" ;;
        linetickgrid) echo "own image: line chart + linear axes + tick-based grid" ;;
        linedatagrid) echo "own image: line chart + linear axes + data-unit grid" ;;
        scattertickgrid) echo "own image: scatter chart + linear axes + tick-based grid" ;;
        stackedbarinplace) echo "own image: stacked bars, 3 layers x 6, data in place, draw call" ;;
        stackedlineinplace) echo "own image: stacked lines/area, 3 layers x 16, data in place, draw call" ;;
        legendbuilder) echo "own image: 3-entry StandardLegend from the builder, rendered without a chart" ;;
        legendnew) echo "own image: 3-entry StandardLegend from new + add_entry, rendered without a chart" ;;
        gaugezones8) echo "own image: gauge with the maximum of 8 threshold zones" ;;
        curvemax) echo "own image: curve chart, 128 points, area, markers, axes, grid" ;;
        errorbarsonly) echo "own image: error bars in x and y, 8 points, without a chart" ;;
        legendbuilder16) echo "own image: 16-entry StandardLegend from a builder chain, rendered without a chart" ;;
        compactbuilder8) echo "own image: 8-entry CompactLegend from a builder chain, size and symbols" ;;
        panelcustomgrid) echo "own image: line chart in a dashboard panel, 64+64 line custom grid" ;;
        dashboard2x2) echo "2x2 SimpleDashboard: line, scatter, gauge, heatmap" ;;
        line32) echo "own image: plain line chart, 32 points" ;;
        line32panel) echo "own image: line32 through a PanelTarget" ;;
        curve16own) echo "own image: curve16, the direct counterpart of curve16panel" ;;
        curve16panel) echo "own image: curve16 through a PanelTarget" ;;
        dashboard2x2own) echo "own image: dashboard2x2, the direct counterpart of dashboard2x2panel" ;;
        dashboard2x2panel) echo "own image: dashboard2x2 through a PanelTarget" ;;
        griddashed) echo "own parts image: line chart + dashed grid only" ;;
        *) echo "$1" ;;
    esac
}

sizes="$(grep -m1 '^sizes ' <<<"$OUT" || true)"
echo "Stack used by one draw into a 128x64 BinaryColor frame buffer, including the"
echo "data each scenario builds on its own stack"
echo "(QEMU $MACHINE, $TARGET, math backend $backend, opt-level \"s\", LTO; ${sizes#sizes })"
echo
echo "| Scenario | Peak stack (bytes) | Frame FNV-1a | Lit pixels |"
echo "|---|---:|---|---:|"
over=0
failed=0
rows=0
peaks=""
while read -r name ok stack fnv lit; do
    ok="${ok#ok=}"; stack="${stack#stack=}"; fnv="${fnv#fnv=}"; lit="${lit#lit=}"
    echo "| $name: $(describe "$name") | $stack | $fnv | $lit |"
    rows=$((rows + 1))
    peaks+="$name $stack"$'\n'
    [ "$ok" = "true" ] || { log "error: $name: draw returned an error"; failed=1; }
    if [ -n "$max" ] && [ "$stack" -gt "$max" ]; then
        log "FAIL: $name uses $stack bytes, limit is $max"
        over=1
    fi
done < <(grep -E '^[a-z0-9]+ ok=(true|false) stack=[0-9]+ ' <<<"$OUT")
[ "$rows" -eq "$EXPECTED_ROWS" ] || { log "error: expected $EXPECTED_ROWS scenarios, got $rows"; failed=1; }

echo
echo "The two inplace rows start at the draw call: data, chart and drawing. Filling the"
echo "data and building the chart, before it, peak at (not checked by --max):"
while read -r _ name stack; do
    echo "- $name: ${stack#stack=} bytes"
done < <(grep '^setup ' <<<"$OUT")

# --check: compares the "name stack" lines of the table with limits.txt and
# reports every mismatch, not only the first one.
if [ -n "$check" ]; then
    awk '
    FILENAME != "-" {
        sub(/#.*/, "")
        if (NF == 0) next
        if (NF != 2 || $2 !~ /^[0-9]+$/) { print "FAIL: limits.txt line " FNR " is not \"<scenario> <bytes>\""; bad = 1; next }
        if ($1 in limit) { print "FAIL: " $1 " has more than one limit (limits.txt line " FNR ")"; bad = 1; next }
        limit[$1] = $2; names[++n] = $1
        next
    }
    NF == 2 {
        seen[$1] = 1
        if (!($1 in limit)) { print "FAIL: " $1 " uses " $2 " bytes and has no limit in limits.txt"; bad = 1 }
        else if ($2 + 0 > limit[$1] + 0) { print "FAIL: " $1 " uses " $2 " bytes, limit is " limit[$1]; bad = 1 }
    }
    END {
        for (i = 1; i <= n; i++)
            if (!(names[i] in seen)) { print "FAIL: limits.txt has a limit for " names[i] ", which is not a scenario"; bad = 1 }
        exit bad
    }' "$LIMITS" - <<<"$peaks" >&2 || over=1
fi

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
        local title="$1" elf="$2"
        echo
        echo "$title"
        echo
        echo "| Frame (bytes) | Function |"
        echo "|---:|---|"
        "$objdump" -d --no-show-raw-insn -C "$elf" | awk '
        function hex(s,  i, v) { v = 0; s = tolower(s); for (i = 1; i <= length(s); i++) v = v * 16 + index("0123456789abcdef", substr(s, i, 1)) - 1; return v }
        /^[0-9a-f]+ </ { fn = $0; sub(/^[0-9a-f]+ </, "", fn); sub(/>:$/, "", fn); name[++k] = fn; n = 0; split("", pool); next }
        # ARMv6-M takes a frame above 508 bytes from a literal: `ldr rN, [pc, ..]`
        # and `add sp, rN`. The `.word` follows the code, so resolve it at the end.
        /\t\.word\t0x/ { at = $1; sub(/:$/, "", at); v = $0; sub(/.*\.word\t0x/, "", v); word[at] = hex(v); next }
        fn != "" && n < 12 {
            n++
            if ($0 ~ /\tldr\tr[0-7], \[pc.*@ 0x/) { r = $0; sub(/.*\tldr\t/, "", r); sub(/,.*/, "", r); at = $0; sub(/.*@ 0x/, "", at); sub(/ .*/, "", at); pool[r] = at }
            else if ($0 ~ /\tadd\tsp, r[0-7]$/) { r = $NF; if (r in pool) lit[k] = lit[k] " " pool[r] }
            else if ($0 ~ /\tpush(\.w)?\t\{/) { r = $0; sub(/.*\{/, "", r); sub(/\}.*/, "", r); frame[k] += 4 * split(r, a, ",") }
            else if ($0 ~ /\tstr(\.w)?\t[a-z0-9]+, \[sp, #-4\]!/) { frame[k] += 4 }
            else if ($0 ~ /\tsubw?(\.w)?\tsp, (sp, )?#0x/) { v = $0; sub(/.*#0x/, "", v); sub(/[^0-9a-fA-F].*/, "", v); frame[k] += hex(v) }
        }
        END {
            for (i = 1; i <= k; i++) {
                m = split(lit[i], a, " ")
                # A negative literal grows the stack; a positive one is an epilogue.
                for (j = 1; j <= m; j++) if (word[a[j]] >= 2147483648) frame[i] += 4294967296 - word[a[j]]
                print frame[i] + 0 "\t" name[i]
            }
        }' | sort -rn \
        | awk -F '\t' -v n="$frames" 'NR <= n { f = $2; if (length(f) > 160) f = substr(f, 1, 157) "..."; gsub(/\|/, "\\|", f); printf "| %s | `%s` |\n", $1, f }'
    }
    list_frames "Largest stack frames of the main image (push + sub sp in each prologue; LTO inlines the
chart's draw into the scenario functions draw_* scenario):" "$ELF"
    list_frames "Largest stack frames of the parts image (stack-usage-charts-parts: the grid/line parts scenarios):" "$PARTS_ELF"
fi

[ "$failed" -eq 0 ] || exit 1
[ "$over" -eq 0 ] || exit 1
