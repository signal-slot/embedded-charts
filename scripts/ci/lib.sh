#!/usr/bin/env bash
# Shared helpers of scripts/ci/gate.sh and scripts/ci/nightly.sh.
#
# Both run on one self-hosted machine (an orion VM that connected lends per
# job), in one checkout, so every check reuses what the earlier ones built in
# ./target. A check that fails does not stop the run: every check runs, each
# prints one PASS or FAIL line with its time, and the summary at the end lists
# them. The script exits non-zero when any check failed.
#
# Source this file; do not run it.

export CARGO_TERM_COLOR=always
export RUST_BACKTRACE=1

CI_ROOT=$(git rev-parse --show-toplevel)
cd "$CI_ROOT"

# Scratch files never go to /tmp (the hardware scripts refuse it). The
# runner's own temp directory is per job; outside a runner, use target/.
export TMPDIR="${RUNNER_TEMP:-$CI_ROOT/target/ci-tmp}"
mkdir -p "$TMPDIR"

# Reports and logs worth keeping; the workflow uploads this directory.
CI_REPORTS="$CI_ROOT/target/ci-reports"
mkdir -p "$CI_REPORTS"

CI_RESULTS=()
CI_FAILED=0

# check NAME COMMAND...: runs COMMAND (a shell function or a command) in a
# subshell from the repository root, in a log group, and records PASS or FAIL.
# Do not call a checked function inside a condition (if, ||, &&): bash then
# ignores set -e in it, and an early failure passes.
check() {
    local name=$1
    shift
    local start end status
    echo "::group::$name"
    start=$(date +%s)
    # Not in an && list: set -e would be ignored inside the function.
    (
        cd "$CI_ROOT" || exit 1
        set -euo pipefail
        "$@"
    )
    status=$?
    end=$(date +%s)
    echo "::endgroup::"
    # Free space after each check: the first run on a VM stopped with a full
    # disk, and the log then said nothing about which check filled it.
    local free
    free=$(df -h --output=avail "$CI_ROOT" 2>/dev/null | tail -n 1 | tr -d ' ')
    if [ "$status" -eq 0 ]; then
        CI_RESULTS+=("PASS  $(printf '%5ss' $((end - start)))  $name")
        echo "PASS  $name ($((end - start)) s, $free free)"
    else
        CI_RESULTS+=("FAIL  $(printf '%5ss' $((end - start)))  $name")
        CI_FAILED=$((CI_FAILED + 1))
        echo "::error title=$name::FAIL (exit $status)"
        echo "FAIL  $name ($((end - start)) s, $free free)"
    fi
}

# skip NAME WHY: records a check that did not run and why.
skip() {
    CI_RESULTS+=("SKIP         $1 ($2)")
    echo "SKIP  $1 ($2)"
}

# summary: prints every result and exits non-zero if a check failed.
summary() {
    echo
    echo "Summary:"
    printf '%s\n' "${CI_RESULTS[@]}"
    if [ -n "${GITHUB_STEP_SUMMARY:-}" ]; then
        {
            echo '```'
            printf '%s\n' "${CI_RESULTS[@]}"
            echo '```'
        } >>"$GITHUB_STEP_SUMMARY"
    fi
    if [ "$CI_FAILED" -gt 0 ]; then
        echo "$CI_FAILED check(s) failed."
        exit 1
    fi
    echo "All checks passed."
}

# need_pkgs PACKAGE...: installs the Debian packages that are not installed
# yet (the image has most of them; apt-get update only when one is missing).
need_pkgs() {
    local missing=() p
    for p in "$@"; do
        case $p in -*) continue ;; esac
        dpkg -s "$p" >/dev/null 2>&1 || missing+=("$p")
    done
    if [ "${#missing[@]}" -gt 0 ]; then
        bash scripts/apt_install.sh --no-install-recommends "${missing[@]}"
    fi
}

# need_toolchain TOOLCHAIN [COMPONENT...]: installs a rustup toolchain and its
# components if they are missing.
need_toolchain() {
    local tc=$1
    shift
    if ! rustup run "$tc" rustc --version >/dev/null 2>&1; then
        rustup toolchain install "$tc" --profile minimal
    fi
    if [ "$#" -gt 0 ]; then
        rustup component add --toolchain "$tc" "$@"
    fi
}

# need_targets TOOLCHAIN TARGET...: adds the targets a toolchain lacks.
need_targets() {
    local tc=$1 t installed
    shift
    installed=$(rustup target list --toolchain "$tc" --installed)
    for t in "$@"; do
        grep -qx "$t" <<<"$installed" || rustup target add --toolchain "$tc" "$t"
    done
}

# need_cargo_tool BINARY CRATE: cargo-installs a tool the image lacks.
need_cargo_tool() {
    command -v "$1" >/dev/null 2>&1 || cargo install --locked "$2"
}

# The base the change is compared with, for the checks that GitHub ran only
# when certain paths changed. Empty means "compare with nothing": every
# path-limited check runs (a push to main, a manual run, a schedule).
#   pull_request: the checkout is the merge of the head into the base's tip,
#                 so its first parent is the base.
CI_BASE=""
ci_find_base() {
    case "${GITHUB_EVENT_NAME:-}" in
    pull_request)
        if git rev-parse -q --verify HEAD^2 >/dev/null; then
            CI_BASE=$(git rev-parse HEAD^1)
        fi
        ;;
    # A push to main runs every check: a waiting run on main is replaced by
    # a newer push (gate.yml's concurrency), so the commit before this push
    # may never have had its gate, and its changes would go unchecked.
    esac
    if [ -n "$CI_BASE" ]; then
        echo "Path-limited checks compare with $CI_BASE."
    else
        echo "Path-limited checks all run (no base to compare with)."
    fi
}

# The CI's own files: a change to them runs every path-limited check.
CI_SELF=(scripts/ci/ .github/workflows/gate.yml .github/workflows/nightly.yml)

# changed PATHSPEC...: true when the change touches one of the paths (git
# pathspecs; 'src/' is everything under src), when there is no base, or when
# git diff fails (better to run a step than to skip it unseen).
changed() {
    [ -z "$CI_BASE" ] && return 0
    local paths
    paths=$(git diff --name-only "$CI_BASE" HEAD -- "$@" "${CI_SELF[@]}") || return 0
    [ -n "$paths" ]
}

# The esp toolchain the M5Stack boot check pins (was ESP_TOOLCHAIN in
# m5stack-boot.yml), and the Xtensa GCC on PATH.
ESP_TOOLCHAIN=1.100.0.0
esp_path() {
    local d
    for d in "$HOME"/.rustup/toolchains/esp/xtensa-esp-elf/*/xtensa-esp-elf/bin; do
        [ -d "$d" ] && PATH="$d:$PATH"
    done
    export PATH
}
need_esp() {
    local want=${ESP_TOOLCHAIN%.*}
    if ! cargo +esp --version 2>/dev/null | grep -qF "$want"; then
        # The pinned espup of m5stack-boot.yml.
        local d="$TMPDIR/espup"
        mkdir -p "$d"
        curl -fsSL -o "$d/espup.zip" https://github.com/esp-rs/espup/releases/download/v0.19.0/espup-x86_64-unknown-linux-gnu.zip
        echo "e7ebeaa9085a9a4c0d4eedb6cd4d6e030d9a17c64c3534004f7b444dc5212a5e  $d/espup.zip" | sha256sum -c
        (cd "$d" && unzip -o espup.zip espup && chmod +x espup &&
            ./espup install --targets esp32 --toolchain-version "$ESP_TOOLCHAIN" -f export-esp.sh)
    fi
    esp_path
    command -v espflash >/dev/null 2>&1 || cargo install --locked espflash --version 4.7.0
}

# release.yml version-check. The script refuses a TMPDIR inside the repository,
# which is where it is outside a runner.
package_check() {
    need_targets stable thumbv6m-none-eabi
    case "$TMPDIR/" in
    "$CI_ROOT"/*) export TMPDIR="${XDG_CACHE_HOME:-$HOME/.cache}/embedded-charts-ci" ;;
    esac
    mkdir -p "$TMPDIR"
    bash scripts/package_check.sh
}
