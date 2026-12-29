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
#
# The checkout must be clean: a changed or untracked file fails the run, because
# the checks would then see other code than the tag. Ignored files are allowed.
# Compare the commit printed at the end with the one you tag.
#
# Everything is built in target/release-preflight/build, whatever
# CARGO_TARGET_DIR, CARGO_BUILD_BUILD_DIR or a cargo config file say: in a folder
# that another checkout also uses, cargo can take that one's build output for
# this one's and compile nothing.

set -uo pipefail

usage() {
  cat <<USAGE
usage: $0 X.Y.Z (without the v of the tag)
       $0 -h | --help

X.Y.Z is the version in Cargo.toml; a pre-release such as 0.5.0-rc.1 is one too.
Updates the stable and nightly toolchains, then runs the release checks.
Exit status: 0 all passed, 1 a check failed, 2 wrong usage or no checkout.
USAGE
}

usage_error() {
  echo "error: $*" >&2
  usage >&2
  exit 2
}

# Before anything else: the first checks already change the Rust toolchains
[ $# -eq 1 ] || usage_error "expected one argument, got $#"
case $1 in
  -h | --help) usage; exit 0 ;;
esac
# A version as Semantic Versioning, and so Cargo.toml, writes it. In most
# locales ranges such as [0-9] and [a-z] also match characters outside ASCII
LC_ALL=C
number='(0|[1-9][0-9]*)'
identifier='(0|[1-9][0-9]*|[0-9]*[a-zA-Z-][0-9a-zA-Z-]*)'
semver="^$number\.$number\.$number(-$identifier(\.$identifier)*)?(\+[0-9a-zA-Z-]+(\.[0-9a-zA-Z-]+)*)?\$"
[[ $1 =~ $semver ]] || usage_error "'$1' is not a version"
version=$1
cd "$(dirname "${BASH_SOURCE[0]}")/.." || exit 2

export LC_ALL=C.UTF-8 # a locale that is not installed fails the notes test
unset RUSTUP_TOOLCHAIN RUSTFLAGS RUSTDOCFLAGS
tools=$PWD/target/release-preflight
export CARGO_TARGET_DIR=$tools/build CARGO_BUILD_BUILD_DIR=$tools/build
commit=$(git rev-parse HEAD) || exit 2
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

tree_is_clean() {
  local changes
  changes=$(git status --porcelain --untracked-files=normal) || return 1
  [ -z "$changes" ] || {
    printf 'the checks would not see what gets tagged:\n%s\n' "$changes"
    return 1
  }
}

lock_is_current() {
  cargo +stable metadata --locked --format-version 1 >/dev/null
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
  # The section needs a line of text before the next version heading.
  # Headings, blank lines, HTML comments and link references are not text
  V=$version awk '
{
  line = $0
  if (comment) {
    end = index(line, "-->")
    if (!end) next
    line = substr(line, end + 3)
    comment = 0
  }
  while ((a = index(line, "<!--")) && (b = index(substr(line, a + 4), "-->")))
    line = substr(line, 1, a - 1) substr(line, a + b + 6)
  # Only at the start of a line: an entry may quote the mark
  if (line ~ /^[ \t]*([-*+][ \t]+)?<!--/) { comment = 1; next }
}
index(line, "## [" ENVIRON["V"] "]") == 1 { inside = 1; next }
inside && line ~ /^## \[?([0-9]|Unreleased)/ { exit }
inside && line ~ /[^ \t\r]/ && line !~ /^ ? ? ?(##*([ \t\r]|$)|\[[^]]+\]:)/ { found = 1; exit }
END { exit !found }
  ' docs/CHANGELOG.md || {
    echo "The section for $version in docs/CHANGELOG.md is missing or empty"
    return 1
  }
}

# A database of its own: cargo deny fills ~/.cargo/advisory-db, the default of
# cargo audit, with folders that make cargo audit refuse to use it.
audit() {
  cargo +stable install cargo-audit --version 0.23.0 --locked --root "$tools" &&
    {
      [[ $("$tools/bin/cargo-audit" --version) == *" 0.23.0" ]] || {
        echo "$tools/bin/cargo-audit is broken; delete $tools and run again"
        return 1
      }
    } &&
    "$tools/bin/cargo-audit" audit --db "$tools/advisory-db"
}

check "clean working tree" tree_is_clean
check "newest stable and nightly Rust" \
  rustup toolchain install stable nightly --profile minimal --no-self-update
# Before any build, which would bring a stale Cargo.lock up to date
check "Cargo.lock is up to date" lock_is_current
check "version in Cargo.toml" version_matches
check "changelog section" changelog_section
check "release notes script" bash scripts/test_release_notes.sh
check "features no_std,advanced-charts" \
  cargo +stable build --no-default-features --features "no_std,advanced-charts"
for features in std std,bar std,gauge std,scatter std,color-support no_std,bar; do
  check "features $features" cargo +stable check --no-default-features --features "$features"
done
check "docs.rs build with nightly" \
  env DOCS_RS=1 RUSTDOCFLAGS="--cfg docsrs" cargo +nightly doc --all-features --no-deps
check "docs without warnings" \
  env RUSTDOCFLAGS="-D warnings" cargo +stable doc --all-features --no-deps --document-private-items
check "security audit" audit

echo
rustc +stable -V
echo "checked commit: $commit"
if [ ${#failed[@]} -ne 0 ]; then
  printf 'FAILED: %s\n' "${failed[@]}"
  exit 1
fi
echo "release preflight: all checks passed for $version"
