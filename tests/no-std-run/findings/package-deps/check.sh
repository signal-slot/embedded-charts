#!/usr/bin/env bash
# Check 01-fixed-minimum.patch and 02-readme.patch against HEAD.
#
#   check.sh [PATCH1]   PATCH1 replaces 01-fixed-minimum.patch (to try a damaged one)
#
# HEAD is exported to new directories under $TMPDIR, which are removed at the
# end. The repository is only read.
#
#   before  scripts/minimal_versions.sh --only thumb, edited to use stable:
#           passes at HEAD, fails in fixed with the old bound "1.8"
#   after   with patch 1: passes with stable and with 1.88.0, the variable
#           selects the toolchain, and docs/changelog.d/ is not packaged
#   readme  patch 2 applies alone and in either order with the guide-blocks patch
#
# Exit status: 0 all checks passed, 1 a check failed, 2 the check could not run.
# Needs: TMPDIR outside /tmp, git, rustup, the network or a filled cargo
# registry, the toolchains stable, 1.88.0 and nightly, and thumbv6m-none-eabi
# for stable and 1.88.0 (rustup installs what is missing, if it can).
set -euo pipefail

THUMB=thumbv6m-none-eabi
here=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)

cannot() {
    echo "CANNOT RUN: $*" >&2
    exit 2
}
failed() {
    echo "FAILED: $*" >&2
    exit 1
}
ok() {
    echo "ok: $*"
}

[ $# -le 1 ] || cannot "usage: check.sh [PATCH1]"
patch1=${1:-$here/01-fixed-minimum.patch}
[ -f "$patch1" ] || cannot "no patch file $patch1"
patch1=$(cd "$(dirname "$patch1")" && pwd)/$(basename "$patch1")
patch2=$here/02-readme.patch
[ -f "$patch2" ] || cannot "no patch file $patch2"
guide=$here/../../guide-blocks/patches/README.md.patch

for tool in git tar rustup cargo; do
    command -v "$tool" >/dev/null || cannot "'$tool' not found"
done
root=$(git -C "$here" rev-parse --show-toplevel) || cannot "not in a git repository"

[ -n "${TMPDIR:-}" ] || cannot "set TMPDIR to a directory on disk (not /tmp)"
mkdir -p "$TMPDIR" || cannot "cannot create $TMPDIR"
case "$(cd "$TMPDIR" && pwd -P)/" in
    /tmp/* | /var/tmp/*) cannot "TMPDIR is under /tmp or /var/tmp" ;;
esac

for t in stable 1.88.0 nightly; do
    rustup run "$t" rustc --version >/dev/null 2>&1 ||
        rustup toolchain install "$t" --profile minimal ||
        cannot "toolchain $t is missing and rustup could not install it"
    rustup run "$t" cargo --version >/dev/null 2>&1 || cannot "toolchain $t has no cargo"
done
for t in stable 1.88.0; do
    rustup target list --toolchain "$t" --installed | grep -qx "$THUMB" ||
        rustup target add --toolchain "$t" "$THUMB" ||
        cannot "target $THUMB for $t is missing and rustup could not add it"
done

work=$(mktemp -d "$(cd "$TMPDIR" && pwd -P)/package-deps.XXXXXX") || cannot "no scratch directory"
trap 'rm -rf "$work"' EXIT

# These would change what the runs below build.
unset MINIMAL_VERSIONS_TOOLCHAIN MINIMAL_VERSIONS_NIGHTLY RUSTUP_TOOLCHAIN
unset RUSTFLAGS CARGO_ENCODED_RUSTFLAGS CARGO_BUILD_RUSTFLAGS CARGO_BUILD_TARGET

# export_head <dir>: HEAD as a repository of its own (minimal_versions.sh asks
# git for the files).
export_head() {
    mkdir "$1"
    git -C "$root" archive HEAD | tar -x -C "$1" || cannot "cannot export HEAD"
    git -C "$1" init -q
    git -C "$1" add -A -f
}

# minimal <tree> <toolchain or ""> <option>...: runs the thumb part; sets
# $status and $log.
minimal() {
    local tree=$1 toolchain=$2
    shift 2
    log=$work/run.log
    status=0
    env ${toolchain:+MINIMAL_VERSIONS_TOOLCHAIN="$toolchain"} \
        CARGO_TARGET_DIR="$work/target" TMPDIR="$work/tmp" CARGO_TERM_COLOR=never \
        bash "$tree/scripts/minimal_versions.sh" --only thumb "$@" >"$log" 2>&1 || status=$?
    sed 's/^/    /' "$log"
    if grep -q 'resolve lowest versions' "$log"; then
        cannot "the lowest versions could not be resolved (network?)"
    fi
}

expect_pass() {
    [ "$status" -eq 0 ] && grep -q '^Minimal versions: 7/7 passed' "$log" ||
        failed "$1: expected 7/7, status $status"
    ok "$1"
}

# Only the two configurations with `fixed` may fail, and in that crate.
expect_fixed_failure() {
    local fails
    [ "$status" -eq 1 ] || failed "$1: expected status 1, got $status"
    grep -q '^  fixed 1\.8\.0 *$' "$log" || failed "$1: fixed 1.8.0 was not resolved"
    grep -q '^Minimal versions: 5/7 passed' "$log" || failed "$1: expected 5/7"
    fails=$(grep '^FAIL ' "$log" | sed -E 's/^FAIL +thumbv6m build ([^ ]+).*/\1/' | tr '\n' ' ')
    [ "$fails" = "fixed-point cordic-math " ] || failed "$1: failing configurations: $fails"
    [ "$(grep -A1 '^FAIL ' "$log" | grep -cE 'error\[E(0061|0599)\].*could not compile `fixed`')" -eq 2 ] ||
        failed "$1: the errors are not E0061/E0599 in fixed"
    ok "$1"
}

echo "HEAD $(git -C "$root" rev-parse --short HEAD), stable is $(rustup run stable rustc --version)"

echo "== before patch 1"
before=$work/before
export_head "$before"
sed -i 's/^TOOLCHAIN=1\.88\.0$/TOOLCHAIN=stable/' "$before/scripts/minimal_versions.sh"
grep -qx 'TOOLCHAIN=stable' "$before/scripts/minimal_versions.sh" ||
    cannot "HEAD's script has no line TOOLCHAIN=1.88.0 (has patch 1 landed?)"
minimal "$before" ""
expect_pass "HEAD itself passes with stable (the bound is already raised)"
minimal "$before" "" --with fixed=1.8
expect_fixed_failure "before patch 1, stable fails because of fixed with the old bound"
(cd "$before" && cargo +stable package --list --allow-dirty) >"$work/list" 2>"$work/list.err" ||
    cannot "cargo package --list: $(tail -n3 "$work/list.err")"
grep -q '^docs/changelog\.d/' "$work/list" || failed "HEAD does not package docs/changelog.d/"
ok "before patch 1, docs/changelog.d/ is packaged"

echo "== after patch 1"
after=$work/after
export_head "$after"
git -C "$after" apply --index "$patch1" || failed "patch 1 does not apply"
minimal "$after" stable
expect_pass "with MINIMAL_VERSIONS_TOOLCHAIN=stable"
minimal "$after" ""
expect_pass "with the default, 1.88.0"
minimal "$after" 1.88.0
expect_pass "with MINIMAL_VERSIONS_TOOLCHAIN=1.88.0"
# The old bound compiles with 1.88.0 and not with stable, so it tells which ran.
minimal "$after" stable --with fixed=1.8
expect_fixed_failure "the variable selects stable"
minimal "$after" "" --with fixed=1.8
expect_pass "the default is still 1.88.0"
(cd "$after" && cargo +stable package --list --allow-dirty) >"$work/list" 2>"$work/list.err" ||
    failed "cargo package --list: $(tail -n3 "$work/list.err")"
grep -qx 'Cargo.toml' "$work/list" || failed "the package list has no Cargo.toml"
if grep -q '^docs/changelog\.d/' "$work/list"; then
    failed "docs/changelog.d/ is still packaged"
fi
ok "docs/changelog.d/ is not packaged"

echo "== README patches"
readme=$work/readme
export_head "$readme"
git -C "$readme" apply --check "$patch2" || failed "patch 2 does not apply"
ok "patch 2 applies alone"
if [ -f "$guide" ]; then
    results=()
    for order in "$patch2 $guide" "$guide $patch2"; do
        git -C "$readme" checkout -q -- .
        for p in $order; do
            git -C "$readme" apply "$p" || failed "does not apply: $p (order: $order)"
        done
        results+=("$(git -C "$readme" hash-object README.md)")
    done
    [ "${results[0]}" = "${results[1]}" ] || failed "the two orders give different README.md files"
    ok "patch 2 and the guide-blocks patch give the same README.md in either order"
else
    echo "skipped: the guide-blocks README patch is gone (landed)"
fi

echo "PASS"
