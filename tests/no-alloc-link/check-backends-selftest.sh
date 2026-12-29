#!/usr/bin/env bash
# Shows that check-backends.sh catches the faults that once let it pass wrongly.
#
# Copies the repository (without .git and target/) into a temporary directory
# under TMPDIR (or the user's cache directory), injects one fault at a time and
# runs the copy's check-backends.sh on one backend and one target. The checkout
# is not changed. All cases share the copy's target directory, so the images of
# earlier cases are still there when a later case runs.
#
# Usage: check-backends-selftest.sh
set -eu

unset CDPATH RUSTFLAGS CARGO_ENCODED_RUSTFLAGS
crate=$(cd "$(dirname "$0")" && pwd)

BACKEND=integer-math
SECOND=fixed-point
TARGET=thumbv6m-none-eabi
GUARD=tests/no-alloc-link
NM=$(command -v llvm-nm || command -v rust-nm || command -v nm) ||
    { echo "error: no llvm-nm, rust-nm or nm found" >&2; exit 2; }

# Not inside the guard's directory: cargo would read its .cargo/config.toml as
# well as the copy's and pass the linker script twice. Not /tmp: it may be memory.
base=${TMPDIR:-${XDG_CACHE_HOME:-$HOME/.cache}}
mkdir -p "$base"
work=$(mktemp -d "$base/check-backends-selftest.XXXXXX")
trap 'rm -rf "$work"' EXIT
tree=$work/tree
images=$tree/$GUARD/target/backends/$BACKEND/$TARGET/release
mkdir "$tree"
tar -C "$crate/../.." --exclude=.git --exclude=target --exclude="${work##*/}" -cf - . |
    tar -C "$tree" -xf -

failed=0
fail() {
    echo "FAIL $1"
    tail -n 30 "$work/out" | sed 's/^/    /'
    failed=1
}

# Runs the check in tree $1 by a relative path, as CDPATH only affects those.
# The other arguments are variables for its environment.
run_check() {
    local dir=$1
    shift
    status=0
    (cd "$dir" && env "$@" bash "$GUARD/check-backends.sh" "$BACKEND" "$TARGET") \
        >"$work/out" 2>&1 || status=$?
}

# The check must fail (status 1) and say $2.
expect_caught() {
    if [ "$status" -eq 1 ] && grep -F -q -- "$2" "$work/out"; then
        echo "ok   $1"
    else
        fail "$1: exit $status, expected 1 and: $2"
    fi
}

# Fails unless there are images and each one has a main symbol.
real_images() {
    local f found=0
    for f in "$images"/*; do
        if [ ! -f "$f" ] || [ ! -x "$f" ]; then continue; fi
        "$NM" "$f" | grep ' T main$' >/dev/null || return 1
        found=1
    done
    [ "$found" -eq 1 ]
}

# The check must pass with images that hold code.
expect_real_pass() {
    if [ "$status" -eq 0 ] && real_images; then
        echo "ok   $1"
    else
        fail "$1: exit $status, expected 0 and a main symbol in every image"
    fi
}

# Restores the files of the copy that a case changes.
restore() {
    local f
    for f in Cargo.toml .cargo/config.toml src; do
        rm -rf "${tree:?}/$GUARD/$f"
        cp -R "$crate/$f" "$tree/$GUARD/$f"
    done
}

run_check "$tree"
expect_real_pass "unchanged copy passes"
if [ "$failed" -ne 0 ]; then
    echo "the unchanged copy does not pass, so no fault can be judged" >&2
    exit 1
fi

# The script must ignore these: the images must still be linked properly.
for var in RUSTFLAGS CARGO_ENCODED_RUSTFLAGS; do
    rm -rf "$images"
    run_check "$tree" "$var=-Dwarnings"
    expect_real_pass "$var in the environment does not empty the images"
done

sed -i '/^rustflags/d' "$tree/$GUARD/.cargo/config.toml"
run_check "$tree"
expect_caught "linker arguments missing from .cargo/config.toml" "has no 'T main' symbol"
restore

sed -i "s|^$BACKEND = .*|$BACKEND = [\"embedded-charts/$BACKEND\", \"embedded-charts/$SECOND\"]|" \
    "$tree/$GUARD/Cargo.toml"
run_check "$tree"
expect_caught "two backends on" "embedded-charts feature \"$SECOND\" is enabled"
restore

# One binary gone, with the images of earlier cases still there.
rm "$tree/$GUARD/src/bin/ring_buffer.rs"
# Cargo stops at a declared binary without a file, so its block goes too.
awk -v RS= -v ORS='\n\n' '!/\nname = "ring_buffer"\n/' "$crate/Cargo.toml" >"$tree/$GUARD/Cargo.toml"
run_check "$tree"
expect_caught "one binary of src/bin gone" "release/ring_buffer was not built"
restore

# Things the written-out lists do not know.
cp "$tree/$GUARD/src/bin/ring_buffer.rs" "$tree/$GUARD/src/bin/unlisted.rs"
run_check "$tree"
expect_caught "a new binary in src/bin" "src/bin/unlisted.rs is not in REQUIRED_BINS"
restore

mkdir "$tree/$GUARD/src/bin/unlisted"
cp "$tree/$GUARD/src/bin/ring_buffer.rs" "$tree/$GUARD/src/bin/unlisted/main.rs"
run_check "$tree"
expect_caught "a new binary in a directory of src/bin" \
    "src/bin/unlisted/main.rs is not in REQUIRED_BINS"
restore

cp "$tree/$GUARD/src/main.rs" "$tree/$GUARD/src/elsewhere.rs"
printf '\n[[bin]]\nname = "elsewhere"\npath = "src/elsewhere.rs"\n' >>"$tree/$GUARD/Cargo.toml"
run_check "$tree"
expect_caught "a new binary outside src/bin" "release/elsewhere was built but is not in REQUIRED_BINS"
restore

sed -i 's|^\[features\]$|&\nnew-math = []|' "$tree/$GUARD/Cargo.toml"
run_check "$tree"
expect_caught "a new backend feature" "feature new-math of Cargo.toml is not in ALL_BACKENDS"
restore

printf '\n[target.thumbv7m-none-eabi]\nrustflags = []\n' >>"$tree/$GUARD/.cargo/config.toml"
run_check "$tree"
expect_caught "a new target" "target thumbv7m-none-eabi of .cargo/config.toml is not in ALL_TARGETS"
restore

# A good run first, so that there are old images to be mistaken for new ones.
run_check "$tree"
rm -rf "$tree/$GUARD/src/bin"
# Each [[bin]] section ends at a blank line.
sed -i '/^\[\[bin\]\]/,/^$/d' "$tree/$GUARD/Cargo.toml"
run_check "$tree"
expect_caught "all binaries of src/bin gone" "was not built"
restore

# A broken checkout, with CDPATH pointing at a good one.
cp -a "$tree" "$work/good"
echo 'compile_error!("broken checkout");' >>"$tree/$GUARD/src/main.rs"
run_check "$tree" "CDPATH=$work/good"
expect_caught "CDPATH pointing at another checkout" "broken checkout"
restore

if [ "$failed" -ne 0 ]; then
    echo "check-backends.sh self-test FAILED" >&2
    exit 1
fi
echo "check-backends.sh self-test passed"
