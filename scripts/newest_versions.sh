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
# Every failing step is named and the exit status is non-zero. The repository's
# own files are never changed.
#
# Needs: rustup toolchains stable and 1.88.0 (the latter with the
# thumbv6m-none-eabi target), git, jq and the SDL2 development package.
set -euo pipefail

msrv=1.88.0
thumb=thumbv6m-none-eabi

# Always take the newest versions, even if a user's or a future default cargo
# setting would prefer ones that match rust-version.
export CARGO_RESOLVER_INCOMPATIBLE_RUST_VERSIONS=allow
# Debug info only costs disk space here.
export CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0

fatal() {
    echo "FAILED: $1" >&2
    exit 1
}

repo=$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)
base=${TMPDIR:-$repo/target}
mkdir -p "$base"
base=$(cd "$base" && pwd)
scratch=$(mktemp -d "$base/newest-versions.XXXXXX")
trap 'rm -rf "$scratch"' EXIT

copy=$scratch/repo
consumer=$scratch/consumer
mkdir -p "$copy" "$consumer/src"

# Tracked and untracked files, without ignored ones such as target/.
(cd "$repo" && git ls-files -z --cached --others --exclude-standard >"$scratch/files") ||
    fatal "list the repository's files"
tar -C "$repo" --null --ignore-failed-read -T "$scratch/files" -cf - | tar -C "$copy" -xf - ||
    fatal "copy the repository"
rm -f "$copy/Cargo.lock"
# Its own workspace root, wherever the scratch directory is.
grep -q '^\[workspace\]' "$copy/Cargo.toml" || printf '\n[workspace]\n' >>"$copy/Cargo.toml"

# The outside crate. Cargo cannot enable all features of a dependency at once,
# so list them from the manifest.
all_features=$(cargo +stable metadata --no-deps --format-version 1 --manifest-path "$copy/Cargo.toml" |
    jq -r '.packages[0].features | keys | map("\"embedded-charts/" + . + "\"") | join(", ")') ||
    fatal "read the crate's features"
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
    cargo +stable generate-lockfile --manifest-path "$dir/Cargo.toml" ||
        fatal "resolve the newest versions (${dir##*/})"
done

echo
echo "==> Direct dependencies a user gets (all features)"
cargo +stable tree --locked --manifest-path "$consumer/Cargo.toml" --features lib-all \
    -e normal --depth 2 --target all ||
    fatal "print the dependency versions"
echo
echo "==> Development dependencies of the tests"
cargo +stable tree --locked --manifest-path "$copy/Cargo.toml" --all-features \
    -e dev --depth 1 --target all ||
    fatal "print the development dependency versions"

failed=()

# step NAME DIR TOOLCHAIN CARGO-ARGS...
step() {
    local name=$1 dir=$2 toolchain=$3
    shift 3
    echo
    echo "==> $name"
    if ! (cd "$dir" && CARGO_TARGET_DIR="$scratch/build-${dir##*/}" cargo "+$toolchain" "$@" --locked); then
        echo "FAILED: $name" >&2
        failed+=("$name")
    fi
}

step "check all features, Rust $msrv" "$consumer" "$msrv" check --features lib-all
step "check default features, Rust $msrv" "$consumer" "$msrv" check --features lib-default
step "build no_std,basic-charts for $thumb, Rust $msrv" "$consumer" "$msrv" \
    build --target "$thumb" --features lib-no-std
step "test default features, stable" "$copy" stable test
step "test all features, stable" "$copy" stable test --all-features

echo
if [ "${#failed[@]}" -gt 0 ]; then
    echo "Failed steps with the newest dependency versions:" >&2
    printf '  %s\n' "${failed[@]}" >&2
    exit 1
fi
echo "All steps passed with the newest dependency versions."
