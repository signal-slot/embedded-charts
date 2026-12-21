#!/bin/bash
# Tests for first_error in scripts/feature_sweep.sh (canned logs).
# shellcheck disable=SC2016,SC1091  # backticks in canned logs are literal; sourced file
set -u
here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
# shellcheck source=feature_sweep.sh
source "$here/feature_sweep.sh"
tmp="$(mktemp -d)"; trap 'rm -rf "$tmp"' EXIT
esc=$'\033'
fails=0

check() { # NAME LOG-FILE WANT-SUBSTRING
    local got
    got="$(first_error "$2")"
    if [[ "$got" != *"$3"* ]] || [[ "$got" == *"$esc"* ]] || [[ "$got" == *"build failed, waiting"* ]]; then
        echo "FAIL $1: got '$got', want '$3'"; fails=$((fails + 1))
    else
        echo "ok   $1"
    fi
}

printf '%s\n' "${esc}[1m${esc}[31merror[E0425]${esc}[0m${esc}[1m: cannot find value \`x\`${esc}[0m" \
    "${esc}[1m${esc}[38;5;12m  --> ${esc}[0msrc/lib.rs:3:5" \
    "${esc}[1m${esc}[33mwarning${esc}[0m: build failed, waiting for other jobs to finish..." > "$tmp/color"
check coloured-error "$tmp/color" 'error[E0425]: cannot find value `x` (src/lib.rs:3:5)'

printf '%s\n' 'warning: unused variable: `y`' \
    "${esc}[31merror${esc}[0m: linking with \`cc\` failed: exit status: 1" \
    'error: could not compile `embedded-charts` (example "a") due to 1 previous error' \
    'warning: build failed, waiting for other jobs to finish...' > "$tmp/link"
check link-error "$tmp/link" 'error: linking with `cc` failed'

printf '%s\n' 'running 1 test' 'test foo::bar ... FAILED' \
    'error: test failed, to rerun pass `--lib`' > "$tmp/test"
check test-failure "$tmp/test" 'test foo::bar ... FAILED'

printf '%s\n' 'Compiling x' 'warning: build failed, waiting for other jobs to finish...' > "$tmp/wait"
got="$(first_error "$tmp/wait")"
if [[ "$got" == *"$esc"* ]]; then echo "FAIL waiting-only: ESC in output"; fails=$((fails + 1))
else echo "ok   waiting-only ('$got')"; fi

[ "$fails" -eq 0 ] && echo "all passed"
exit "$fails"
