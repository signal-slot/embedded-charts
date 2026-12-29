#!/usr/bin/env bash
# Self-test of check-coverage.sh: shows that the check fails when the calls of
# one guard binary are gone.
#
# The crate is copied (without target/) into a new directory under $TMPDIR, or
# under the crate's target/ if TMPDIR is not set, with the path to
# embedded-charts made absolute. There check-coverage.sh must pass with every
# binary present. Then, for each binary below, that binary alone is removed and
# the check must fail and name the module or symbol listed for it.
#
# Usage: check-coverage-selftest.sh [--all | target...]
# Without arguments: thumbv6m-none-eabi. --all: the four targets of
# check-coverage.sh.
set -eu

# binary, then one module or symbol that must be reported missing without it.
CASES=(
    'ring_buffer data::ring_buffer'
    'aggregation data::aggregation'
    'streaming data::streaming'
    'axis_scales axes::scale'
    'fills embedded_charts::style::gradient::PatternFill<'
    'fluent_errors fluent'
    'legends embedded_charts::legend::types::CustomLegend<'
    'axes_grid axes::builder'
    'series_time embedded_charts::data::point::lerp'
    'platform_render render::optimized'
)
ALL_TARGETS="thumbv6m-none-eabi thumbv7em-none-eabihf thumbv8m.main-none-eabi riscv32imac-unknown-none-elf"

die() {
    echo "error: $*" >&2
    exit 2
}

case "${1:-}" in
    -h|--help) echo "usage: $0 [--all | target...]"; exit 0 ;;
    --all) [ "$#" -eq 1 ] || die "--all takes no targets"; targets=$ALL_TARGETS ;;
    -*) die "unknown option: $1" ;;
    *) targets=${*:-thumbv6m-none-eabi} ;;
esac

crate=$(cd "$(dirname "$0")" && pwd -P)
repo=$(cd "$crate/../.." && pwd -P)
case "$repo" in
    *'"'*|*\\*) die "cannot write this repository path into TOML: $repo" ;;
esac

# Settings from the caller would replace the linker arguments of
# .cargo/config.toml or move the build tree.
unset RUSTFLAGS CARGO_ENCODED_RUSTFLAGS CARGO_TARGET_DIR CARGO_BUILD_TARGET_DIR
export CARGO_TERM_COLOR=never

base=${TMPDIR:-$crate/target}
[ -n "${TMPDIR:-}" ] || mkdir -p "$base"
[ -d "$base" ] || die "not a directory: $base"
work=$(mktemp -d "$(cd "$base" && pwd -P)/no-alloc-coverage.XXXXXX")
trap 'rm -rf "$work"' EXIT
trap 'exit 130' INT
trap 'exit 143' TERM

copy="$work/crate"
mkdir "$copy"
for entry in "$crate"/* "$crate"/.[!.]*; do
    [ -e "$entry" ] || continue
    [ "$(basename "$entry")" != target ] || continue
    # A copy inside the crate already inherits .cargo/; a second one would pass
    # every linker argument twice.
    case "$work" in
        "$crate"/*) [ "$(basename "$entry")" != .cargo ] || continue ;;
    esac
    cp -R "$entry" "$copy/"
done

# Point the copy at this repository, and check that the edit applied.
manifest=$(cat "$copy/Cargo.toml")
relative='path[[:space:]]*=[[:space:]]*"\.\./\.\."'
[[ $manifest =~ $relative ]] || die "no 'path = \"../..\"' in Cargo.toml: cannot make the dependency path absolute"
old=${BASH_REMATCH[0]}
new="path = \"$repo\""
printf '%s\n' "${manifest//"$old"/"$new"}" >"$copy/Cargo.toml"
grep -F -q "$new" "$copy/Cargo.toml" || die "the dependency path edit did not apply"

# check-coverage.sh's own temporary files go into the scratch directory too.
export TMPDIR="$work"
log="$work/check.log"

# Runs the copy's check for one target; the output is left in $log.
check() {
    status=0
    bash "$copy/check-coverage.sh" "$1" >"$log" 2>&1 || status=$?
}

show_log() {
    echo "--- last lines of the check's output ---" >&2
    tail -n 30 "$log" >&2
    echo "--- end ---" >&2
}

failed=0
for t in $targets; do
    check "$t"
    if [ "$status" -ne 0 ]; then
        show_log
        echo "FAIL $t: the check fails with every binary present" >&2
        exit 1
    fi
    echo "ok   $t all binaries present: passes"

    for c in "${CASES[@]}"; do
        bin=${c%% *}
        want=${c#* }
        src="$copy/src/bin/$bin.rs"
        [ -f "$src" ] || die "no src/bin/$bin.rs to remove"
        mv "$src" "$work/removed.rs"
        # Cargo stops at a declared binary without a file, so its block goes too.
        cp "$copy/Cargo.toml" "$work/Cargo.toml.kept"
        awk -v RS= -v ORS='\n\n' -v name="name = \"$bin\"" '!index($0, "\n" name "\n")' "$work/Cargo.toml.kept" >"$copy/Cargo.toml"
        check "$t"
        mv "$work/removed.rs" "$src"
        cp "$work/Cargo.toml.kept" "$copy/Cargo.toml"

        # The line that lists what is missing; a build error does not print it.
        line=$(grep "^FAIL $t: no symbols for " "$log" || true)
        if [ "$status" -ne 1 ] || [ -z "$line" ]; then
            show_log
            echo "FAIL $t without $bin: no missing module or symbol reported (exit $status)" >&2
            failed=1
        elif [[ "${line##*name(s):} " != *" $want "* ]]; then
            show_log
            echo "FAIL $t without $bin: $want is not reported missing" >&2
            failed=1
        else
            echo "ok   $t without $bin: fails, missing:${line##*name(s):}"
        fi
    done
done

[ "$failed" -eq 0 ] || exit 1
echo "coverage self-test passed for: $targets"
