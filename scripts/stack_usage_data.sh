#!/usr/bin/env bash
# Measures the stack that the library's non-drawing paths use (ring buffer,
# sliding windows, streaming ingestion, aggregation and downsampling, bounds,
# animation, interaction hit testing and zoom/pan), without a
# board: builds tests/stack-usage-data for thumbv8m.main-none-eabi
# (Cortex-M33 without FPU, release, opt-level "s", LTO) and runs it on QEMU
# mps2-an505 (Cortex-M33). The firmware paints the free stack before each
# scenario and scans it afterwards, and reports over semihosting.
#
# Usage: scripts/stack_usage_data.sh [--max <bytes>] [--frames <n>]
#                                    [--compare-doc [<file>]]
#
#   --max <bytes>  exit non-zero when any scenario uses more than <bytes> of
#                  stack in total
#   --frames <n>   also list the <n> largest stack frames of the firmware
#                  (from the disassembly; needs `rustup component add
#                  llvm-tools`, installed on demand)
#   --compare-doc [<file>]
#                  after the tables, compare each scenario with the "After (B)"
#                  and "Check" columns of the table "Peak stack per scenario"
#                  in <file> (default: docs/STACK_DATA_PATHS.md of the
#                  repository) and print one line per difference. Exit non-zero
#                  when a check or a peak differs or a scenario has no row; a
#                  row whose scenario is not in the run is only noted. Peaks
#                  depend on the compiler version, so a peak that differs on
#                  another rustc is not by itself a fault.
#
# QEMU is taken from, in order: $QEMU_SYSTEM_ARM, `qemu-system-arm` on PATH,
# or a copy unpacked from the distribution's .deb packages into the
# dependency directory (no root needed; Debian/Ubuntu with apt-get only).
# The dependency directory is $STACK_USAGE_DEPS_DIR, else
# $CONNECTED_DEPS_DIR, else target/stack-usage-deps in the repository.
#
# See tests/stack-usage-data/README.md; the method is that of
# tests/stack-usage-charts (scripts/stack_usage_charts.sh).
set -euo pipefail

EXPECTED_ROWS=34
TARGET=thumbv8m.main-none-eabi

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
CRATE="$ROOT/tests/stack-usage-data"
DEPS="${STACK_USAGE_DEPS_DIR:-${CONNECTED_DEPS_DIR:-$ROOT/target/stack-usage-deps}}"

max=""
frames=""
compare_doc=""
while [ $# -gt 0 ]; do
    case "$1" in
        --max)
            [ $# -ge 2 ] || { echo "error: --max needs a value" >&2; exit 2; }
            max="$2"; shift 2 ;;
        --max=*) max="${1#--max=}"; shift ;;
        --frames)
            [ $# -ge 2 ] || { echo "error: --frames needs a value" >&2; exit 2; }
            frames="$2"; shift 2 ;;
        --frames=*) frames="${1#--frames=}"; shift ;;
        --compare-doc)
            # The file is optional: another option is not taken for it.
            if [ $# -ge 2 ] && [[ "$2" != -* ]]; then
                compare_doc="$2"; shift 2
            else
                compare_doc="$ROOT/docs/STACK_DATA_PATHS.md"; shift
            fi
            [ -n "$compare_doc" ] || { echo "error: --compare-doc: empty file name" >&2; exit 2; } ;;
        --compare-doc=*)
            compare_doc="${1#--compare-doc=}"; shift
            [ -n "$compare_doc" ] || { echo "error: --compare-doc: empty file name" >&2; exit 2; } ;;
        -h|--help) sed -n "2,35p" "$0" | sed 's/^# \{0,1\}//'; exit 0 ;;
        *) echo "error: unknown argument: $1" >&2; exit 2 ;;
    esac
done
for v in "$max" "$frames"; do
    if [ -n "$v" ] && ! [[ "$v" =~ ^[0-9]+$ ]]; then
        echo "error: expected a number of bytes/frames, got '$v'" >&2
        exit 2
    fi
done

log() { echo "$*" >&2; }

# The documented table is read before the build, so that a wrong file fails at
# once. One "<scenario> <peak> <check>" line per row; the columns are counted
# from the end, so a "|" in the Path column does not move them.
documented=""
if [ -n "$compare_doc" ]; then
    [ -f "$compare_doc" ] && [ -r "$compare_doc" ] || {
        log "error: --compare-doc: cannot read $compare_doc"
        exit 2
    }
    documented="$(awk -F '|' '
        function trim(s) { gsub(/^[ \t]+|[ \t\r]+$/, "", s); return s }
        !/^\|/ { table = 0; next }
        trim($2) == "Scenario" && trim($(NF - 2)) == "After (B)" && trim($(NF - 1)) == "Check" { table = 1; next }
        table && !/^\|[-: |]+\|[ \t\r]*$/ {
            name = trim($2)
            if (seen[name]++) { print "error: --compare-doc: two rows for " name > "/dev/stderr"; exit 2 }
            print name, trim($(NF - 2)), trim($(NF - 1))
        }' "$compare_doc")" || exit 2
    [ -n "$documented" ] || {
        log "error: --compare-doc: $compare_doc has no table with the columns Scenario, ..., After (B), Check"
        exit 2
    }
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

log "Building tests/stack-usage-data (release, $TARGET)..."
# The crate has no .cargo/config.toml: the target is passed here and the
# linker script (-Tlink.x) comes from its build.rs. Build from inside the
# crate so its own Cargo.lock and [workspace] are used. --target-dir overrides
# CARGO_TARGET_DIR, so that the image is where ELF points.
(cd "$CRATE" && cargo build --release --locked --quiet --target "$TARGET" \
    --target-dir "$CRATE/target" >&2)
ELF="$CRATE/target/$TARGET/release/stack-usage-data"

find_qemu
log "Running on $("${QEMU[@]}" --version | head -1), machine mps2-an505..."
set +e
OUT="$(timeout 300 "${QEMU[@]}" -machine mps2-an505 -cpu cortex-m33 -nographic \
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

# --- Report -----------------------------------------------------------------

describe() {
    case "$1" in
        ringpush) echo "RingBuffer<Point2D, 256>: 384 push_point, iter_chronological, bounds, moving_average, rate_of_change" ;;
        ringdownsample) echo "RingBuffer<Point2D, 256>: 384 push_point, downsample_into(4) -> heapless::Vec<Point2D, 256>" ;;
        slidingwindow) echo "SlidingWindowSeries<Point2D, 256>: 384 push, iter_chronological, DataSeries::get" ;;
        slidingseriesiter) echo "SlidingWindowSeries<Point2D, 256>: 384 push, DataSeries::iter (collects into a heapless::Vec)" ;;
        streambuffer) echo "UnifiedStreamingBuffer<256>: 384 push_with_timestamp (threshold 101 %), data, bounds" ;;
        streamsource) echo "StreamingDataSource<256>: 384 update (default config, wraps), data" ;;
        pipeline) echo "StreamingDataPipeline<Point2D, 256>: 2 sources x 64 points built in place (add_source_with, reset_with_config, source_mut), 4 update, current_data" ;;
        downsampleiter) echo "RingBuffer<Point2D, 256>: 384 push_point, downsample_iter(4) consumed without a buffer" ;;
        aggmean) echo "aggregate_into::<256>, Mean, 256 -> 64 points" ;;
        aggmedian) echo "aggregate_into::<256>, Median, 256 -> 64 points" ;;
        aggminmax) echo "aggregate_into::<256>, MinMax, 256 -> 64 points" ;;
        aggfirst) echo "aggregate_into::<256>, First, 256 -> 64 points" ;;
        agglast) echo "aggregate_into::<256>, Last, 256 -> 64 points" ;;
        aggmax) echo "aggregate_into::<256>, Max, 256 -> 64 points" ;;
        aggmin) echo "aggregate_into::<256>, Min, 256 -> 64 points" ;;
        aggmedianlarge) echo "aggregate_into::<256>, Median, 256 -> 3 points (one group of 254 between the endpoints)" ;;
        lttb) echo "downsample_lttb_into::<256>, 256 -> 64 points" ;;
        uniform) echo "downsample_uniform_into::<256>, 256 -> 64 points" ;;
        bounds256) echo "calculate_bounds, series bounds, multi-series bounds, merge, with_padding, nice_bounds over 256 points" ;;
        animvec) echo "ChartAnimator<heapless::Vec<f32, 256>>::value_at" ;;
        animvecinto) echo "ChartAnimator<heapless::Vec<f32, 256>>::value_into" ;;
        animseries) echo "ChartAnimator<StaticDataSeries<Point2D, 256>>::value_at" ;;
        animseriesinto) echo "ChartAnimator<StaticDataSeries<Point2D, 256>>::value_into" ;;
        animkeyframes) echo "ChartAnimator of f32/i32/IntPoint, MultiStateAnimator<Point2D, 8> value_at/value_into" ;;
        animstream) echo "StreamingAnimator<Point2D> (100-point window), 150 push_data; TimeBasedProgress" ;;
        hittest256) echo "find_nearest_point over StaticDataSeries<Point2D, 256>, 16 queries, full and zoomed" ;;
        zoompan) echo "DataViewport zoom, zoom_at_screen, pan, pan_screen, data_to_screen, screen_to_data, reset" ;;
        streamnew16) echo "StreamingDataSource<16>::new (by value)" ;;
        pipelineadd16) echo "StreamingDataPipeline<Point2D, 16>::add_source (one source of capacity 16 holding 8 points, moved in by value), source read back via source_mut" ;;
        pipelineaddwith16) echo "StreamingDataPipeline<Point2D, 16>::add_source_with (source built in place), fed and read back via source_mut" ;;
        sortbyx256) echo "StaticDataSeries<IntPoint, 256>::sort_by_x, 256 points in descending order" ;;
        multiaddseries) echo "MultiSeries<Point2D, 4, 256>::push_series, 3 series filled in place" ;;
        multistateseries) echo "MultiStateAnimator<StaticDataSeries<Point2D, 256>, 3>::value_at" ;;
        multistateseriesinto) echo "MultiStateAnimator<StaticDataSeries<Point2D, 256>, 3>::value_into" ;;
        *) echo "$1" ;;
    esac
}

sizes="$(grep -m1 '^sizes ' <<<"$OUT" || true)"
echo "Peak stack of the non-drawing paths, including the data each scenario"
echo "builds on its own stack"
echo "(QEMU mps2-an505, $TARGET, opt-level \"s\", LTO)"
echo
echo "| Scenario | Peak stack (bytes) | Check (FNV-1a) |"
echo "|---|---:|---|"
over=0
failed=0
rows=0
measured=""
while read -r name ok stack check; do
    ok="${ok#ok=}"; stack="${stack#stack=}"; check="${check#check=}"
    echo "| $name: $(describe "$name") | $stack | $check |"
    rows=$((rows + 1))
    measured+="$name $stack $check"$'\n'
    [ "$ok" = "true" ] || { log "error: $name: the scenario's results were not as expected (ok=false)"; failed=1; }
    if [ -n "$max" ] && [ "$stack" -gt "$max" ]; then
        log "FAIL: $name uses $stack bytes, limit is $max"
        over=1
    fi
done < <(grep -E '^[a-z0-9]+ ok=(true|false) stack=[0-9]+ check=[0-9a-f]+$' <<<"$OUT")
echo
echo "size_of on the target ($TARGET):"
echo
echo "| Type | size_of (bytes) |"
echo "|---|---:|"
for kv in ${sizes#sizes }; do
    key="${kv%%=*}"
    case "$key" in
        series256) t="StaticDataSeries<Point2D, 256>" ;;
        ring256) t="RingBuffer<Point2D, 256>" ;;
        slidingwindow256) t="SlidingWindowSeries<Point2D, 256>" ;;
        streambuffer256) t="UnifiedStreamingBuffer<256>" ;;
        streamsource256) t="StreamingDataSource<256>" ;;
        pipeline256) t="StreamingDataPipeline<Point2D, 256>" ;;
        streamanimator) t="StreamingAnimator<Point2D>" ;;
        vecanimator256) t="ChartAnimator<heapless::Vec<f32, 256>>" ;;
        seriesanimator256) t="ChartAnimator<StaticDataSeries<Point2D, 256>>" ;;
        keyframes8) t="MultiStateAnimator<Point2D, 8>" ;;
        viewport) t="DataViewport" ;;
        streamsource16) t="StreamingDataSource<16>" ;;
        pipeline16) t="StreamingDataPipeline<Point2D, 16>" ;;
        intseries256) t="StaticDataSeries<IntPoint, 256>" ;;
        multiseries4x256) t="MultiSeries<Point2D, 4, 256>" ;;
        multistateseries3) t="MultiStateAnimator<StaticDataSeries<Point2D, 256>, 3>" ;;
        chartanimatorf32) t="ChartAnimator<f32>" ;;
        *) t="$key" ;;
    esac
    echo "| $t | ${kv#*=} |"
done

[ "$rows" -eq "$EXPECTED_ROWS" ] || { log "error: expected $EXPECTED_ROWS scenarios, got $rows"; failed=1; }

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
    echo
    echo "Largest stack frames (push + sub sp in each prologue; LTO inlines much"
    echo "of the library into the scenario functions):"
    echo
    echo "| Frame (bytes) | Function |"
    echo "|---:|---|"
    "$objdump" -d --no-show-raw-insn -C "$ELF" | awk '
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
fi

differs=0
if [ -n "$compare_doc" ]; then
    echo
    echo "Comparison with $compare_doc:"
    echo
    # Exit status 1 means differences; anything else is a failure of awk.
    status=0
    awk '
        NR == FNR { peak[$1] = $2; check[$1] = $3; order[++n] = $1; next }
        NF == 0 { next }
        { run[$1] = 1 }
        !($1 in peak) { print $1 ": no row in the document: measured " $2 " B, check " $3; d++; next }
        check[$1] != $3 { print $1 ": check differs: documented " check[$1] ", measured " $3 " (peak: documented " peak[$1] " B, measured " $2 " B)"; d++; next }
        peak[$1] != $2 { print $1 ": peak differs: documented " peak[$1] " B, measured " $2 " B (same check " $3 ")"; d++ }
        END {
            for (i = 1; i <= n; i++) if (!(order[i] in run))
                print "note: " order[i] ": documented (" peak[order[i]] " B, check " check[order[i]] ") but not in this run"
            print (d ? d " difference(s)" : "no differences")
            exit (d ? 1 : 0)
        }' <(printf '%s\n' "$documented") <(printf '%s' "$measured") || status=$?
    case "$status" in
        0) ;;
        1) differs=1 ;;
        *) log "error: --compare-doc: the comparison failed"; exit "$status" ;;
    esac
fi

[ "$failed" -eq 0 ] || exit 1
[ "$over" -eq 0 ] || exit 1
[ "$differs" -eq 0 ] || exit 1
