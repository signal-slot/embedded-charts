#!/bin/bash
# Feature-combination sweep for embedded-charts.
#
# Usage: scripts/feature_sweep.sh [--host] [--thumb] [--no-test] [--quick] [-k]
#        scripts/feature_sweep.sh --first-error LOG
#
# Always builds with --no-default-features. Sets of combinations:
#   (a) each feature alone (`capture` pulls std, so it is host-only);
#   (b) each chart feature with each math backend alone (floating-point,
#       libm-math, fixed-point, integer-math, cordic-math), no std/no_std;
#   (c) set (b) and the non-capture features of (a) for thumbv6m-none-eabi
#       and thumbv8m.main-none-eabi.
# Host: `cargo clippy --lib --tests ... -- -D warnings`, then `cargo test --no-fail-fast`.
# Thumb: `cargo clippy --lib --target T ... -- -D warnings`.
# (No --all-targets: benches and examples need std.)
#
#   --host      host combinations only      --thumb   thumb combinations only
#               (default: both)
#   --no-test   skip `cargo test`           --quick   one backend per chart
#                                           feature (floating-point is
#                                           skipped; for CI)
#   -k          keep going (the default); the exit status is still nonzero if
#               anything failed.
#
# Builds in target/feature-sweep-build/, so `cargo clean` never touches your own
# build output; with CARGO_TARGET_DIR set, in $CARGO_TARGET_DIR/feature-sweep-build/.
#
# Logs go to target/feature-sweep/. A summary table of failing combinations
# (target | features | step | first error) is printed at the end.

set -u

# strip_ansi: remove ANSI escape sequences (CARGO_TERM_COLOR=always) from stdin.
strip_ansi() { sed -E $'s/\x1b\\[[0-9;]*[A-Za-z]//g'; }

# first_error LOG: "message (file:line)" of the first error in the log.
first_error() {
    local log="$1" plain msg loc
    plain="$(mktemp)" || return 1
    strip_ansi < "$log" > "$plain"
    # prefer a hard error (including `linking with ... failed`), then a failed
    # test; warnings only as a last resort
    msg="$(grep -E '^error(\[[A-Z0-9]+\])?: ' "$plain" | grep -v -m1 -E 'could not compile|test failed|build failed')"
    msg="${msg%%$'\n'*}"
    if [ -z "$msg" ]; then
        msg="$(grep -m1 -E '^test .* FAILED|panicked at' "$plain")"
        if [ -n "$msg" ]; then echo "$msg"; rm -f "$plain"; return; fi
        msg="$(grep -E '^warning(\[[A-Z0-9]+\])?: ' "$plain" | grep -v -m1 -E 'generated [0-9]+ warning|build failed')"
        msg="${msg%%$'\n'*}"
    fi
    if [ -n "$msg" ]; then
        loc="$(grep -m1 -A6 -F -- "$msg" "$plain" | grep -m1 -E '^\s*--> ' | sed -E 's/^\s*--> //')"
        echo "${msg}${loc:+ ($loc)}"
        rm -f "$plain"
        return
    fi
    msg="$(grep -m1 -E 'FAILED|panicked at' "$plain")"
    if [ -z "$msg" ]; then msg="$(grep -v '^[[:space:]]*$' "$plain" | tail -n1)"; fi
    echo "$msg"
    rm -f "$plain"
}

# Sourced (e.g. by scripts/test_feature_sweep.sh): only define the functions.
if [ "${BASH_SOURCE[0]}" != "$0" ]; then return 0; fi


repo_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$repo_root" || exit 2

do_host=1; do_thumb=1; do_test=1; quick=0
sel_host=0; sel_thumb=0
while [ $# -gt 0 ]; do
    case "$1" in
        --host) sel_host=1 ;;
        --thumb) sel_thumb=1 ;;
        --no-test) do_test=0 ;;
        --quick) quick=1 ;;
        -k) ;;
        --first-error) first_error "${2:?--first-error needs a LOG}"; exit 0 ;;
        -h|--help) sed -n '2,30p' "${BASH_SOURCE[0]}"; exit 0 ;;
        *) echo "error: unknown option $1" >&2; exit 2 ;;
    esac
    shift
done
if [ $((sel_host + sel_thumb)) -gt 0 ]; then do_host=$sel_host; do_thumb=$sel_thumb; fi

single="line bar pie donut scatter gauge custom heatmap box-plot error-bars interaction stacked-bars stacked-lines stacked-charts color-support anti-aliasing animations smooth-curves static-only minimal-memory"
chart="line bar donut scatter gauge custom heatmap box-plot error-bars interaction stacked-bars stacked-lines pie stacked-charts"
backends="floating-point libm-math fixed-point integer-math cordic-math"
if [ "$quick" = 1 ]; then
    # one representative backend per chart feature, rotating through the
    # non-default ones so every backend is still exercised
    backends_quick=(libm-math fixed-point integer-math cordic-math)
fi
thumbs="thumbv6m-none-eabi thumbv8m.main-none-eabi"

# A directory of our own, also below a caller's CARGO_TARGET_DIR: host_combo runs
# `cargo clean`, which must not delete what the caller built.
export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-$repo_root/target}/feature-sweep-build"

logdir="$repo_root/target/feature-sweep"
rm -rf "$logdir"; mkdir -p "$logdir"
fail_file="$logdir/failures.tsv"
: > "$fail_file"
total=0; failed=0

# run TARGET FEATURES STEP CMD...
run() {
    local target="$1" feats="$2" step="$3"; shift 3
    local log="$logdir/${target}__${feats//,/+}__${step}.log"
    total=$((total + 1))
    echo "[$total] $target | $feats | $step"
    if ! "$@" >"$log" 2>&1; then
        failed=$((failed + 1))
        printf '%s\t%s\t%s\t%s\n' "$target" "$feats" "$step" "$(first_error "$log" | tr '\t' ' ')" >> "$fail_file"
        echo "    FAILED (log: ${log#"$repo_root"/})"
        return 1
    fi
    return 0
}

host_combo() {
    local feats="$1"
    run host "$feats" clippy cargo clippy --lib --tests --no-default-features --features "$feats" -- -D warnings
    if [ "$do_test" = 1 ]; then
        run host "$feats" test cargo test --no-fail-fast --no-default-features --features "$feats"
    fi
    # each combination leaves many large test binaries; drop this crate's artifacts
    cargo clean -p embedded-charts >/dev/null 2>&1
}

thumb_combo() {
    local t="$1" feats="$2"
    run "$t" "$feats" clippy cargo clippy --lib --target "$t" --no-default-features --features "$feats" -- -D warnings
}

# combos MODE: print "features" lines for set (b) and (a)
combos_b() {
    local c b i=0
    for c in $chart; do
        if [ "$quick" = 1 ]; then
            echo "$c,${backends_quick[$((i % ${#backends_quick[@]}))]}"
            i=$((i + 1))
        else
            for b in $backends; do echo "$c,$b"; done
        fi
    done
}

if [ "$do_host" = 1 ]; then
    echo "== host =="
    for f in $single capture; do host_combo "$f"; done
    while read -r f; do host_combo "$f"; done < <(combos_b)
fi

if [ "$do_thumb" = 1 ]; then
    for t in $thumbs; do
        if ! rustup target list --installed 2>/dev/null | grep -qx "$t"; then
            echo "warning: target $t is not installed (rustup target add $t)" >&2
        fi
        echo "== $t =="
        for f in $single; do thumb_combo "$t" "$f"; done
        while read -r f; do thumb_combo "$t" "$f"; done < <(combos_b)
    done
fi

echo
echo "== summary: $failed of $total steps failed (logs: target/feature-sweep/) =="
if [ "$failed" -gt 0 ]; then
    { printf 'target\tfeatures\tstep\tfirst error\n'; cat "$fail_file"; } | column -t -s "$(printf '\t')" -o ' | '
    # tail of every failed step's log, so CI output shows the real failure
    while IFS=$'\t' read -r t f st _; do
        flog="$logdir/${t}__${f//,/+}__${st}.log"
        echo
        echo "===== last 40 lines of ${flog#"$repo_root"/} ($t | $f | $st) ====="
        strip_ansi < "$flog" | tail -n 40
        echo "===== end of ${flog#"$repo_root"/} ====="
    done < "$fail_file"
    exit 1
fi
exit 0
