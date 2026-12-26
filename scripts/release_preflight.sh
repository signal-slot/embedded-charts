#!/usr/bin/env bash
# Runs the checks of .github/workflows/release.yml that neither the CI on main
# nor the other commands of the release checklist (docs/CONTRIBUTING.md) run.
# Run it on the commit you are going to tag, shortly before the tag: nightly
# Rust and the security advisories change without a change in this repository.
#
# Usage: scripts/release_preflight.sh X.Y.Z
#
# Updates the stable and nightly toolchains with rustup, as the release jobs
# install the newest ones. Builds cargo-audit into target/release-preflight/ the
# first time (about 5 minutes; later runs take about 1). Runs every check, then
# exits with 1 if any failed. Keep the commands the same as in release.yml.

set -uo pipefail

if [ $# -ne 1 ] || [[ $1 == v* ]]; then
  echo "usage: $0 X.Y.Z (without the v of the tag)" >&2
  exit 2
fi
version=$1
cd "$(dirname "${BASH_SOURCE[0]}")/.." || exit 2

export LC_ALL=C.UTF-8 # a locale that is not installed fails the notes test
unset RUSTUP_TOOLCHAIN RUSTFLAGS RUSTDOCFLAGS
tools=$PWD/target/release-preflight
failed=()

check() { # NAME COMMAND...
  local name=$1
  shift
  echo "== $name"
  "$@" || {
    echo "FAILED: $name"
    failed+=("$name")
  }
}

version_matches() {
  local found
  found=$(cargo +stable metadata --no-deps --format-version 1 |
    jq -r '.packages[] | select(.name == "embedded-charts") | .version')
  [ "$found" = "$version" ] || {
    echo "Cargo.toml has version '$found', not '$version'"
    return 1
  }
}

changelog_section() {
  V=$version awk 'index($0, "## [" ENVIRON["V"] "]") == 1 { found = 1 } END { exit !found }' docs/CHANGELOG.md || {
    echo "docs/CHANGELOG.md has no section for $version"
    return 1
  }
}

# A database of its own: cargo deny fills ~/.cargo/advisory-db, the default of
# cargo audit, with folders that make cargo audit refuse to use it.
audit() {
  cargo +stable install cargo-audit --version 0.23.0 --locked --root "$tools" &&
    "$tools/bin/cargo-audit" audit --db "$tools/advisory-db"
}

check "newest stable and nightly Rust" \
  rustup toolchain install stable nightly --profile minimal --no-self-update
check "version in Cargo.toml" version_matches
check "changelog section" changelog_section
check "release notes script" bash scripts/test_release_notes.sh
check "features no_std,advanced-charts" \
  cargo +stable build --no-default-features --features "no_std,advanced-charts"
for features in std,bar std,gauge std,scatter std,color-support no_std,bar; do
  check "features $features" cargo +stable check --no-default-features --features "$features"
done
check "docs.rs build with nightly" \
  env DOCS_RS=1 RUSTDOCFLAGS="--cfg docsrs" cargo +nightly doc --all-features --no-deps
check "security audit" audit

echo
rustc +stable -V
if [ ${#failed[@]} -ne 0 ]; then
  printf 'FAILED: %s\n' "${failed[@]}"
  exit 1
fi
echo "release preflight: all checks passed for $version"
