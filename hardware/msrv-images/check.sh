#!/usr/bin/env bash
# Builds the board and emulator images with one Rust toolchain and fails if one
# of them is empty. See README.md.
#
#   check.sh [<toolchain>]   check all images (default toolchain: 1.88.0)
#   check.sh --self-test [<toolchain>]
#   check.sh --help
#
# Exit status: 0 all images are complete; 1 a build failed, an image has no code,
# vector table or reset entry, a listed crate is missing, or the stored patch is
# stale (with --self-test: a fault was not reported); 2 wrong usage, or a tool,
# toolchain or target is missing.
set -euo pipefail

here=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd -P)
repo=$(cd "$here/../.." && pwd -P)

T6=thumbv6m-none-eabi
T7=thumbv7em-none-eabihf
T8=thumbv8m.main-none-eabi
T8F=thumbv8m.main-none-eabihf
RV=riscv32imac-unknown-none-elf

# One build per line: crate directory | targets | binaries | cargo arguments.
# Binaries: names, or @src for src/main.rs (the package's name) and every
# src/bin/*.rs. A new image crate has to be added here.
# Not listed: hardware/m5stack-core-basic and tests/no-std-run/esp32-sweeps
# (ESP32: they need the Xtensa toolchain).
R=tests/no-std-run
F=$R/findings
IMAGES="
hardware/qemu-an505|$T8|qemu-an505-check|
hardware/qemu-an505-m5stack|$T8|qemu-an505-m5stack-check|
hardware/qemu-an505-shield|$T8|qemu-an505-shield-check|
hardware/frdm-mcxa153|$T8|frdm-mcxa153-measure|
hardware/frdm-mcxa153|$T8|frdm-mcxa153-measure|--features shield
hardware/qemu-frdm-firmware|$T8|frdm-mcxa153-measure|
tests/no-alloc-link|$T6 $T7 $T8 $RV|@src|
$R/an385|$T6|no-std-run-an385|
$R/an386|$T7|qemu-an386-check|
$R/an505-fpu|$T8F|an505-fpu-check|
$R/colours|$T6|image|--features floating-point --bin image
$R/draw-fail|$T6|draw-fail|
$R/drivers|$T6|image|--bin image
$R/extreme|$T6 $RV|extreme-inputs|
$R/interrupts|$T6 $T7|interrupts|
$R/m0-full|$T6|m0-full|
$R/maths|$T6 $RV|maths-probe|--features floating-point
$R/microbit|$T6|microbit-check|
$R/no-backend|$T6|image|--features image --bin image
$R/platform|$T6 $T7 $RV|platform-run|
$R/riscv-virt|$RV|riscv-virt|
$R/soak|$T6|soak|
$R/sweep-aa|$T6 $RV|sweep-aa|
$R/sweep-charts|$T6 $RV|sweep-charts|
$R/sweep-data|$T6 $RV|sweep-data|--features floating-point
$R/sweep-fpu|$T7|sweep-fpu|
$R/sweep-ops|$T6 $RV|sweep-ops|--features floating-point
$R/sweep-place|$T6 $RV|sweep-place|
$R/sweep-style|$T6 $RV|sweep-style|
$R/sweep-view|$T6 $RV|sweep-view|
$F/axis-overflow|$T6|axis-overflow|
$F/chart-size|$T6|@src|--features floating-point,options
$F/display-size|$T6|display-size|
$F/large-x-fix|$T6|large-x-fix size|
$F/legend-stack|$T6 $T8|@src|--features floating-point
$F/radial-halfway|$T6|radial-halfway|
$F/scatter-collision|$T6|scatter-collision|
$F/single-tick|$T6|single-tick|
$F/stacked-stack|$T6|stacked-stack|
$F/thin-slices|$T6|thin-slices|
"

# The crates whose quoted target table the patch replaces, while they have one.
FRDM_CRATES="hardware/frdm-mcxa153 hardware/qemu-frdm-firmware"
PATCH=$here/frdm-linker.patch

die() {
    echo "check.sh: $*" >&2
    exit 2
}

usage() {
    echo "usage: check.sh [<toolchain>] | --self-test [<toolchain>] | --help"
}

# copy_tree DIR: the repository without .git and build trees, so that nothing
# built earlier can be taken for a result of this run.
copy_tree() {
    mkdir -p "$1"
    tar -C "$repo" --exclude=target --exclude=.git -cf - . | tar -C "$1" -xf -
}

# has_quoted_table FILE: a quoted target table whose name contains a dot.
has_quoted_table() {
    grep -Eq "^[[:space:]]*\[target\.\"[^\"]*\.[^\"]*\"" "$1" 2>/dev/null
}

# apply_patch TREE: corrects the crates of the copy that are not corrected yet.
# Sets `known` to their names. Fails if the patch is needed and does not apply.
apply_patch() {
    local tree=$1 c
    known=""
    for c in $FRDM_CRATES; do
        has_quoted_table "$tree/$c/.cargo/config.toml" || continue
        if ! (cd "$tree" && GIT_CEILING_DIRECTORIES=$(dirname "$tree") \
            git apply --include="$c/.cargo/config.toml" "$PATCH"); then
            echo "FAIL $c: has a quoted target table and ${PATCH##*/} does not apply"
            return 1
        fi
        known="$known $c"
    done
}

report_known() {
    local c
    for c in $known; do
        echo "KNOWN FAULT $c/.cargo/config.toml: cargo 1.88.0 ignores its quoted" \
            "[target.\"...\"] table (its flags and runner); the images below are" \
            "built from a copy with ${PATCH##*/}"
    done
}

# The sum of the sizes of the sections of ELF that match, in bytes:
# code (executable), rodata (read-only, loaded), data, bss.
section_sizes() {
    local name type size flags _ code=0 rodata=0 data=0 bss=0 vt=0
    while read -r name type _ _ size _ flags _; do
        # A section without flags has one column less.
        [[ $flags =~ ^[A-Za-z]+$ ]] || continue
        [[ $flags == *A* ]] || continue
        size=$((16#$size))
        [ "$name" != .vector_table ] || vt=$size
        if [ "$type" = NOBITS ]; then
            bss=$((bss + size))
        elif [[ $flags == *X* ]]; then
            code=$((code + size))
        elif [[ $flags == *W* ]]; then
            data=$((data + size))
        else
            rodata=$((rodata + size))
        fi
    done < <(readelf -SW "$1" | sed -n 's/^ *\[ *[0-9]*\] *//p')
    echo "$code $rodata $data $bss $vt"
}

# check_image ELF: sets `sizes` and, if the image is not complete, `fault`.
check_image() {
    local elf=$1 header machine entry symbol value code vt
    fault=""
    sizes="0 0 0 0 0"
    if [ ! -f "$elf" ]; then
        fault="not built"
        return
    fi
    if ! header=$(readelf -h "$elf" 2>/dev/null); then
        fault="not an ELF file"
        return
    fi
    sizes=$(section_sizes "$elf")
    read -r code _ _ _ vt <<<"$sizes"
    machine=$(sed -n 's/^ *Machine: *//p' <<<"$header")
    entry=$(sed -n 's/^ *Entry point address: *//p' <<<"$header")
    case $machine in
    ARM) symbol=Reset ;;
    RISC-V) symbol=_start ;;
    *)
        fault="unexpected machine '$machine'"
        return
        ;;
    esac
    value=$(readelf -sW "$elf" | awk -v s="$symbol" '$8 == s && $7 != "UND" { print $2; exit }')
    if [ "$code" -eq 0 ]; then
        fault="no code"
    elif [ "$machine" = ARM ] && [ "$vt" -lt 8 ]; then
        # Initial stack pointer and reset vector. RISC-V has no such table.
        fault="no vector table"
    elif [ -z "$value" ]; then
        fault="no reset entry (symbol $symbol)"
    elif [ $((entry)) -ne $((16#$value)) ]; then
        fault="entry point $entry is not $symbol (0x$value)"
    fi
}

# binaries CRATE_DIR SPEC: the names of the images that the build must leave.
binaries() {
    local dir=$1 f
    if [ "$2" != @src ]; then
        echo "$2"
        return
    fi
    if [ -f "$dir/src/main.rs" ]; then
        sed -n 's/^name *= *"\(.*\)"/\1/p' "$dir/Cargo.toml" | head -n 1
    fi
    for f in "$dir"/src/bin/*.rs; do
        [ ! -e "$f" ] || basename "$f" .rs
    done
}

row() { # crate target image result
    local code rodata data bss
    read -r code rodata data bss _ <<<"$sizes"
    printf '%-42s %-29s %-24s %-9s %7s %7s %5s %6s  %s\n' \
        "$1" "$2" "$3" "$toolchain" "$code" "$rodata" "$data" "$bss" "$4"
}

# check_tree TREE [CRATE...]: builds the listed images (or those of the named
# crates) of TREE, prints the table and returns 1 on any failure.
check_tree() {
    local tree=$1 crate targets bins args target bin dir out status=0 count=0
    shift
    local only=" $* " known=""
    apply_patch "$tree" || status=1
    report_known
    printf '%-42s %-29s %-24s %-9s %7s %7s %5s %6s  %s\n' \
        CRATE TARGET IMAGE TOOLCHAIN CODE RODATA DATA BSS RESULT
    while IFS='|' read -r crate targets bins args <&3; do
        [ -n "$crate" ] || continue
        if [ "$only" != "  " ] && [[ $only != *" $crate "* ]]; then
            continue
        fi
        dir=$tree/$crate
        sizes="- - - - -"
        for target in $targets; do
            count=$((count + 1))
            if [ ! -f "$dir/Cargo.toml" ]; then
                row "$crate" "$target" - "FAIL: crate is missing"
                status=1
                continue
            fi
            sizes="- - - - -"
            out=$(mktemp -d "$work/target.XXXXXX")
            # From inside the crate: cargo reads its .cargo/config.toml.
            # shellcheck disable=SC2086 # args is a list
            if ! (cd "$dir" && cargo "+$toolchain" build --release --locked \
                --target "$target" --target-dir "$out" $args) >"$work/build.log" 2>&1 </dev/null; then
                row "$crate" "$target" "${args:--}" "FAIL: build failed"
                grep -E -A5 '^(error|warning: build failed)' "$work/build.log" | head -n 30 |
                    sed 's/^/    /' || true
                tail -n 5 "$work/build.log" | sed 's/^/    /'
                status=1
                rm -rf "$out"
                continue
            fi
            local names
            names=$(binaries "$dir" "$bins")
            if [ -z "$names" ]; then
                row "$crate" "$target" - "FAIL: no image listed"
                status=1
            fi
            for bin in $names; do
                check_image "$out/$target/release/$bin"
                [[ $args != *shield* ]] || bin="$bin+shield"
                if [ -z "$fault" ]; then
                    row "$crate" "$target" "$bin" ok
                else
                    row "$crate" "$target" "$bin" "FAIL: $fault"
                    status=1
                fi
            done
            rm -rf "$out"
        done
    done 3<<<"$IMAGES"
    if [ "$count" -eq 0 ]; then
        echo "FAIL: nothing was checked"
        status=1
    fi
    report_known
    return "$status"
}

# expect NAME STATUS PATTERN TREE CRATE...: one case of the self-test.
expect() {
    local name=$1 want=$2 pattern=$3 rc=0
    shift 3
    check_tree "$@" >"$work/case.log" 2>&1 || rc=$?
    if [ "$rc" -eq "$want" ] && grep -Eq -- "$pattern" "$work/case.log"; then
        echo "ok   $name"
    else
        echo "FAIL $name: status $rc (want $want), looked for: $pattern"
        sed 's/^/    /' "$work/case.log"
        self_status=1
    fi
}

self_test() {
    local t=$work/tree an505=hardware/qemu-an505 rv=$R/riscv-virt
    local frdm=hardware/frdm-mcxa153
    self_status=0
    copy_tree "$t"
    cp -r "$t" "$work/pristine"
    restore() {
        rm -rf "$t"
        cp -r "$work/pristine" "$t"
    }

    expect "complete images pass" 0 "qemu-an505-check .* ok$" "$t" "$an505" "$rv"

    # What cargo 1.88.0 did: no linker script, and the build still succeeds.
    sed -i '/^rustflags/d' "$t/$an505/.cargo/config.toml"
    expect "empty Arm image" 1 "qemu-an505-check .* FAIL: no code" "$t" "$an505"
    restore

    # A command-line --entry overrides the ENTRY(Reset) of link.x.
    sed -i 's/^fn main() {$/&\n    println!("cargo:rustc-link-arg-bins=--entry=0x1");/' "$t/$an505/build.rs"
    expect "wrong reset entry" 1 "qemu-an505-check .* FAIL: entry point .* is not Reset" "$t" "$an505"
    restore

    echo 'compile_error!("self-test");' >>"$t/$an505/src/main.rs"
    expect "failed build" 1 "$an505 .* FAIL: build failed" "$t" "$an505"
    restore

    rm -rf "${t:?}/$an505"
    expect "missing crate" 1 "$an505 .* FAIL: crate is missing" "$t" "$an505"
    restore

    # Once the crates are corrected, the patch is not applied and they pass.
    local known
    if apply_patch "$t"; then
        expect "corrected FRDM crate, tested as it is" 0 "frdm-mcxa153-measure .* ok$" "$t" "$frdm"
        if grep -q "KNOWN FAULT" "$work/case.log"; then
            echo "FAIL a corrected crate is still listed as a known fault"
            self_status=1
        fi
    else
        self_status=1
    fi
    restore

    if [ "$self_status" -eq 0 ]; then
        echo "== self-test passed"
    else
        echo "== self-test FAILED"
    fi
    return "$self_status"
}

mode=check
case ${1:-} in
-h | --help)
    usage
    exit 0
    ;;
--self-test)
    mode=self_test
    shift
    ;;
-*)
    usage >&2
    exit 2
    ;;
esac
[ $# -le 1 ] || {
    usage >&2
    exit 2
}
toolchain=${1:-1.88.0}

for tool in cargo rustup readelf git tar; do
    command -v "$tool" >/dev/null || die "$tool not found"
done
[ -n "${TMPDIR:-}" ] || die "set TMPDIR to a directory on disk for the build trees"
[ -d "$TMPDIR" ] || die "TMPDIR is not a directory: $TMPDIR"
tmp=$(cd "$TMPDIR" && pwd -P)
case $tmp/ in
"$repo"/*) die "TMPDIR must be outside the repository: it is copied there" ;;
esac

installed=$(rustup target list --installed --toolchain "$toolchain") ||
    die "toolchain $toolchain is missing (rustup toolchain install $toolchain)"
for target in "$T6" "$T7" "$T8" "$T8F" "$RV"; do
    grep -qx "$target" <<<"$installed" ||
        die "target $target is missing (rustup target add --toolchain $toolchain $target)"
done

# Any of these would replace or add to the flags of the crates' own settings.
unset RUSTFLAGS CARGO_ENCODED_RUSTFLAGS CARGO_BUILD_RUSTFLAGS CARGO_BUILD_TARGET \
    CARGO_TARGET_DIR CARGO_BUILD_TARGET_DIR GIT_DIR GIT_WORK_TREE
for var in $(compgen -e | grep -E '^CARGO_TARGET_.*_RUSTFLAGS$' || true); do
    unset "$var"
done

work=$(mktemp -d "$tmp/msrv-images.XXXXXX")
trap 'rm -rf "$work"' EXIT
trap 'exit 130' INT
trap 'exit 143' TERM

status=0
if [ "$mode" = self_test ]; then
    self_test || status=1
else
    copy_tree "$work/tree"
    if check_tree "$work/tree"; then
        echo "== all images are complete with $toolchain"
    else
        echo "== failures found with $toolchain" >&2
        status=1
    fi
fi
exit "$status"
