#!/usr/bin/env bash
# Draws the same radial-gradient rectangles with and without the color-support
# feature, on the host and as a thumbv6m-none-eabi image on QEMU mps2-an385 (a
# Cortex-M3 running Cortex-M0 code), and compares the pictures.
#
#   check.sh [--patched] [--backend <name>]...
#
# --patched applies radial-halfway.patch to a scratch copy of the library and
# checks that copy. The working tree is only read. Without --backend all five
# maths backends run.
#
# Environment: RUN_TIMEOUT (seconds for one program, default 60),
# QEMU_SYSTEM_ARM.
#
# Exit status:
#   0  fault gone: every pair of builds gives the same colours
#   1  fault present: color-support changes a colour
#   2  the check could not run: wrong usage, missing tool, patch that does not
#      apply, build error, timeout, crash or unexpected output
set -Eeuo pipefail
export LC_ALL=C
trap 'echo "check.sh: line $LINENO failed" >&2; exit 2' ERR

here=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
repo=$(cd "$here/../../../.." && pwd)
all=(floating-point libm-math fixed-point integer-math cordic-math)
declare -A types=(
    [floating-point]=FloatingPointBackend
    [libm-math]=LibmBackend
    [fixed-point]=FixedPointBackend
    [integer-math]=IntegerBackend
    [cordic-math]=CordicBackend
)
target=thumbv6m-none-eabi

die() {
    echo "check.sh: $*" >&2
    exit 2
}

backends=()
patched=false
while [ $# -gt 0 ]; do
    case $1 in
        --patched) patched=true ;;
        --backend)
            if [ $# -lt 2 ] || [[ " ${all[*]} " != *" $2 "* ]]; then
                die "--backend needs one of: ${all[*]}"
            fi
            backends+=("$2")
            shift
            ;;
        -h | --help)
            sed -n '2,/^set /{/^set /d;s/^# \{0,1\}//;p}' "${BASH_SOURCE[0]}"
            exit 0
            ;;
        *) die "unknown argument '$1'" ;;
    esac
    shift
done
[ "${#backends[@]}" -gt 0 ] || backends=("${all[@]}")

limit=${RUN_TIMEOUT:-60}
arm=${QEMU_SYSTEM_ARM:-qemu-system-arm}
for tool in cargo rustc git flock tar timeout "$arm"; do
    command -v "$tool" >/dev/null || die "$tool not found"
done
host=$(rustc -vV | sed -n 's/^host: //p')

mkdir -p "$here/target"
exec 9>"$here/target/lock"
flock -n 9 || die "another check runs in this directory"
# No program of an earlier run is used.
out=$here/target/check
rm -rf "${here:?}/target/check"
mkdir -p "$out/bin"

crate=$here
locked=(--locked)
if [ "$patched" = true ]; then
    tree=$out/tree
    crate=$out/crate
    mkdir -p "$tree" "$crate"
    # Without build directories: this one lies below tests/.
    tar -C "$repo" --exclude=target -cf - Cargo.toml Cargo.lock README.md src tests benches examples |
        tar -C "$tree" -xf - || die "cannot copy the library from $repo"
    # The ceiling keeps git from taking the copy for a part of the repository.
    if (cd "$tree" && GIT_CEILING_DIRECTORIES="$out" git apply "$here/radial-halfway.patch"); then
        echo "Patch applied to a copy of the library"
    elif (cd "$tree" && GIT_CEILING_DIRECTORIES="$out" git apply --reverse --check \
        --exclude='tests/*' "$here/radial-halfway.patch"); then
        echo "The source change of the patch is already in src/"
    else
        die "radial-halfway.patch does not apply"
    fi
    cp -r "$here"/{Cargo.toml,Cargo.lock,build.rs,memory.x,src} "$crate"
    manifest=$(<"$crate/Cargo.toml")
    old='path = "../../../.."'
    [[ $manifest == *"$old"* ]] || die "Cargo.toml lost the path of the library"
    printf '%s\n' "${manifest/"$old"/path = \"../tree\"}" >"$crate/Cargo.toml"
fi

# Settings from outside that would change what is built.
unset CARGO_BUILD_TARGET RUSTFLAGS CARGO_ENCODED_RUSTFLAGS CARGO_BUILD_RUSTFLAGS

# build <backend> <yes|no: color-support> <target>
build() {
    local backend=$1 color=$2 triple=$3 features=$1
    [ "$color" = no ] || features+=,color-support
    if ! (cd "$crate" && cargo build --release "${locked[@]}" --no-default-features \
        --features "$features" --target "$triple" --target-dir "$out/cargo") >"$out/build.log" 2>&1; then
        cat "$out/build.log" >&2
        die "build error ($features, $triple)"
    fi
    cp "$out/cargo/$triple/release/radial-halfway" "$out/bin/$backend-$color-$triple"
}

# run <backend> <yes|no> <target>: writes the report to $out/<...>.txt
run() {
    local backend=$1 color=$2 triple=$3 rc=0 name="$1-$2-$3"
    local program=$out/bin/$name report=$out/$name.txt
    if [ "$triple" = "$host" ]; then
        timeout -k 5 "$limit" "$program" >"$report" 2>"$out/run.log" </dev/null || rc=$?
    else
        timeout -k 5 "$limit" "$arm" -machine mps2-an385 -nographic -monitor none \
            -serial none -semihosting-config enable=on,target=native \
            -kernel "$program" >"$report" 2>"$out/run.log" </dev/null || rc=$?
    fi
    if [ "$rc" -eq 124 ] || [ "$rc" -eq 137 ]; then die "timeout after $limit s ($name)"; fi
    if [ "$rc" -ne 0 ]; then
        cat "$report" "$out/run.log" >&2
        die "exit status $rc ($name)"
    fi
    # Two header lines, one call, 6 + 80 rows and the end. QEMU may write its
    # semihosting output to stderr; the report must be on stdout.
    if [ "$(wc -l <"$report")" -ne 90 ] ||
        [[ $(sed -n 1p "$report") != backend=*"::${types[$backend]}" ]] ||
        [ "$(sed -n 2p "$report")" != "color-support=$color" ] ||
        [ "$(tail -n 1 "$report")" != end ] ||
        [ "$(grep -cE '^call color_at_distance\(0\.5\)=[WB]$' "$report")" -ne 1 ] ||
        [ "$(grep -cE '^row (8x6 [0-9]+ [WB]{8}|100x80 [0-9]+ [WB]{100})$' "$report")" -ne 86 ]; then
        cat "$report" "$out/run.log" >&2
        die "unexpected output ($name)"
    fi
}

# compare <backend> <target>: prints the differences, sets `present`
compare() {
    local backend=$1 triple=$2 without=$out/$1-no-$2.txt with=$out/$1-yes-$2.txt
    awk -v label="$backend $triple:" '
        NR == FNR { line[FNR] = $0; next }
        FNR == 2 { next }
        $1 == "call" {
            split(line[FNR], a, "="); split($0, b, "=")
            call = a[2] "/" b[2]
        }
        $1 == "row" {
            split(line[FNR], a, " ")
            for (x = 1; x <= length($4); x++) {
                old = substr(a[4], x, 1); new = substr($4, x, 1)
                if (old != new) {
                    n[$2]++
                    if ($2 == "8x6") at = at " (" x - 1 "," $3 ")=" old "/" new
                }
            }
        }
        END {
            printf "%s call %s, 8x6: %d pixels differ%s, 100x80: %d pixels differ\n",
                label, call, n["8x6"], at, n["100x80"]
        }' "$without" "$with"
    cmp -s <(sed 2d "$without") <(sed 2d "$with") || present=$((present + 1))
}

present=0
echo "Colours as without/with color-support; W white, B blue"
for backend in "${backends[@]}"; do
    for triple in "$host" "$target"; do
        for color in no yes; do
            build "$backend" "$color" "$triple"
            run "$backend" "$color" "$triple"
        done
        compare "$backend" "$triple"
    done
done

if [ "$present" -ne 0 ]; then
    echo "FAULT PRESENT: color-support changes a colour in $present of $((${#backends[@]} * 2)) comparisons"
    exit 1
fi
echo "FAULT GONE: the same colours with and without color-support"
exit 0
