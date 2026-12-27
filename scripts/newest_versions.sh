#!/usr/bin/env bash
# Check the crate with the newest dependency versions a user can get.
#
# Usage: scripts/newest_versions.sh
#
# CI builds with the committed Cargo.lock; a user resolves the newest
# compatible versions instead. This copies the repository to a scratch
# directory (under $TMPDIR if set, else target/), resolves without the
# committed lock file, prints the direct dependency versions and runs:
#   - Rust 1.88.0: check of the library with all and with default features
#   - Rust 1.88.0: no_std,basic-charts library build for thumbv6m-none-eabi
#   - stable: tests with default and with all features
# The 1.88.0 steps build a small outside crate that depends on the copy by
# path, so development dependencies, which may need a newer Rust, play no part.
#
# Every failing step is named with its first error, a test step also with all
# its failed tests, and the exit status is non-zero. The repository's own files
# are never changed.
#
# Needs: rustup toolchains stable and 1.88.0 (the latter with the
# thumbv6m-none-eabi target), git, jq and the SDL2 development package.
set -euo pipefail

msrv=1.88.0
thumb=thumbv6m-none-eabi

# Always take the newest versions, even if a user's or a future default cargo
# setting would prefer ones that match rust-version.
export CARGO_RESOLVER_INCOMPATIBLE_RUST_VERSIONS=allow
# Offline, cargo would take the newest version that happens to be cached.
export CARGO_NET_OFFLINE=false
# Debug info only costs disk space here.
export CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0

# fatal WHAT [LOG]: LOG holds the output of what failed.
fatal() {
    local cause=""
    if [ -n "${2:-}" ]; then cause=$(first_error "$2"); fi
    echo "FAILED: $1${cause:+: $cause}" >&2
    exit 1
}

# must WHAT COMMAND...: runs the command, showing its output, or gives up.
must() {
    local what=$1
    shift
    "$@" 2>&1 | tee "$log" || fatal "$what" "$log"
}

# The first error in a log of cargo or tar, on one line. Failing tests are all
# named, since cargo's own error line does not say which they are.
first_error() {
    local text tests panic err crate cause
    # CI sets CARGO_TERM_COLOR=always: strip the escapes so lines can be matched.
    text=$(sed -E 's/\x1b\[[0-9;]*[A-Za-z]//g' "$1" | tr -d '\033')
    tests=$(awk '/^test .* \.\.\. FAILED$/ {
        sub(/^test /, ""); sub(/ \.\.\. FAILED$/, "")
        printf "%s%s", sep, $0; sep = ", " }' <<<"$text")
    # The deepest "Caused by:" says why: no network, a killed test binary.
    cause=$(awk 'take { sub(/^ +/, ""); last = $0; take = 0 }
        /^Caused by:$/ { take = 1 } END { print last }' <<<"$text")
    # A failed process is shown with its whole command line, which can be
    # thousands of characters; only a signal says more than the error does.
    if [[ $cause == "process didn't exit successfully:"* ]]; then
        if [[ $cause == *"(signal: "* ]]; then
            cause="process killed (signal: ${cause##*(signal: }"
        else
            cause=""
        fi
    fi
    if [ -n "$tests" ]; then
        panic=$(awk '/^thread .* panicked at / { print; getline; print; exit }' <<<"$text" |
            tr '\n' ' ')
        err="failed tests: $tests${panic:+; first: ${panic% }}"
        # Another test binary may have been killed, with no test to name.
        if [[ $cause == *"signal: "* ]]; then err="$err; $cause"; fi
    else
        err=$(grep -m1 -E '^(error|tar: )' <<<"$text" || true)
        # This one needs its next lines.
        if [[ $err == 'error: failed to select'* ]]; then
            err=$(grep -m1 -A3 -E '^error' <<<"$text" | tr '\n' ' ')
        fi
        crate=$(grep -m1 -E '^error: could not compile' <<<"$text" || true)
        if [ -n "$crate" ] && [ "$crate" != "$err" ]; then
            err="$err; ${crate#error: }"
        fi
        if [ -n "$cause" ]; then err="$err; $cause"; fi
        if [ -z "$err" ]; then err=$(tail -n1 <<<"$text"); fi
    fi
    printf '%s' "$err"
}

repo=$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)
base=${TMPDIR:-$repo/target}
mkdir -p "$base"
base=$(cd "$base" && pwd)
scratch=$(mktemp -d "$base/newest-versions.XXXXXX")
trap 'rm -rf "$scratch"' EXIT
log=$scratch/log

copy=$scratch/repo
consumer=$scratch/consumer
mkdir -p "$copy" "$consumer/src"

# Tracked and untracked files, without ignored ones such as target/.
(cd "$repo" && git ls-files -z --cached --others --exclude-standard >"$scratch/files") ||
    fatal "list the repository's files"
# A deleted tracked file is still listed: leave it out. Any other file that
# cannot be read, also one in a directory that cannot be searched, is left in
# for tar to fail on.
(cd "$repo" && while IFS= read -r -d '' f; do
    near=$f
    while [ ! -e "$near" ] && [ ! -L "$near" ]; do
        if [[ $near == */* ]]; then near=${near%/*}; else near=.; fi
    done
    if [ "$near" = "$f" ] || { [ -d "$near" ] && [ ! -x "$near" ]; }; then
        printf '%s\0' "$f"
    fi
done <"$scratch/files" >"$scratch/present") ||
    fatal "list the repository's files"
{ tar -C "$repo" --null -T "$scratch/present" -cf - | tar -C "$copy" -xf -; } 2>"$log" || {
    cat "$log" >&2
    fatal "copy the repository" "$log"
}
rm -f "$copy/Cargo.lock"
# Its own workspace root, wherever the scratch directory is.
grep -q '^\[workspace\]' "$copy/Cargo.toml" || printf '\n[workspace]\n' >>"$copy/Cargo.toml"

# The outside crate. Cargo cannot enable all features of a dependency at once,
# so list them from the manifest.
# The redirect is inside $(...): on the assignment it would capture nothing.
all_features=$({ cargo +stable metadata --no-deps --format-version 1 --manifest-path "$copy/Cargo.toml" |
    jq -r '.packages[0].features | keys | map("\"embedded-charts/" + . + "\"") | join(", ")'; } 2>"$log") || {
    cat "$log" >&2
    fatal "read the crate's features" "$log"
}
cat >"$consumer/Cargo.toml" <<EOF
[package]
name = "newest-versions-consumer"
version = "0.0.0"
edition = "2021"
publish = false

[features]
lib-default = ["embedded-charts/default"]
lib-all = [$all_features]
lib-no-std = ["embedded-charts/no_std", "embedded-charts/basic-charts"]

[dependencies]
embedded-charts = { path = "../repo", default-features = false }

[workspace]
EOF
printf '#![no_std]\nuse embedded_charts as _;\n' >"$consumer/src/lib.rs"

for dir in "$consumer" "$copy"; do
    must "resolve the newest versions (${dir##*/})" \
        cargo +stable generate-lockfile --manifest-path "$dir/Cargo.toml"
done

echo
echo "==> Direct dependencies a user gets (all features)"
must "print the dependency versions" \
    cargo +stable tree --locked --manifest-path "$consumer/Cargo.toml" --features lib-all \
    -e normal --depth 2 --target all
echo
echo "==> Development dependencies of the tests"
must "print the development dependency versions" \
    cargo +stable tree --locked --manifest-path "$copy/Cargo.toml" --all-features \
    -e dev --depth 1 --target all

failed=()

# step NAME DIR TOOLCHAIN CARGO-ARGS...
step() {
    local name=$1 dir=$2 toolchain=$3
    shift 3
    echo
    echo "==> $name"
    if ! (cd "$dir" && CARGO_TARGET_DIR="$scratch/build-${dir##*/}" cargo "+$toolchain" "$@" --locked) 2>&1 |
        tee "$log"; then
        local cause
        cause=$(first_error "$log")
        echo "FAILED: $name" >&2
        failed+=("$name: $cause")
    fi
}

step "check all features, Rust $msrv" "$consumer" "$msrv" check --features lib-all
step "check default features, Rust $msrv" "$consumer" "$msrv" check --features lib-default
step "build no_std,basic-charts for $thumb, Rust $msrv" "$consumer" "$msrv" \
    build --target "$thumb" --features lib-no-std
step "test default features, stable" "$copy" stable test --no-fail-fast
step "test all features, stable" "$copy" stable test --all-features --no-fail-fast

echo
if [ "${#failed[@]}" -gt 0 ]; then
    echo "Failed steps with the newest dependency versions:" >&2
    printf '  %s\n' "${failed[@]}" >&2
    exit 1
fi
echo "All steps passed with the newest dependency versions."
