#!/usr/bin/env bash
# Camera check loop: show a scenario on a board, capture a still from
# tailvision-02, compare it with the rendered reference.
#
#   hardware/camera-check/check.sh [options] [<scenario>...]
#
# Run hardware/camera-check/check.sh --help for the details.
set -euo pipefail
# With CDPATH set, the 'cd' below may go elsewhere and print the directory.
unset CDPATH

prog=check.sh
here=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
repo=$(cd "$here/../.." && pwd)

# Tools, overridable (the self-test uses fakes).
CARGO=${CARGO:-cargo}
SSH=${SSH:-ssh}
RUN_SH=${RUN_SH:-$repo/hardware/run.sh}
CAPTURE_CMD=${CAPTURE_CMD:-}
CAMERA_HOST=${CAMERA_HOST:-root@tailvision-02}
CHECK_SETTLE=${CHECK_SETTLE:-2}

usage() {
    cat <<'EOT'
Usage:
  hardware/camera-check/check.sh [--screen <screen>] [--no-show] [--refs <dir>]
                                 [--calibration <toml>] [--keep <dir>]
                                 [<scenario>...]
  hardware/camera-check/check.sh --help

Screens (the board name is the screen name):
  m5stack-core-basic  (default) M5Stack Core Basic, 320x240 ILI9342C
  frdm-mcxa153        FRDM-MCXA153 with the Waveshare 2.8" ST7789 shield; the
                      firmware is built with RUN_FW_FEATURES=shield

Scenarios: names of the chart-bench scenarios (default: line bar pie).

Steps:
  1. Renders the references into a scratch directory under $TMPDIR (unless
     --refs <dir> names a directory holding <scenario>.png):
       cargo run --release --locked -q --manifest-path hardware/camera-check/render/Cargo.toml \
           -- [--screen frdm-mcxa153] --out <dir>
  2. For each scenario:
       a. unless --no-show: hardware/run.sh <board> 'scn <s>; run 1'
          (flashes the board when needed and leaves the scenario on the screen)
       b. waits CHECK_SETTLE seconds
       c. captures a still from tailvision-02 over ssh:
            ssh root@tailvision-02 -- 'cvi-still --output - --quality 85 \
                --shutter 8000 --gain 1.0 --awbgains 2.43,1.71 2>/dev/null'
       d. compares it with the reference:
            cargo run --release --locked -q --manifest-path hardware/camera-check/compare/Cargo.toml \
                -- --capture <jpg> --reference <refs>/<s>.png --calibration <toml> \
                [--screen frdm-mcxa153] --ignore 0,0,320,16
  3. Prints each CAMCHECK line and a final
       CAMCHECK-SUMMARY screen=<s> pass=<k> fail=<n>

Options:
  --screen <s>         m5stack-core-basic (default) or frdm-mcxa153
  --no-show            do not touch the board; check what is on the screen now
  --refs <dir>         use these references, skip rendering
  --calibration <toml> calibration file (default
                       hardware/camera-check/fixtures/tailvision-02.toml)
  --keep <dir>         keep the pictures in <dir> (created if needed), for
                       every scenario <s>:
                         <s>.jpg            the capture
                         <s>-reference.png  a copy of the reference
                         <s>-warped.png     the straightened capture
                         <s>-diff.png       the difference picture
                       Only files with these names are replaced. There is no
                       warped or diff picture when the screen is not found; ones
                       left in <dir> by an earlier run are removed. A PASS can
                       miss faults: look at <s>-warped.png next to
                       <s>-reference.png even then.
  -h, --help           this text

Exit status: 0 when every scenario passes, 1 when any fails, 2 on usage or
tool errors (no render, capture or compare result, a JPEG that is cut off, or a
compare verdict that does not agree with its exit status).

Environment:
  CHECK_SETTLE   seconds between show and capture (2)
  CAMERA_HOST    ssh target of the camera (root@tailvision-02)
  CAPTURE_CMD    replaces the ssh capture; run with `sh -c`, must write the
                 JPEG to stdout
  CARGO SSH RUN_SH   commands to use (RUN_SH defaults to hardware/run.sh)
  TMPDIR         scratch location (never /tmp directly)

Example:
  hardware/camera-check/check.sh --screen frdm-mcxa153 line pie
EOT
}

say() { printf '%s: %s\n' "$prog" "$*" >&2; }
die() { say "$*"; exit 2; }

screen=m5stack-core-basic
show=1
refs=
keep=
calibration=$repo/hardware/camera-check/fixtures/tailvision-02.toml
scenarios=()

while [ $# -gt 0 ]; do
    case $1 in
    -h | --help)
        usage
        exit 0
        ;;
    --screen)
        [ $# -ge 2 ] || die "--screen needs a value"
        screen=$2
        shift 2
        ;;
    --no-show)
        show=0
        shift
        ;;
    --refs)
        [ $# -ge 2 ] || die "--refs needs a directory"
        refs=$2
        shift 2
        ;;
    --keep)
        case ${2:-} in
        '' | -*) die "--keep needs a directory" ;;
        esac
        keep=$2
        shift 2
        ;;
    --calibration)
        [ $# -ge 2 ] || die "--calibration needs a file"
        calibration=$2
        shift 2
        ;;
    --)
        shift
        scenarios+=("$@")
        break
        ;;
    -*)
        die "unknown option '$1' (try --help)"
        ;;
    *)
        scenarios+=("$1")
        shift
        ;;
    esac
done

case $screen in
m5stack-core-basic | frdm-mcxa153) ;;
*) die "unknown screen '$screen' (m5stack-core-basic or frdm-mcxa153)" ;;
esac
[ ${#scenarios[@]} -gt 0 ] || scenarios=(line bar pie)
for s in "${scenarios[@]}"; do
    case $s in
    *[!A-Za-z0-9_-]* | '') die "bad scenario name '$s'" ;;
    esac
done
[ -z "$refs" ] || [ -d "$refs" ] || die "--refs: '$refs' is not a directory"
[ -f "$calibration" ] || die "calibration file '$calibration' not found"
case $CHECK_SETTLE in
'' | *[!0-9.]*) die "CHECK_SETTLE must be a number of seconds" ;;
esac
[ -z "$keep" ] || mkdir -p -- "$keep" || die "--keep: cannot create directory '$keep'"

work=$(mktemp -d "${TMPDIR:-/tmp}/camera-check.XXXXXX")
trap 'rm -rf "$work"' EXIT
trap 'exit 130' INT
trap 'exit 143' TERM

render_args=()
compare_args=()
if [ "$screen" = frdm-mcxa153 ]; then
    render_args=(--screen frdm-mcxa153)
    compare_args=(--screen frdm-mcxa153)
fi

if [ -z "$refs" ]; then
    refs=$work/refs
    mkdir -p "$refs"
    say "rendering references into $refs"
    "$CARGO" run --release --locked -q --manifest-path "$here/render/Cargo.toml" -- \
        ${render_args[@]+"${render_args[@]}"} --out "$refs" >&2 || die "rendering the references failed"
fi

pass=0
fail=0
for s in "${scenarios[@]}"; do
    ref=$refs/$s.png
    [ -f "$ref" ] || die "no reference for '$s': $ref"
    if [ "$show" = 1 ]; then
        say "showing '$s' on $screen"
        if [ "$screen" = frdm-mcxa153 ]; then
            RUN_FW_FEATURES=shield "$RUN_SH" "$screen" "scn $s; run 1" >&2 || die "showing '$s' failed"
        else
            "$RUN_SH" "$screen" "scn $s; run 1" >&2 || die "showing '$s' failed"
        fi
    fi
    sleep "$CHECK_SETTLE"
    jpg=$work/$s.jpg
    say "capturing '$s'"
    if [ -n "$CAPTURE_CMD" ]; then
        sh -c "$CAPTURE_CMD" >"$jpg" || die "capture failed (CAPTURE_CMD)"
    else
        "$SSH" "$CAMERA_HOST" -- 'cvi-still --output - --quality 85 --shutter 8000 --gain 1.0 --awbgains 2.43,1.71 2>/dev/null' \
            >"$jpg" || die "capture over ssh failed"
    fi
    [ -s "$jpg" ] || die "capture of '$s' is empty"
    # The decoder accepts a JPEG that stops early, so look for its end marker.
    if [ "$(head -c 2 "$jpg" | od -An -tx1 | tr -d ' ')" = ffd8 ] &&
        [ "$(tail -c 2 "$jpg" | od -An -tx1 | tr -d ' ')" != ffd9 ]; then
        die "capture of '$s' is cut off"
    fi
    keep_args=()
    if [ -n "$keep" ]; then
        # compare gets the scratch capture, so its CAMCHECK line stays the same.
        { cp -- "$jpg" "$keep/$s.jpg" && cp -- "$ref" "$keep/$s-reference.png" &&
            rm -f -- "$keep/$s-warped.png" "$keep/$s-diff.png"; } || die "--keep: cannot write to '$keep'"
        keep_args=(--save-warped "$keep/$s-warped.png" --save-diff "$keep/$s-diff.png")
    fi
    # The line has the verdict; the exit status (0 PASS, 1 FAIL) must agree.
    rc=0
    out=$("$CARGO" run --release --locked -q --manifest-path "$here/compare/Cargo.toml" -- \
        --capture "$jpg" --reference "$ref" --calibration "$calibration" \
        ${compare_args[@]+"${compare_args[@]}"} --ignore 0,0,320,16 \
        ${keep_args[@]+"${keep_args[@]}"} 2>"$work/compare.err") || rc=$?
    line=$(grep '^CAMCHECK ' <<<"$out" | tail -n 1 || true)
    if [ -z "$line" ]; then
        cat "$work/compare.err" >&2
        die "compare printed no CAMCHECK line for '$s'"
    fi
    # Only the last word is the verdict: the paths in the line may hold anything.
    case "$rc ${line##* }" in
    "0 verdict=PASS") pass=$((pass + 1)) ;;
    "1 verdict=FAIL") fail=$((fail + 1)) ;;
    *)
        cat "$work/compare.err" >&2
        die "compare ended with status $rc after '${line##* }' for '$s'"
        ;;
    esac
    printf '%s\n' "$line"
    # A PASS with a warning is not to be trusted. Match the form of a warning,
    # not its text, so that a new one is shown too.
    grep -a '^camera-compare: warning:' "$work/compare.err" >&2 || true
done

printf 'CAMCHECK-SUMMARY screen=%s pass=%d fail=%d\n' "$screen" "$pass" "$fail"
if [ -n "$keep" ]; then
    say "pictures kept in $keep"
    say "look at <scenario>-warped.png next to <scenario>-reference.png, even after a PASS"
fi
[ "$fail" -eq 0 ]
