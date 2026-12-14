#!/usr/bin/env bash
# Self-test of check.sh with fake cargo, ssh and run.sh. Needs no board or camera.
set -euo pipefail

here=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
check=$here/check.sh
root=$(mktemp -d "${TMPDIR:-/tmp}/check-selftest.XXXXXX")
trap 'rm -rf "$root"' EXIT
fakes=$root/fakes
mkdir -p "$fakes" "$root/tmp"
log=$root/log

cat >"$fakes/cargo" <<'EOT'
#!/usr/bin/env bash
echo "cargo $*" >>"$FAKE_LOG"
out=
ref=
prev=
for a in "$@"; do
    [ "$prev" = --out ] && out=$a
    [ "$prev" = --reference ] && ref=$a
    prev=$a
done
case "$*" in
*render/Cargo.toml*)
    [ -z "${FAKE_RENDER_FAIL:-}" ] || exit 1
    mkdir -p "$out"
    for s in line bar pie; do
        : >"$out/$s.png"
        echo "REF scn=$s fnv=00000000 file=$out/$s.png"
    done
    ;;
*compare/Cargo.toml*)
    s=$(basename "$ref" .png)
    v=PASS
    case " ${FAKE_FAIL:-} " in *" $s "*) v=FAIL ;; esac
    echo "CAMCHECK capture=x reference=$s.png screen=found layout=0.9 colour=0.9 present=3/3 verdict=$v"
    [ "$v" = PASS ] || exit 1
    ;;
esac
EOT
cat >"$fakes/ssh" <<'EOT'
#!/usr/bin/env bash
echo "ssh $*" >>"$FAKE_LOG"
printf 'JPEG'
EOT
cat >"$fakes/run.sh" <<'EOT'
#!/usr/bin/env bash
echo "run.sh $* features=${RUN_FW_FEATURES:-}" >>"$FAKE_LOG"
EOT
chmod +x "$fakes"/*

failures=0
ok() { printf 'ok   %s\n' "$1"; }
bad() { printf 'FAIL %s\n' "$1"; failures=$((failures + 1)); }

# run <args...>: sets rc, out (stdout).
run() {
    : >"$log"
    set +e
    TMPDIR=$root/tmp CARGO=$fakes/cargo SSH=$fakes/ssh RUN_SH=$fakes/run.sh \
        FAKE_LOG=$log CHECK_SETTLE=0 "$check" "$@" >"$root/out" 2>"$root/err"
    rc=$?
    set -e
    out=$(cat "$root/out")
}
expect() { # name, condition result
    if [ "$2" = 0 ]; then ok "$1"; else bad "$1"; fi
}
has() { [ "$1" != -- ] || shift; grep -q -e "$1" "$log"; }
lacks() { [ "$1" != -- ] || shift; ! grep -q -e "$1" "$log"; }
cnt() { [ "$1" != -- ] || shift; grep -c -e "$1" "$log" || true; }

# --help
run --help
expect "help exits 0 and prints usage" "$([ $rc = 0 ] && grep -q '^Usage:' <<<"$out"; echo $?)"

# usage errors
for args in "--bogus" "--screen" "--screen nope" "--refs" "--refs $root/none line" "--calibration $root/none.toml" "bad/name"; do
    # shellcheck disable=SC2086
    run $args
    expect "usage error exits 2: $args" "$([ $rc = 2 ]; echo $?)"
done

# m5stack default: three scenarios, board and no feature
run
expect "default exits 0" "$([ $rc = 0 ]; echo $?)"
expect "default summary" "$([ "$(grep '^CAMCHECK-SUMMARY' <<<"$out")" = "CAMCHECK-SUMMARY screen=m5stack-core-basic pass=3 fail=0" ]; echo $?)"
expect "3 CAMCHECK lines" "$([ "$(grep -c '^CAMCHECK ' <<<"$out")" = 3 ]; echo $?)"
expect "m5stack shows on its board" "$(has "run.sh m5stack-core-basic scn line; run 1 features=\$" && has "run.sh m5stack-core-basic scn pie; run 1 features=\$"; echo $?)"
expect "m5stack render has no --screen" "$(lacks -- '--screen'; echo $?)"
expect "capture uses the documented cvi-still command" "$(has "ssh root@tailvision-02 -- cvi-still --output - --quality 85 --shutter 8000 --gain 1.0 --awbgains 2.43,1.71"; echo $?)"
expect "compare gets calibration and ignore" "$(has -- '--calibration .*fixtures/tailvision-02.toml' && has -- '--ignore 0,0,320,16'; echo $?)"

# frdm screen
run --screen frdm-mcxa153 line pie
expect "frdm exits 0" "$([ $rc = 0 ]; echo $?)"
expect "frdm summary" "$([ "$(grep '^CAMCHECK-SUMMARY' <<<"$out")" = "CAMCHECK-SUMMARY screen=frdm-mcxa153 pass=2 fail=0" ]; echo $?)"
expect "frdm uses shield feature and board" "$([ "$(cnt 'run.sh frdm-mcxa153 scn .*; run 1 features=shield')" = 2 ]; echo $?)"
expect "frdm render --screen" "$(has -- 'render/Cargo.toml -- --screen frdm-mcxa153 --out'; echo $?)"
expect "frdm compare --screen" "$([ "$(cnt -- 'compare/Cargo.toml.*--screen frdm-mcxa153')" = 2 ]; echo $?)"

# --no-show
run --no-show bar
expect "--no-show does not call run.sh" "$(lacks '^run.sh'; echo $?)"
expect "--no-show still captures" "$(has '^ssh'; echo $?)"

# --refs skips rendering
mkdir -p "$root/refs"
: >"$root/refs/line.png"
run --refs "$root/refs" line
expect "--refs skips render" "$(lacks 'render/Cargo.toml'; echo $?)"
expect "--refs compares against that dir" "$(has -- "--reference $root/refs/line.png"; echo $?)"
run --refs "$root/refs" pie
expect "--refs missing reference exits 2" "$([ $rc = 2 ]; echo $?)"

# one failure
FAKE_FAIL=bar run
expect "one fail exits 1" "$([ $rc = 1 ]; echo $?)"
expect "one fail summary" "$([ "$(grep '^CAMCHECK-SUMMARY' <<<"$out")" = "CAMCHECK-SUMMARY screen=m5stack-core-basic pass=2 fail=1" ]; echo $?)"
export FAKE_FAIL=
unset FAKE_FAIL

# tool errors
FAKE_RENDER_FAIL=1 run
expect "render failure exits 2" "$([ $rc = 2 ]; echo $?)"
CAPTURE_CMD='true' run line
expect "empty capture exits 2" "$([ $rc = 2 ]; echo $?)"
CAPTURE_CMD='printf JPG' run --no-show line
expect "CAPTURE_CMD replaces ssh" "$([ $rc = 0 ] && lacks '^ssh'; echo $?)"

# scratch stays under TMPDIR and is removed
run
expect "scratch removed" "$([ -z "$(ls -A "$root/tmp")" ]; echo $?)"
expect "scratch paths under TMPDIR" "$(! grep -o ' /tmp/[^ ]*' "$log" | grep -q .; echo $?)"
expect "references rendered under TMPDIR" "$(has -- "--out $root/tmp/camera-check\."; echo $?)"

if [ "$failures" -gt 0 ]; then
    echo "$failures check(s) failed"
    exit 1
fi
echo "all checks passed"
