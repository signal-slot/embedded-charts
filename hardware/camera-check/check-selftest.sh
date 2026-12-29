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
cap=
warped=
diff=
prev=
for a in "$@"; do
    [ "$prev" = --out ] && out=$a
    [ "$prev" = --reference ] && ref=$a
    [ "$prev" = --capture ] && cap=$a
    [ "$prev" = --save-warped ] && warped=$a
    [ "$prev" = --save-diff ] && diff=$a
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
    [ -z "${FAKE_STDERR:-}" ] || printf '%s\n' "$FAKE_STDERR" >&2
    v=PASS
    case " ${FAKE_FAIL:-} " in *" $s "*) v=FAIL ;; esac
    # Like the real tool, write no pictures when the screen is not found.
    case " ${FAKE_NOT_FOUND:-} " in
    *" $s "*)
        echo "CAMCHECK capture=$cap reference=$ref screen=not-found verdict=FAIL"
        exit 1
        ;;
    esac
    [ -z "$warped" ] || printf 'warped %s' "$s" >"$warped"
    [ -z "$diff" ] || printf 'diff %s' "$s" >"$diff"
    echo "CAMCHECK capture=$cap reference=$ref screen=found layout=0.9 colour=0.9 present=3/3 ${FAKE_LAST_WORD:-verdict=$v}"
    if [ -n "${FAKE_STATUS:-}" ]; then
        echo "fake compare error" >&2
        exit "$FAKE_STATUS"
    fi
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

# a JPEG (ff d8) must end with its end marker (ff d9)
CAPTURE_CMD='printf "\\377\\330cut"' run --no-show line
expect "cut-off JPEG exits 2" "$([ $rc = 2 ] && grep -q 'cut off' "$root/err" && lacks 'compare/Cargo.toml'; echo $?)"
CAPTURE_CMD='printf "\\377\\330all\\377\\331"' run --no-show line
expect "complete JPEG is compared" "$([ $rc = 0 ] && has 'compare/Cargo.toml'; echo $?)"
fixtures=0
for f in "$here"/fixtures/*.jpg; do
    [ -f "$f" ] || continue
    fixtures=$((fixtures + 1))
    # shellcheck disable=SC2016 # expanded by the sh -c of check.sh
    FIXTURE=$f CAPTURE_CMD='cat "$FIXTURE"' run --no-show line
    expect "committed still is complete: ${f##*/}" "$([ $rc = 0 ]; echo $?)"
done
expect "there are committed stills to try" "$([ "$fixtures" -gt 0 ]; echo $?)"

# the verdict and the exit status of compare must agree
for status in 2 101; do
    FAKE_STATUS=$status run line
    expect "PASS line with status $status exits 2 and shows stderr" "$([ $rc = 2 ] && grep -q 'fake compare error' "$root/err" && ! grep -q -e '^CAMCHECK' <<<"$out"; echo $?)"
done
FAKE_FAIL=line FAKE_STATUS=0 run line
expect "FAIL line with status 0 exits 2" "$([ $rc = 2 ]; echo $?)"
for word in present=3/3 verdict=PASSX /x/verdict=PASS; do
    FAKE_LAST_WORD=$word run line
    expect "line ending in $word exits 2" "$([ $rc = 2 ]; echo $?)"
done
mkdir -p "$root/verdict=PASS"
: >"$root/verdict=PASS/line.png"
FAKE_FAIL=line run --refs "$root/verdict=PASS" line
expect "verdict=PASS in a path does not count" "$([ $rc = 1 ]; echo $?)"

# CDPATH must not redirect the relative cd to the script's own directory
mkdir -p "$root/decoy/camera-check"
cd "$here/.."
real_check=$check
check=camera-check/check.sh
CDPATH=$root/decoy run --no-show line
check=$real_check
cd "$here"
expect "CDPATH is ignored" "$([ $rc = 0 ] && has -- "--manifest-path $here/compare/Cargo.toml"; echo $?)"

# scratch stays under TMPDIR and is removed
run
expect "scratch removed" "$([ -z "$(ls -A "$root/tmp")" ]; echo $?)"
# Without TMPDIR (CI), $root is itself under /tmp: only other /tmp paths count.
expect "scratch paths under TMPDIR" "$(! grep -o ' /tmp/[^ ]*' "$log" | grep -v -F " $root/" | grep -q .; echo $?)"
expect "references rendered under TMPDIR" "$(has -- "--out $root/tmp/camera-check\."; echo $?)"

# --keep
# The scratch directory has a random name; replace it before comparing runs.
scratch() { sed "s|$root/tmp/camera-check\.[A-Za-z0-9]*|SCRATCH|g"; }
compare_calls() { grep 'compare/Cargo.toml' "$log" | scratch; }
# The exact compare call of check.sh without --keep: <scenario> [<extra>]
plain_call() {
    echo "cargo run --release --locked -q --manifest-path $here/compare/Cargo.toml --" \
        "--capture SCRATCH/$1.jpg --reference SCRATCH/refs/$1.png" \
        "--calibration $here/fixtures/tailvision-02.toml${2:+ $2} --ignore 0,0,320,16"
}
# The same call with --keep <dir>: <scenario> <dir> [<extra>]
keep_call() {
    echo "$(plain_call "$1" "${3:-}") --save-warped $2/$1-warped.png --save-diff $2/$1-diff.png"
}
# kept <dir> <scenario>: the four files of a compared scenario are there.
kept() {
    [ "$(cat "$1/$2.jpg" 2>/dev/null)" = JPEG ] && [ -f "$1/$2-reference.png" ] &&
        [ "$(cat "$1/$2-warped.png" 2>/dev/null)" = "warped $2" ] &&
        [ "$(cat "$1/$2-diff.png" 2>/dev/null)" = "diff $2" ]
}
listing() { (cd "$1" && LC_ALL=C ls -A | tr '\n' ' '); }
advised() { # <dir>
    grep -q -F "pictures kept in $1" "$root/err" &&
        grep -q 'warped.*next to.*reference.*even after a PASS' "$root/err"
}

run
plain_out=$(scratch <<<"$out")
expect "without --keep the compare arguments are unchanged" "$([ "$(compare_calls)" = "$(plain_call line; plain_call bar; plain_call pie)" ]; echo $?)"
expect "without --keep no pictures are mentioned" "$(! grep -q -e 'kept' -e 'warped' "$root/err"; echo $?)"
run --screen frdm-mcxa153 line
expect "without --keep the frdm compare arguments are unchanged" "$([ "$(compare_calls)" = "$(plain_call line '--screen frdm-mcxa153')" ]; echo $?)"

# after a PASS; the directory and its parents are created
keep=$root/keep/pass
run --keep "$keep"
expect "--keep PASS exits 0" "$([ $rc = 0 ]; echo $?)"
expect "--keep leaves standard output unchanged" "$([ "$(scratch <<<"$out")" = "$plain_out" ]; echo $?)"
expect "--keep keeps four files per scenario" "$(kept "$keep" line && kept "$keep" bar && kept "$keep" pie; echo $?)"
expect "--keep leaves nothing else" "$([ "$(listing "$keep")" = "bar-diff.png bar-reference.png bar-warped.png bar.jpg line-diff.png line-reference.png line-warped.png line.jpg pie-diff.png pie-reference.png pie-warped.png pie.jpg " ]; echo $?)"
expect "--keep adds only the save options to compare" "$([ "$(compare_calls)" = "$(keep_call line "$keep"; keep_call bar "$keep"; keep_call pie "$keep")" ]; echo $?)"
expect "--keep names the directory and gives advice" "$(advised "$keep"; echo $?)"
expect "--keep still removes the scratch directory" "$([ -z "$(ls -A "$root/tmp")" ]; echo $?)"

# after a FAIL
keep=$root/keep/fail
FAKE_FAIL=bar run --keep "$keep"
expect "--keep FAIL exits 1" "$([ $rc = 1 ]; echo $?)"
expect "--keep FAIL ends with the summary" "$([ "$(tail -n 1 "$root/out")" = "CAMCHECK-SUMMARY screen=m5stack-core-basic pass=2 fail=1" ]; echo $?)"
expect "--keep FAIL keeps the pictures" "$(kept "$keep" line && kept "$keep" bar && kept "$keep" pie; echo $?)"
expect "--keep FAIL names the directory and gives advice" "$(advised "$keep"; echo $?)"

# screen not found; pictures of an earlier run must not stay beside the new capture
keep=$root/keep/notfound
mkdir -p "$keep"
for f in line-warped.png line-diff.png line.jpg line-reference.png notes.txt other-warped.png; do
    printf 'old' >"$keep/$f"
done
FAKE_NOT_FOUND=line run --keep "$keep" line bar
expect "--keep not-found exits 1" "$([ $rc = 1 ]; echo $?)"
expect "--keep not-found goes on" "$([ "$(grep -c '^CAMCHECK ' <<<"$out")" = 2 ] && kept "$keep" bar; echo $?)"
expect "--keep not-found keeps capture and reference" "$([ "$(cat "$keep/line.jpg")" = JPEG ] && [ -f "$keep/line-reference.png" ] && [ ! -s "$keep/line-reference.png" ]; echo $?)"
expect "--keep not-found leaves no stale pictures" "$([ ! -e "$keep/line-warped.png" ] && [ ! -e "$keep/line-diff.png" ]; echo $?)"
expect "--keep leaves other files alone" "$([ "$(cat "$keep/notes.txt")" = old ] && [ "$(cat "$keep/other-warped.png")" = old ]; echo $?)"
expect "--keep not-found names the directory" "$(advised "$keep"; echo $?)"

# a relative directory, and a copy of a --refs reference
printf 'PNG' >"$root/refs/line.png"
cd "$root"
run --keep "rel dir" --refs "$root/refs" line
cd "$here"
expect "--keep takes a relative directory with a space" "$([ $rc = 0 ] && kept "$root/rel dir" line; echo $?)"
expect "--keep copies the --refs reference" "$([ "$(cat "$root/rel dir/line-reference.png")" = PNG ]; echo $?)"

# without a usable value
run --keep
expect "--keep without a value exits 2" "$([ $rc = 2 ] && grep -q -e '--keep needs a directory' "$root/err"; echo $?)"
run --keep ''
expect "--keep with an empty value exits 2" "$([ $rc = 2 ]; echo $?)"
run --keep --no-show line
expect "--keep followed by an option exits 2 and runs nothing" "$([ $rc = 2 ] && [ ! -s "$log" ]; echo $?)"
: >"$root/plainfile"
run --keep "$root/plainfile" line
expect "--keep on a file exits 2 and runs nothing" "$([ $rc = 2 ] && [ ! -s "$log" ]; echo $?)"

# warnings of compare reach the person at the board
advice='do not save them as a calibration; --calibration or --corners gives a reliable result'
coarse="camera-compare: warning: the corners are coarse (their refinement failed); $advice"
past="camera-compare: warning: the corners may reach past the screen (something lit beside it?); $advice"
future='camera-compare: warning: a reason that check.sh has never seen'
note='camera-compare: screen section [desk] of cal.toml'
# shown <line> <count>: standard error of check.sh has the whole line that often.
shown() { [ "$(grep -c -x -F -e "$1" "$root/err")" = "$2" ]; }
for w in "$coarse" "$past" "$future"; do
    FAKE_STDERR=$w run line
    expect "warning is shown: ${w#camera-compare: warning: }" "$([ $rc = 0 ] && shown "$w" 1 && ! grep -q 'warning' <<<"$out"; echo $?)"
done
FAKE_STDERR=$(printf '%s\n%s\n%s' "$note" "$coarse" "$future") FAKE_FAIL=bar run
expect "every warning of every scenario is shown, PASS or FAIL" "$([ $rc = 1 ] && shown "$coarse" 3 && shown "$future" 3; echo $?)"
expect "other lines of compare's standard error are not" "$(shown "$note" 0; echo $?)"
FAKE_STDERR=$coarse FAKE_STATUS=2 run line
expect "a warning before a tool error is shown once" "$([ $rc = 2 ] && shown "$coarse" 1; echo $?)"
run line
expect "a run without a warning shows none" "$([ $rc = 0 ] && ! grep -q 'camera-compare: warning' "$root/err"; echo $?)"

if [ "$failures" -gt 0 ]; then
    echo "$failures check(s) failed"
    exit 1
fi
echo "all checks passed"
