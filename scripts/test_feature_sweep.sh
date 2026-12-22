#!/bin/bash
# Tests for scripts/feature_sweep.sh: first_error (canned logs), and the target
# directory and combinations of a whole run (stub cargo and rustup; no builds).
# shellcheck disable=SC2016  # backticks in canned logs are literal
set -u
here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
# shellcheck source=feature_sweep.sh disable=SC1091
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

# Whole runs. The sweep is copied into a scratch repository, because it deletes
# target/feature-sweep/ of the repository it lives in. The stub cargo records
# "target dir|arguments"; its `clean` deletes the whole debug/ of that dir, more
# than the real one, so any clean outside the sweep's own dir loses a marker.
repo="$tmp/repo"; mkdir -p "$repo/scripts" "$tmp/bin"
cp "$here/feature_sweep.sh" "$repo/scripts/"
cat > "$tmp/bin/cargo" <<'STUB'
#!/bin/bash
dir="${CARGO_TARGET_DIR:-$PWD/target}"
printf '%s|%s\n' "$dir" "$*" >> "$CALLS"
if [ "$1" = clean ]; then rm -rf "$dir/debug"; else mkdir -p "$dir/debug"; fi
STUB
printf '#!/bin/sh\nexit 0\n' > "$tmp/bin/rustup"
chmod +x "$tmp/bin/cargo" "$tmp/bin/rustup"

# sweep CALLS-FILE TARGET-DIR(empty: unset) ARGS...
sweep() {
    local calls="$1" dir="$2"; shift 2
    : > "$calls"
    (
        unset CARGO_TARGET_DIR
        [ -z "$dir" ] || export CARGO_TARGET_DIR="$dir"
        PATH="$tmp/bin:$PATH" CALLS="$calls" bash "$repo/scripts/feature_sweep.sh" "$@"
    ) > "$calls.out" 2>&1
}

verdict() { # NAME STATUS DETAIL
    if [ "$2" -eq 0 ]; then echo "ok   $1"
    else echo "FAIL $1: $3"; fails=$((fails + 1)); fi
}

only_dir() { # CALLS-FILE DIR: every cargo call used DIR
    [ -s "$1" ] && ! cut -d'|' -f1 "$1" | grep -qvxF -- "$2"
}

marker_dirs() { # DIR: put marker files where a build or a clean could hit them
    mkdir -p "$1/debug"; echo keep > "$1/marker"; echo keep > "$1/debug/marker"
}

# default target directory
marker_dirs "$repo/target"
sweep "$tmp/full" ""; rc=$?
verdict full-run-exit "$rc" "exit $rc: $(tail -n5 "$tmp/full.out")"
only_dir "$tmp/full" "$repo/target/feature-sweep-build"
verdict own-target-dir $? "$(cut -d'|' -f1 "$tmp/full" | sort -u | tr '\n' ' ')"
[ -f "$repo/target/marker" ] && [ -f "$repo/target/debug/marker" ]
verdict normal-target-untouched $? "a marker in target/ is gone"

# target directory set by the caller
marker_dirs "$tmp/caller"
sweep "$tmp/set" "$tmp/caller" --host --quick
only_dir "$tmp/set" "$tmp/caller/feature-sweep-build"
verdict caller-target-dir $? "$(cut -d'|' -f1 "$tmp/set" | sort -u | tr '\n' ' ')"
[ -f "$tmp/caller/marker" ] && [ -f "$tmp/caller/debug/marker" ]
verdict caller-markers-survive $? "a marker in the caller's directory is gone"

# Every chart feature of Cargo.toml (the *-charts umbrellas of several chart
# types aside) is built with each backend: all five in the full run, at least
# one in --quick.
charts="$(awk '
    /^# Chart type features/ {on=1; next}
    on && (/^#/ || /^[[:space:]]*$/) {exit}
    on {sub(/[[:space:]]*=.*/, ""); print}
' "$here/../Cargo.toml" | grep -vx -e basic-charts -e advanced-charts)"
[ -n "$charts" ]
verdict chart-features-found $? "no chart features in Cargo.toml"
sweep "$tmp/quick" "" --quick
all_backends="floating-point libm-math fixed-point integer-math cordic-math"
gaps=""; quick_gaps=""
for c in $charts; do
    for b in $all_backends; do
        grep -qE "\|clippy --lib --tests .*--features $c,$b( |\$)" "$tmp/full" || gaps+=" host:$c,$b"
        grep -qE "\|test .*--features $c,$b( |\$)" "$tmp/full" || gaps+=" test:$c,$b"
        for t in thumbv6m-none-eabi thumbv8m.main-none-eabi; do
            grep -qE "\|clippy --lib --target $t .*--features $c,$b( |\$)" "$tmp/full" || gaps+=" $t:$c,$b"
        done
    done
    grep -qE -- "--features $c,(${all_backends// /|})( |\$)" "$tmp/quick" || quick_gaps+=" $c"
done
[ -z "$gaps" ]
verdict full-chart-x-backend $? "missing:$gaps"
[ -z "$quick_gaps" ]
verdict quick-chart-x-backend $? "missing:$quick_gaps"

[ "$fails" -eq 0 ] && echo "all passed"
exit "$fails"
