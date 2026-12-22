#!/usr/bin/env bash
# Run the tests and a no_std clippy with several math backends enabled together,
# and the tests with each non-float backend as the active one.
#
# Cargo.toml: backends may be enabled together; one wins by precedence
#   floating-point > libm-math > fixed-point > cordic-math > integer-math
# For every pair of backends and for all five together this runs
#   cargo test --no-fail-fast --no-default-features --features std,<charts>,<backends>
#   cargo clippy --lib --target thumbv6m-none-eabi --no-default-features \
#        --features <charts>,<backends> -- -D warnings
# `std` enables floating-point, which wins, so for each of libm-math,
# fixed-point, integer-math and cordic-math it also runs, without std,
#   cargo test --no-fail-fast --no-default-features \
#        --features basic-charts,scatter,animations,<backend>
# It keeps going after a failure, prints a table and exits non-zero on any FAIL.
#
# Test artifacts ($CARGO_TARGET_DIR/debug) are deleted after each set
# (KEEP_ARTIFACTS=1 keeps them). If the caller sets CARGO_TARGET_DIR and its
# debug/ already exists, the script did not create it and leaves it alone.
# CARGO_TARGET_DIR overrides the shared target dir (default: <repo>/target/backend-combos).
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT"
# debug/ is ours to delete in the default dir, or when it did not exist before.
OWN_DEBUG=1
if [ -n "${CARGO_TARGET_DIR:-}" ] && [ -e "$CARGO_TARGET_DIR/debug" ]; then
  OWN_DEBUG=0
fi
export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-$ROOT/target/backend-combos}"
TARGET=thumbv6m-none-eabi
BACKENDS=(floating-point libm-math fixed-point cordic-math integer-math)

# Chart features: the keys of the "Chart type features" block of Cargo.toml.
CHARTS="$(awk '
  /^# Chart type features/ {on=1; next}
  on && /^#/ {exit}
  on && /^[[:space:]]*$/ {exit}
  on && /^[a-z][a-z0-9_-]*[[:space:]]*=/ {sub(/[[:space:]]*=.*/, ""); printf "%s%s", sep, $0; sep=","}
' Cargo.toml)"
[ -n "$CHARTS" ] || { echo "no chart features found in Cargo.toml" >&2; exit 2; }
echo "chart features: $CHARTS"
echo "target dir:     $CARGO_TARGET_DIR"
[ "$OWN_DEBUG" = 1 ] || echo "keeping test artifacts: $CARGO_TARGET_DIR/debug existed before this run"

rustup target add "$TARGET" >/dev/null 2>&1 || true

LOGDIR="$(mktemp -d "${TMPDIR:-$CARGO_TARGET_DIR}/backend-combos.XXXXXX" 2>/dev/null || { mkdir -p "$CARGO_TARGET_DIR"; mktemp -d "$CARGO_TARGET_DIR/logs.XXXXXX"; })"
echo "logs:           $LOGDIR"

SETS=()
for ((i = 0; i < ${#BACKENDS[@]}; i++)); do
  for ((j = i + 1; j < ${#BACKENDS[@]}; j++)); do
    SETS+=("${BACKENDS[i]},${BACKENDS[j]}")
  done
done
all=""; for b in "${BACKENDS[@]}"; do all+="${all:+,}$b"; done
SETS+=("$all")

ROWS=()
FAILED=0

record() { # set step status detail
  ROWS+=("$(printf '%s|%s|%s|%s' "$1" "$2" "$3" "$4")")
  [ "$3" = PASS ] || FAILED=1
}

first_failure() { # logfile kind
  local f="$1" d="" t
  # CI sets CARGO_TERM_COLOR=always: strip ANSI escapes so anchored greps match.
  t="$(sed -E 's/\x1b\[[0-9;]*[A-Za-z]//g' "$f")"
  if [ "$2" = test ]; then
    d="$(grep -m1 -E '^test .* \.\.\. FAILED' <<<"$t" | sed -E 's/^test (.*) \.\.\. FAILED/\1/' || true)"
    [ -n "$d" ] && d="test $d"
  fi
  [ -n "$d" ] || d="$(grep -m1 -E '^error(\[[A-Za-z0-9]+\])?:' <<<"$t" || true)"
  [ -n "$d" ] || d="$(grep -E '^warning(\[[A-Za-z0-9]+\])?:' <<<"$t" | grep -v -m1 'build failed, waiting' || true)"
  [ -n "$d" ] || d="$(grep -m1 -E 'FAILED|panicked|could not compile' <<<"$t" || true)"
  [ -n "$d" ] || d="(see log $f)"
  printf '%s' "$d"
}

# Each feature set rebuilds every test binary (GBs); drop them to bound disk use.
# Set KEEP_ARTIFACTS=1 to keep them.
drop_test_artifacts() {
  if [ "$OWN_DEBUG" = 1 ] && [ "${KEEP_ARTIFACTS:-0}" != 1 ]; then
    rm -rf "$CARGO_TARGET_DIR/debug"
  fi
}

n=0
for set in "${SETS[@]}"; do
  n=$((n + 1))
  log="$LOGDIR/$n-test.log"
  echo "=== [$set] test"
  if cargo test --no-fail-fast --no-default-features --features "std,$CHARTS,$set" >"$log" 2>&1; then
    record "$set" test PASS ""
  else
    record "$set" test FAIL "$(first_failure "$log" test)"
  fi
  drop_test_artifacts
  log="$LOGDIR/$n-clippy.log"
  echo "=== [$set] clippy $TARGET"
  if cargo clippy --lib --target "$TARGET" --no-default-features --features "$CHARTS,$set" -- -D warnings >"$log" 2>&1; then
    record "$set" "clippy-$TARGET" PASS ""
  else
    record "$set" "clippy-$TARGET" FAIL "$(first_failure "$log" clippy)"
  fi
done

# One non-float backend at a time, without std (std enables floating-point).
for backend in libm-math fixed-point integer-math cordic-math; do
  n=$((n + 1))
  log="$LOGDIR/$n-test.log"
  echo "=== [$backend, no std] test"
  if cargo test --no-fail-fast --no-default-features --features "basic-charts,scatter,animations,$backend" >"$log" 2>&1; then
    record "$backend (no std)" test PASS ""
  else
    record "$backend (no std)" test FAIL "$(first_failure "$log" test)"
  fi
  drop_test_artifacts
done

echo
printf '%-62s %-22s %-5s %s\n' SET STEP RESULT "FIRST FAILURE"
for r in "${ROWS[@]}"; do
  IFS='|' read -r s st res d <<<"$r"
  printf '%-62s %-22s %-5s %s\n' "$s" "$st" "$res" "$d"
done
echo
if [ "$FAILED" -ne 0 ]; then echo "RESULT: FAIL (logs in $LOGDIR)"; exit 1; fi
echo "RESULT: PASS"
