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
# One resolution cannot always hold the newest version of every direct
# dependency: embedded-graphics 0.8.2 keeps az, and with it fixed, older than
# fixed alone allows, while a user can still get the newest fixed together with
# embedded-graphics 0.8.1. So for each direct dependency that the stable
# resolution leaves behind, the stable test with all features runs once more in
# a resolution that requires its newest version. The script fails, naming the
# dependency, if the stable steps never used the newest version that the
# manifest allows.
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

# direct_versions MANIFEST: "name version" of each dependency of the crate, with
# all features, as locked for MANIFEST. Development dependencies are left out.
direct_versions() {
    cargo +stable metadata --locked --all-features --format-version 1 --manifest-path "$1" |
        jq -r '(.packages | map({(.id): .}) | add) as $p
            | .resolve.nodes[] | select($p[.id].name == "embedded-charts")
            | .deps[] | select(any(.dep_kinds[]; .kind == null))
            | $p[.pkg] | "\(.name) \(.version)"' | sort
}

# version_of NAME LINES: the version on NAME's line of "name version" lines.
version_of() {
    awk -v name="$1" '$1 == name { print $2 }' <<<"$2"
}

# The newest version each direct dependency's requirement allows: what cargo
# picks when nothing else is in the graph to hold it back.
requirements=$(cargo +stable metadata --no-deps --format-version 1 --manifest-path "$copy/Cargo.toml" 2>"$log" |
    jq -r '.packages[0].dependencies[] | select(.kind == null) | "\(.name) \(.req)"' | sort) || {
    cat "$log" >&2
    fatal "read the crate's dependencies" "$log"
}
newest=()
while read -r name req; do
    probe=$scratch/probe-$name
    mkdir -p "$probe/src"
    : >"$probe/src/lib.rs"
    cat >"$probe/Cargo.toml" <<EOF
[package]
name = "newest-versions-probe"
version = "0.0.0"
edition = "2021"
publish = false

[dependencies]
$name = { version = "$req", default-features = false }

[workspace]
EOF
    must "find the newest $name $req" \
        cargo +stable generate-lockfile --manifest-path "$probe/Cargo.toml"
    # The probe's only direct dependency; its lock may hold others of the name.
    version=$(cargo +stable metadata --locked --format-version 1 --manifest-path "$probe/Cargo.toml" 2>"$log" |
        jq -r '.resolve.root as $root
            | (.resolve.nodes[] | select(.id == $root) | .deps[0].pkg) as $id
            | .packages[] | select(.id == $id) | .version') || {
        cat "$log" >&2
        fatal "find the newest $name $req" "$log"
    }
    newest+=("$name $version")
done <<<"$requirements"

msrv_versions=$(direct_versions "$consumer/Cargo.toml" 2>"$log") || {
    cat "$log" >&2
    fatal "read the versions for Rust $msrv" "$log"
}
stable_versions=$(direct_versions "$copy/Cargo.toml" 2>"$log") || {
    cat "$log" >&2
    fatal "read the versions for stable" "$log"
}
# Every "name version" that the stable steps used.
tested=$stable_versions

echo
echo "==> Resolved versions of the direct dependencies"
printf '%-20s %-10s %-10s %s\n' dependency newest "$msrv" stable
for entry in "${newest[@]}"; do
    read -r name version <<<"$entry"
    printf '%-20s %-10s %-10s %s\n' "$name" "$version" \
        "$(version_of "$name" "$msrv_versions")" "$(version_of "$name" "$stable_versions")"
done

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

# One more resolution for each dependency that is still behind.
cp "$copy/Cargo.toml" "$scratch/manifest"
for entry in "${newest[@]}"; do
    read -r name version <<<"$entry"
    have=$(version_of "$name" "$stable_versions")
    if [ "$have" = "$version" ]; then continue; fi
    echo
    echo "==> stable resolves $name $have; requiring $version"
    cp "$scratch/manifest" "$copy/Cargo.toml"
    rm -f "$copy/Cargo.lock"
    # Changes the requirement in the scratch copy's manifest. For an optional
    # dependency cargo add also spells out its implicit feature, to no effect.
    if ! { cargo +stable add --manifest-path "$copy/Cargo.toml" "$name@=$version" &&
        cargo +stable generate-lockfile --manifest-path "$copy/Cargo.toml"; } 2>&1 | tee "$log"; then
        echo "FAILED: resolve $name $version" >&2
        failed+=("resolve $name $version: $(first_error "$log")")
        continue
    fi
    versions=$(direct_versions "$copy/Cargo.toml" 2>"$log") || {
        cat "$log" >&2
        fatal "read the versions with $name $version" "$log"
    }
    echo "Direct dependencies on stable with $name $version:"
    echo "  ${versions//$'\n'/$'\n'  }"
    tested+=$'\n'$versions
    step "test all features, stable, $name $version" "$copy" stable \
        test --all-features --no-fail-fast
done

# Whatever happened above, the stable steps must have used every newest version.
for entry in "${newest[@]}"; do
    read -r name version <<<"$entry"
    if ! grep -qxF "$entry" <<<"$tested"; then
        used=$(awk -v name="$name" '$1 == name { print $2 }' <<<"$tested" | sort -u | tr '\n' ' ')
        echo "FAILED: $name $version is allowed, but stable only used $name ${used% }" >&2
        failed+=("$name: the newest allowed version $version was not tested on stable")
    fi
done

echo
if [ "${#failed[@]}" -gt 0 ]; then
    echo "Failed steps with the newest dependency versions:" >&2
    printf '  %s\n' "${failed[@]}" >&2
    exit 1
fi
echo "All steps passed with the newest dependency versions."
