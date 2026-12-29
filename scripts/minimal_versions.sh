#!/usr/bin/env bash
# Minimal versions: fails when a dependency bound in Cargo.toml is lower than
# what works. In a scratch copy of the tracked files the dev-dependencies are
# removed and the lowest direct versions are resolved
# (`cargo +nightly update -Z direct-minimal-versions`). With Rust 1.88.0 and
# again with stable, from the same lock file, it then
#   host   builds the library: default, all features, no backend and each math
#          backend alone
#   thumb  builds for thumbv6m-none-eabi: no_std, no backend and each backend
#          alone. All features include std and cannot build there, so that
#          configuration is left out.
#   tests  runs `cargo test --lib --tests` with Rust 1.88.0 only, with proptest
#          as the only dev-dependency: default, all features and each backend
#          alone, then the doc examples with all features
# Newer compilers reject some old releases that 1.88.0 accepts, hence the builds
# with stable. A missing 1.88.0, nightly or 1.88.0 thumbv6m target is installed;
# a missing stable toolchain or stable thumbv6m target stops the script, when
# the part that is run needs it.
# A dependency that did not resolve to exactly its declared minimum (offline, or
# a yanked release) is a FAIL too, as is a requirement that is not a plain
# version such as 0.8 or 0.1.5, which cannot be compared.
# Every configuration prints PASS or FAIL; a failure does not stop the run.
# The repository's Cargo.toml and Cargo.lock are not touched.
#
# Usage: scripts/minimal_versions.sh [--with NAME=VERSION]... [--only PART]
#   --with NAME=VERSION  replace the bound of a [dependencies] entry in the
#                        scratch copy only (repeatable), e.g. --with micromath=2.0
#   --only PART          run one part: host, thumb, tests, or builds (host+thumb)
# Needs: the stable toolchain, for thumb builds with the target:
#   rustup toolchain install stable --target thumbv6m-none-eabi
# Env: MINIMAL_VERSIONS_NIGHTLY  nightly used to resolve (default: nightly)
#      CARGO_TARGET_DIR          target dir (default: <repo>/target/minimal-versions),
#                                with one subdirectory per toolchain
#      TMPDIR                    parent of the scratch copy (default: <repo>/target)
set -euo pipefail

TOOLCHAIN=1.88.0
BUILD_TOOLCHAINS=("$TOOLCHAIN" stable)
NIGHTLY=${MINIMAL_VERSIONS_NIGHTLY:-nightly}
THUMB=thumbv6m-none-eabi
BACKENDS=(floating-point libm-math fixed-point integer-math cordic-math)
DIRECT=(embedded-graphics heapless micromath libm fixed cordic)

usage() {
    echo "usage: $0 [--with NAME=VERSION]... [--only host|thumb|tests|builds]" >&2
    exit 2
}

overrides=()
only=all
while [ $# -gt 0 ]; do
    case "$1" in
        --with)
            if [ $# -lt 2 ] || ! [[ $2 =~ ^[A-Za-z0-9_-]+=[0-9][0-9A-Za-z.+-]*$ ]]; then usage; fi
            overrides+=("$2")
            shift 2
            ;;
        --only)
            if [ $# -lt 2 ] || ! [[ $2 =~ ^(host|thumb|tests|builds)$ ]]; then usage; fi
            only=$2
            shift 2
            ;;
        *) usage ;;
    esac
done

cd "$(dirname "${BASH_SOURCE[0]}")/.."
repo=$PWD
export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-$repo/target/minimal-versions}"
# The builds run inside the scratch copy, so a relative path would land there.
case "$CARGO_TARGET_DIR" in
    /*) ;;
    *) CARGO_TARGET_DIR="$repo/$CARGO_TARGET_DIR" ;;
esac
# Debug info and incremental data take most of the disk and change no result.
export CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0 CARGO_INCREMENTAL=0

# Checked first, before anything is installed or built. Stable is not installed
# here: which release "stable" means is left to whoever runs the script.
if [[ $only != tests ]]; then
    if ! rustup run stable rustc --version >/dev/null 2>&1; then
        echo "error: the stable toolchain is missing, so the builds with stable cannot run." >&2
        echo "       rustup toolchain install stable --profile minimal --target $THUMB" >&2
        exit 1
    fi
    if [ "$only" != host ] &&
        ! rustup target list --toolchain stable --installed | grep -qx "$THUMB"; then
        echo "error: the stable toolchain lacks the $THUMB target, so the thumbv6m builds with stable cannot run." >&2
        echo "       rustup target add --toolchain stable $THUMB" >&2
        exit 1
    fi
    echo "stable is $(rustup run stable rustc --version)"
fi

for t in "$TOOLCHAIN" "$NIGHTLY"; do
    if ! rustup run "$t" rustc --version >/dev/null 2>&1; then
        rustup toolchain install "$t" --profile minimal
    fi
done
if [[ $only =~ ^(all|builds|thumb)$ ]] &&
    ! rustup target list --toolchain "$TOOLCHAIN" --installed | grep -qx "$THUMB"; then
    rustup target add --toolchain "$TOOLCHAIN" "$THUMB"
fi

parent=${TMPDIR:-$repo/target}
mkdir -p "$parent"
scratch=$(mktemp -d "$(cd "$parent" && pwd)/minimal_versions.XXXXXX")
trap 'rm -rf "$scratch"' EXIT
log=$scratch/log
work=$scratch/repo
mkdir "$work"
# -m: fresh mtimes, so a reused target dir never takes the copy for unchanged.
git ls-files -z | tar --null -T - -cf - | tar -xmf - -C "$work"
# Keeps cargo from looking for a workspace above the copy.
grep -qx '\[workspace\]' "$work/Cargo.toml" || printf '\n[workspace]\n' >>"$work/Cargo.toml"

for o in "${overrides[@]}"; do
    name=${o%%=*}
    version=${o#*=}
    # Handles `name = "x"` and `name = { version = "x", ... }`.
    if ! awk -v name="$name" -v version="$version" '
        /^\[/ { deps = ($0 == "[dependencies]") }
        deps && $1 == name && $2 == "=" {
            if ($3 == "{") found += sub(/version *= *"[^"]*"/, "version = \"" version "\"")
            else found += sub(/"[^"]*"/, "\"" version "\"")
        }
        { print }
        END { exit found != 1 }
    ' "$work/Cargo.toml" >"$scratch/Cargo.toml"; then
        echo "--with $o: no version bound for '$name' in [dependencies]" >&2
        exit 2
    fi
    cp "$scratch/Cargo.toml" "$work/Cargo.toml"
    echo "override: $name = \"$version\" (scratch copy only)"
done
cp "$work/Cargo.toml" "$scratch/Cargo.toml.full"

# CI sets CARGO_TERM_COLOR=always, so cargo's lines begin with ANSI escapes and an
# anchored '^error' grep would miss every one of them. Strip the escapes (and any
# stray ESC byte) so the report can match the real first error.
strip_ansi() {
    sed -E 's/\x1b\[[0-9;]*[A-Za-z]//g' "$1" | tr -d '\033'
}

# First real error line of a cargo log, never the "build failed, waiting for
# other jobs to finish..." filler. For a failing test run cargo's own error line
# says little, so the first failed test and its panic message are reported.
first_error() {
    local text err failed panic
    text=$(strip_ansi "$1")
    failed=$(grep -m1 -E '^test .* \.\.\. FAILED$' <<<"$text" || true)
    if [ -n "$failed" ]; then
        panic=$(grep -m1 -A1 -E "^thread .* panicked at" <<<"$text" | tr '\n' ' ' || true)
        err="$failed; $panic"
    else
        err=$(grep -m1 -E '^error' <<<"$text" || true)
        # The deepest "Caused by:" says why: no network, a killed test binary.
        local cause
        cause=$(awk 'take { sub(/^ +/, ""); last = $0; take = 0 }
            /^Caused by:$/ { take = 1 } END { print last }' <<<"$text")
        # "error: failed to select a version ..." needs its next lines, and a
        # compile error is clearer with the crate it happened in.
        if [[ $err == 'error: failed to select'* ]]; then
            err=$(grep -m1 -A3 -E '^error' <<<"$text" | tr '\n' ' ')
        fi
        local crate
        crate=$(grep -m1 -E '^error: could not compile' <<<"$text" || true)
        if [ -n "$crate" ] && [ "$crate" != "$err" ]; then
            err="$err; ${crate#error: }"
        fi
        if [ -n "$cause" ]; then
            err="$err; $cause"
        fi
    fi
    if [ -z "$err" ]; then
        err=$(grep -v 'waiting for other jobs to finish' <<<"$text" | tail -n1)
    fi
    printf '%s' "$err"
}

total=0
failed=()
pass() {
    total=$((total + 1))
    echo "PASS  $1"
}
fail() {
    total=$((total + 1))
    echo "FAIL  $1"
    echo "      $2"
    failed+=("$1: $2")
}

# resolve <none|proptest>: writes the copy's manifest with no dev-dependency
# other than the named one and locks the lowest direct versions.
resolve() {
    local keep=$1 devs
    awk -v keep="$keep" '
        /^\[/ {
            dev = ($0 ~ /dev-dependencies/)
            if (dev && $0 != "[dev-dependencies]") next
        }
        dev && $0 != "[dev-dependencies]" && $1 != keep { next }
        { print }
    ' "$scratch/Cargo.toml.full" >"$work/Cargo.toml"
    rm -f "$work/Cargo.lock"
    # The fallback setting only moves indirect dependencies to releases that
    # still support the MSRV; direct ones stay at their lowest version.
    (cd "$work" && CARGO_RESOLVER_INCOMPATIBLE_RUST_VERSIONS=fallback \
        cargo "+$NIGHTLY" update -Z direct-minimal-versions) >"$log" 2>&1 || return 1
    devs=$(cd "$work" && cargo "+$NIGHTLY" metadata --no-deps --format-version 1 2>"$log" |
        { grep -o '"kind":"dev"' || true; } | wc -l) || return 1
    if [ "$devs" -ne "$([ "$keep" = none ] && echo 0 || echo 1)" ]; then
        echo "error: $devs dev-dependencies left in the scratch manifest (kept: $keep)" >"$log"
        return 1
    fi
}

# check_minimum <label> <dependency> <resolved versions>: offline, or with the
# minimum yanked, cargo takes a higher release and the bound goes untested.
check_minimum() {
    local bound
    bound=$(awk -v name="$2" '
        /^\[/ { deps = ($0 == "[dependencies]") }
        deps && $1 == name && $2 == "=" {
            if ($3 == "{") { if (!sub(/^.*version *= */, "")) next }
            else sub(/^[^=]*= */, "")
            split($0, q, "\""); print q[2]
        }
    ' "$work/Cargo.toml")
    if ! [[ $bound =~ ^[0-9]+(\.[0-9]+){0,2}$ ]]; then
        fail "$1: cannot check the minimum of $2" \
            "cannot read its requirement '$bound' in [dependencies]; only a plain version such as 0.8 or 0.1.5 can be compared"
        return
    fi
    while [[ $bound != *.*.* ]]; do bound+=.0; done
    if [ "$3" != "$bound " ]; then
        fail "$1: $2 is not tested at its minimum" \
            "resolved ${3:-nothing }instead of $bound (offline, or is $bound yanked?)"
    fi
}

print_versions() {
    local tree name versions
    if ! tree=$(cd "$work" && cargo "+$NIGHTLY" tree --locked --all-features -e normal \
        --depth 1 --prefix none 2>"$log"); then
        fail "$1: list resolved versions" "$(first_error "$log")"
        return
    fi
    echo "resolved ($1):"
    for name in "${DIRECT[@]}"; do
        versions=$(awk -v name="$name" '$1 == name { print substr($2, 2) }' <<<"$tree" |
            sort -u | tr '\n' ' ')
        echo "  $name ${versions:-(not in the graph)}"
        check_minimum "$1" "$name" "$versions"
    done
}

# run <toolchain> <label> <cargo subcommand and flags>...
# Each toolchain has its own target dir.
run() {
    local toolchain=$1 label="$2, Rust $1" start=$SECONDS
    shift 2
    if (cd "$work" && CARGO_TARGET_DIR="$CARGO_TARGET_DIR/$toolchain" \
        cargo "+$toolchain" "$@" --locked) >"$log" 2>&1; then
        pass "$label ($((SECONDS - start))s)"
    else
        fail "$label ($((SECONDS - start))s)" "$(first_error "$log")"
    fi
}

start=$SECONDS

host_flags=("default|" "all-features|--all-features"
    "no-backend|--no-default-features --features basic-charts")
thumb_flags=("no_std|--no-default-features --features no_std,basic-charts"
    "no-backend|--no-default-features --features basic-charts")
test_flags=("default|" "all-features|--all-features")
for b in "${BACKENDS[@]}"; do
    entry="$b|--no-default-features --features basic-charts,$b"
    host_flags+=("$entry")
    thumb_flags+=("$entry")
    test_flags+=("$entry")
done

# The parts run one after another: cargo already uses every core, and one target
# dir per toolchain lets host and thumb builds and the tests reuse artifacts.
if [[ $only =~ ^(all|builds|host|thumb)$ ]]; then
    if resolve none; then
        print_versions "builds, no dev-dependencies"
        for tc in "${BUILD_TOOLCHAINS[@]}"; do
            if [ "$only" != thumb ]; then
                for entry in "${host_flags[@]}"; do
                    # shellcheck disable=SC2086
                    run "$tc" "host build ${entry%%|*}" build --lib ${entry#*|}
                done
            fi
            if [ "$only" != host ]; then
                for entry in "${thumb_flags[@]}"; do
                    # shellcheck disable=SC2086
                    run "$tc" "thumbv6m build ${entry%%|*}" build --lib --target "$THUMB" ${entry#*|}
                done
            fi
        done
    else
        fail "resolve lowest versions (builds)" "$(first_error "$log")"
    fi
fi
if [[ $only =~ ^(all|tests)$ ]]; then
    if resolve proptest; then
        print_versions "tests, proptest only"
        for entry in "${test_flags[@]}"; do
            # shellcheck disable=SC2086
            run "$TOOLCHAIN" "test ${entry%%|*}" test --lib --tests --no-fail-fast ${entry#*|}
        done
        # --lib --tests skips the doc examples.
        run "$TOOLCHAIN" "doc tests all-features" test --doc --all-features
    else
        fail "resolve lowest versions (tests)" "$(first_error "$log")"
    fi
fi

disk=$(du -sh "$CARGO_TARGET_DIR" 2>/dev/null | cut -f1 || true)
echo
echo "Minimal versions: $((total - ${#failed[@]}))/$total passed in $((SECONDS - start))s"
echo "Disk: target dir ${disk:-0} ($CARGO_TARGET_DIR), scratch copy $(du -sh "$scratch" | cut -f1)"
if [ "${#failed[@]}" -gt 0 ]; then
    echo "Failing configurations:"
    printf '  %s\n' "${failed[@]}"
    exit 1
fi
