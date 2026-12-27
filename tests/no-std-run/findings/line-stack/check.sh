#!/usr/bin/env bash
# Checks line-stack.patch: a line chart needs less stack with it, on an emulated
# Cortex-M33, and every picture stays the same, on the host and on emulated
# Cortex-M0 code.
#
#   check.sh [--tree <checkout>] [--with <patch>]... [backend...]
#   check.sh --self-test
#
#   backend      maths backends for the pictures (default: floating-point, about a
#                minute; "all" for all five, about three and a half)
#   --tree       check the library of another checkout (default: this one)
#   --with       apply this patch first, to both sides of the comparison; may be
#                repeated
#   --self-test  damage the patch in three ways; each must be refused
#
# The library is only read. Everything is built in a new directory under $TMPDIR,
# which must be set, and removed at the end. If the patch is in the library
# already, it is taken out for the comparison. No checksum is stored here.
#
# Exit status:
#   0  line32 needs at least 100 bytes less stack, scripts/stack_usage.sh passes,
#      and no picture changes
#   1  one of these is not so
#   2  wrong usage, or a tool is missing
#   3  a patch does not apply, or a build or a run failed
set -Eeuo pipefail
export LC_ALL=C CARGO_TERM_COLOR=never
trap 'echo "check.sh: line $LINENO failed" >&2; exit 3' ERR

here=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
tree=$(cd "$here/../../../.." && pwd)
all=(floating-point libm-math fixed-point integer-math cordic-math)
least=100

stop() {
    echo "check.sh: ${*:2}" >&2
    exit "$1"
}

backends=()
with=()
self_test=
patch=${LINE_STACK_PATCH:-$here/line-stack.patch} # set by --self-test
while [ $# -gt 0 ]; do
    case $1 in
        --self-test) self_test=1 ;;
        --tree)
            if [ $# -lt 2 ] || [ ! -d "$2/src" ]; then stop 2 "--tree needs a checkout of the library"; fi
            tree=$(cd "$2" && pwd)
            shift
            ;;
        --with)
            if [ $# -lt 2 ] || [ ! -f "$2" ]; then stop 2 "--with needs a patch file"; fi
            with+=("$(realpath "$2")")
            shift
            ;;
        all) backends=("${all[@]}") ;;
        *)
            [[ " ${all[*]} " == *" $1 "* ]] || stop 2 "unknown argument '$1' (${all[*]}, or all)"
            [[ " ${backends[*]} " == *" $1 "* ]] || backends+=("$1")
            ;;
    esac
    shift
done
[ "${#backends[@]}" -gt 0 ] || backends=(floating-point)
[ -d "${TMPDIR:-}" ] || stop 2 "TMPDIR must name a directory; the builds go there"
for tool in cargo git realpath; do
    command -v "$tool" >/dev/null || stop 2 "$tool not found"
done
# Settings from outside that would change what is built, or where.
unset CARGO_BUILD_TARGET CARGO_TARGET_DIR RUSTFLAGS CARGO_ENCODED_RUSTFLAGS CARGO_BUILD_RUSTFLAGS
for v in OPT_LEVEL LTO CODEGEN_UNITS DEBUG PANIC; do unset "CARGO_PROFILE_RELEASE_$v"; done

work=$(mktemp -d "$TMPDIR/line-stack.XXXXXX")
trap 'rm -rf "${work:?}"' EXIT

if [ -n "$self_test" ]; then
    # damage <name> <expected status> <expected text> <sed command>
    damage() {
        local got=0 dir=$work/$1
        mkdir "$dir"
        sed "$4" "$here/line-stack.patch" >"$dir/patch"
        if cmp -s "$dir/patch" "$here/line-stack.patch"; then
            echo "FAIL $1: the patch was not changed"
            return 1
        fi
        LINE_STACK_PATCH=$dir/patch "$here/check.sh" --tree "$tree" >"$dir/log" 2>&1 || got=$?
        if [ "$got" -eq "$2" ] && grep -q "$3" "$dir/log"; then
            echo "REFUSED $1: status $got, $(grep -m 1 "$3" "$dir/log")"
        else
            cat "$dir/log"
            echo "FAIL $1: status $got instead of $2, or no '$3'"
            return 1
        fi
    }
    pids=()
    damage saving-lost 1 '^DIFF line32 needs' 's/^+        if width == 1 {/+        if width == 0 {/' &
    pids+=($!)
    damage wrong-pixels 1 '^DIFF .*picture' 's/^+            if error > long {/+            if error >= long {/' &
    pids+=($!)
    damage other-context 3 'does not apply' 's/^             if let Some(w)/             if let Some(width)/' &
    pids+=($!)
    failed=0
    for p in "${pids[@]}"; do wait "$p" || failed=1; done
    [ "$failed" -eq 0 ] || exit 1
    echo "== self-test passed"
    exit 0
fi

# git must not take the copy for a part of a repository around it, or it would
# skip a patch silently.
copy=$work/tree
in_copy() { (cd "$copy" && GIT_CEILING_DIRECTORIES=$work git apply "$@"); }

mkdir -p "$copy/tests/no-std-run"
cp -r "$tree"/{Cargo.toml,src,benches,scripts} "$copy"
[ ! -f "$tree/Cargo.lock" ] || cp "$tree/Cargo.lock" "$copy"
cp "$tree"/tests/*.rs "$copy/tests"
# Without the build trees, which may be large.
for d in stack-usage no-std-run/an385; do
    mkdir -p "$copy/tests/$d"
    (cd "$tree/tests/$d" && tar -c --exclude=./target .) | tar -x -C "$copy/tests/$d"
done
cp -r "$tree"/tests/no-std-run/{Cargo.toml,Cargo.lock,compare.sh,src} "$copy/tests/no-std-run"

if in_copy --reverse --check "$patch" 2>/dev/null; then
    in_copy --reverse "$patch"
    echo "PATCH already in the library, taken out for the comparison"
fi
for p in "${with[@]}"; do
    in_copy "$p" || stop 3 "$p does not apply"
    echo "WITH $(basename "$p")"
done
in_copy --check "$patch" || stop 3 "line-stack.patch does not apply"

# stack <side>: status 1 of the script means a limit is broken, or that the run
# failed; the rows tell which.
stack() {
    local rc=0
    (cd "$copy" && scripts/stack_usage.sh --max-paths 4096) >"$work/$1.stack" 2>&1 || rc=$?
    echo "$rc" >"$work/$1.status"
    [ "$(grep -c '^| [a-z0-9_]*: .*ok=true' "$work/$1.stack")" -eq 13 ]
}
# The first run builds one backend and hands its compiled dependencies to the
# others; each would build the same ones again.
pictures() {
    local dir=$copy/tests/no-std-run/an385 b
    if [ "$1" = without ] && [ "${#backends[@]}" -gt 1 ]; then
        bash "$dir/check.sh" "${backends[0]}" >"$work/$1.pictures" 2>&1 || return 1
        for b in "${backends[@]:1}"; do cp -a "$dir/target/${backends[0]}" "$dir/target/$b"; done
    fi
    bash "$dir/check.sh" "${backends[@]}" >"$work/$1.pictures" 2>&1
}
# slopes: the regression test of the patch, in a package of its own because the
# library's development dependencies take long to build.
slopes() {
    mkdir -p "$work/slopes"
    cat >"$work/slopes/Cargo.toml" <<EOF
[package]
name = "slopes"
version = "0.0.0"
edition = "2021"
[features]
default = ["line"]
line = []
[lib]
path = "lib.rs"
[[test]]
name = "line_thin_segments"
path = "$copy/tests/line_thin_segments.rs"
[dependencies]
embedded-charts = { path = "$copy" }
embedded-graphics = "0.8"
[workspace]
EOF
    : >"$work/slopes/lib.rs"
    [ ! -f "$copy/Cargo.lock" ] || cp "$copy/Cargo.lock" "$work/slopes"
    (cd "$work/slopes" && cargo test --quiet --test line_thin_segments) >"$work/test" 2>&1 &&
        grep -q '^test result: ok. 1 passed' "$work/test"
}
# side <name>: both measurements, at the same time.
side() {
    local a b failed=0
    stack "$1" &
    a=$!
    pictures "$1" &
    b=$!
    wait "$a" || { cat "$work/$1.stack"; failed=1; }
    wait "$b" || { grep -v '^MATCH' "$work/$1.pictures"; failed=1; }
    [ "$failed" -eq 0 ] || stop 3 "a build or a run failed ($1)"
    for b in "${backends[@]}"; do
        cp "$copy/tests/no-std-run/an385/target/$b/target.txt" "$work/$1.$b"
    done
    # Name, checksum and lit pixels of every scenario.
    awk -F '|' '/^\| [a-z0-9_]+: /{ split($2, n, ":"); print n[1], $6, $7 }' "$work/$1.stack" >"$work/$1.sums"
}
peak() { awk -F '|' -v n=" $2:" 'index($2, n) == 1 { print $4 + 0 }' "$work/$1.stack"; }

side without
in_copy "$patch"
slopes &
slopes_job=$!
side with

status=0
bad() {
    echo "DIFF $*"
    status=1
}
echo
printf '%-18s%9s%9s   (peak stack in bytes, QEMU mps2-an505)\n' '' without with
while read -r n _; do
    printf '%-18s%9s%9s\n' "$n" "$(peak without "$n")" "$(peak with "$n")"
done <"$work/without.sums"
echo "scripts/stack_usage.sh: status $(cat "$work/without.status") without, $(cat "$work/with.status") with"
before=$(peak without line32)
after=$(peak with line32)
if [ $((before - after)) -ge "$least" ]; then
    echo "SAVING line32 needs $((before - after)) bytes less"
else
    bad "line32 needs $after bytes instead of $before: less than $least saved"
fi
if [ "$(cat "$work/with.status")" -ne 0 ]; then
    grep FAIL "$work/with.stack" || true
    bad "scripts/stack_usage.sh fails with the patch"
fi
diff "$work/without.sums" "$work/with.sums" || bad "a picture of scripts/stack_usage.sh changes"
for b in "${backends[@]}"; do
    if diff "$work/without.$b" "$work/with.$b"; then
        echo "SAME $b: $(grep -c '^RUN ' "$work/with.$b") scenarios, Cortex-M0 code and host, without and with"
    else
        bad "$b: a picture or result changes"
    fi
done
if wait "$slopes_job"; then
    echo "SAME every slope up to 40x40: the pixels of the styled Line, in order"
else
    tail -n 20 "$work/test"
    bad "the pixels of a segment differ from the styled Line: a picture changes"
fi

if [ "$status" -eq 0 ]; then echo "== passed"; else echo "== failed" >&2; fi
exit "$status"
