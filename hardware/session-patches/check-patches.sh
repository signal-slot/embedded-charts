#!/usr/bin/env bash
# Apply the patches of this directory to a copy of a committed tree and test
# the result there. Needs no board.
#
#   hardware/session-patches/check-patches.sh [commit]      (default: HEAD)
#
#   1. Every patch applies, in the order of its number. A patch whose change is
#      already in the tree is a note, not an error.
#   2. With all patches, hardware/run-selftest.sh, hardware/tests/run_sh_mock.sh
#      and hardware/measure-tables-selftest.sh pass.
#   3. Every case that 02 and 04 add fails without the script patches, and every
#      case that 11 and 13 add fails with 01 to 04 but without 10 and 12. The few
#      that only accompany such a case are listed in this script.
#   4. A good log of each board passes run.sh check and measure-tables.sh.
#   5. shellcheck reports nothing on the patched scripts (skipped without it).
#
# The working tree is only read. Scratch files go to a new directory under
# $TMPDIR, else under target/, which is removed at the end. The self-tests run
# side by side; the mock test waits about 90 s for its timeouts. It builds
# chart-bench in a target directory of its own: the good logs of step 4 build it
# too, in the same copy, and Cargo releases its lock before it starts the
# program, so one run could start the binary the other built with other features.
#
# Exit status: 0 if all is well, 1 if a check failed, 2 if it could not run.
set -euo pipefail

here=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
root=$(git -C "$here" rev-parse --show-toplevel)
rev=$(git -C "$root" rev-parse --verify --quiet "${1:-HEAD}^{commit}") || {
    echo "error: no commit '${1:-HEAD}'" >&2
    exit 2
}
base=${TMPDIR:-$root/target}
mkdir -p "$base"
work=$(mktemp -d "$base/session-patches.XXXXXX")
trap 'rm -rf "$work"' EXIT
mkdir "$work/tmp"
export TMPDIR=$work/tmp

bad=0
ok() { echo "ok    $*"; }
fail() {
    echo "FAIL  $*"
    bad=1
}

# apply <tree> <patch> [option]: the ceiling keeps git from taking the scratch
# tree for a part of a repository around it.
apply() {
    (cd "$work/$1" && GIT_CEILING_DIRECTORIES=$work git apply "${@:3}" "$2") 2>>"$work/apply.log"
}

echo "Session patches on ${rev:0:12}"
# before: as committed; after: all patches; without: of 01 to 04 only the
# self-test patches; stored: all patches but 10 and 12. peeled: scratch.
trees=(before after without stored)
for tree in "${trees[@]}" peeled; do
    mkdir "$work/$tree"
    git -C "$root" archive "$rev" | tar -x -C "$work/$tree"
done

# Which patches have landed: taken out from the last to the first, because a
# later patch changes lines that an earlier one of the same file wrote.
patches=("$here"/[0-9]*.patch)
landed=
for ((i = ${#patches[@]} - 1; i >= 0; i--)); do
    if apply peeled "${patches[i]}" --reverse; then landed+=" ${patches[i]##*/}"; fi
done

for patch in "${patches[@]}"; do
    name=${patch##*/}
    case "$landed " in
    *" $name "*)
        echo "note  $name is already in this commit"
        continue
        ;;
    esac
    if apply after "$patch"; then
        ok "$name applies"
    else
        fail "$name does not apply"
        tail -n 3 "$work/apply.log"
    fi
    case $name in
    02-* | 04-*) apply without "$patch" || true ;;
    esac
    case $name in
    10-* | 12-*) ;;
    *) apply stored "$patch" || true ;;
    esac
done

# ------------------------------------------------------------- the self-tests
# selftest <tree> <name> <script>: leaves the output and the exit status
selftest() {
    local rc=0
    bash "$work/$1/hardware/$3" >"$work/$1.$2" 2>&1 || rc=$?
    echo "$rc" >"$work/$1.$2.rc"
}
# The host reference is built and compared in the patched tree only: in the other
# trees no new case needs it, and the builds would slow each other down. There,
# CARGO names no program, and run-selftest.sh skips those cases.
for tree in "${trees[@]}"; do
    if [ "$tree" = after ]; then
        selftest "$tree" run run-selftest.sh &
    else
        CARGO=$work/no-cargo selftest "$tree" run run-selftest.sh &
    fi
    selftest "$tree" tables measure-tables-selftest.sh &
done
mock_target=$work/mock-target
CARGO_TARGET_DIR=$mock_target selftest after mock tests/run_sh_mock.sh &

# ---------------------------------------------------------------- good logs
# The std lines are those of the host reference, the switch-protocol blocks the
# invented ones of hardware/measure-tests.
good_log() {
    local board=$1 synthetic=$2 crlf=$3 log=$work/$1$3.log tree=$work/after/hardware
    sed 's/ cycles=- us=- stack=- / cycles=5 us=- stack=7 /' "$work/$board.ref" >"$log"
    grep -v 'READY\|RUN board=' "$tree/measure-tests/$synthetic" >>"$log"
    [ -z "$crlf" ] || sed -i 's/\r*$/\r/' "$log"
    if "$tree/run.sh" check "$board" "$log" "$work/$board.ref" >"$work/out" 2>&1 &&
        ! grep -q '^\(WARN\|ERROR\)' "$work/out"; then
        ok "good log, $board${crlf:+, CR LF}: run.sh check"
    else
        fail "good log, $board${crlf:+, CR LF}: run.sh check"
        cat "$work/out"
    fi
    if "$tree/measure-tables.sh" "$log" >"$work/out" 2>&1 && ! grep -q WARNING "$work/out"; then
        ok "good log, $board${crlf:+, CR LF}: measure-tables.sh"
    else
        fail "good log, $board${crlf:+, CR LF}: measure-tables.sh"
        cat "$work/out"
    fi
}
for board in frdm-mcxa153 m5stack-core-basic; do
    if ! (cd "$work/after" && cargo run -q --manifest-path hardware/chart-bench/Cargo.toml \
        --example reference -- "$board") >"$work/$board.ref" 2>"$work/cargo.err"; then
        cat "$work/cargo.err" >&2
        kill "$(jobs -p)" 2>/dev/null || true
        exit 2
    fi
    synthetic="synthetic-frdm.log"
    [ "$board" = frdm-mcxa153 ] || synthetic="synthetic-m5.log"
    good_log "$board" "$synthetic" ""
    good_log "$board" "$synthetic" -crlf
done

wait
for name in run mock tables; do
    if [ "$(cat "$work/after.$name.rc")" = 0 ]; then
        ok "self-test '$name' with the patches: $(grep -c '^\(ok\|PASS\) ' "$work/after.$name") cases"
    else
        fail "self-test '$name' with the patches"
        grep '^FAIL' "$work/after.$name" || tail -n 20 "$work/after.$name"
    fi
done

# Only the mock test is given this directory, so the binary shows that it used it.
if [ -x "$mock_target/debug/examples/reference" ]; then
    ok "self-test 'mock' built chart-bench in its own target directory"
else
    fail "self-test 'mock' did not build chart-bench in its own target directory"
fi

# ----------------------------------------- the new cases without the scripts
# cases <file> <ok|FAIL>...: the names of the cases with that result, without
# what differs between a pass and a failure: the reason, and the exit status that
# measure-tables-selftest.sh adds.
cases() {
    local file=$1 result
    shift
    for result; do sed -n "s/^$result  *//p" "$file"; done |
        sed 's/: exit [0-9]*\(, wanted [0-9]*\)\{0,1\}$//; s/: no line \(with\|matching\) .*//
            s/ (exit [0-9]*, wanted .*)$//; s/^\(run: Ctrl-C during [^:]*\): .*/\1/
            s/^\(run: CARGO_TARGET_DIR: the\) .* image \(is\|was\) flashed$/\1 new image is flashed/' | sort -u
}
# Cases of 11 and 13 that pass without 10 and 12 too: the exit status 0 beside a
# case for the warning, and the good log.
cat >"$work/companions" <<'EOF'
a short chart block
a time lost a digit
no warning for the good log
rerun with another checksum
run: CARGO_TARGET_DIR is set
the good log again
EOF
# new_cases <name> <number of the self-test patch> <tree without the script
# patch> <tree whose cases are the old ones>...
new_cases() {
    local name=$1 number=$2 without=$3 tree count
    shift 3
    case $landed in
    *" $number-"*)
        echo "note  self-test '$name': no new cases, patch $number is in this commit"
        return
        ;;
    esac
    # New: the case is not in the old output, or a patch changed what it wants,
    # so that it fails without the script patch.
    for tree; do cases "$work/$tree.$name" ok FAIL; done | sort -u >"$work/old"
    cases "$work/$without.$name" FAIL >"$work/failed"
    cases "$work/$without.$name" ok FAIL | comm -13 "$work/old" - | sort -u - "$work/failed" >"$work/new"
    comm -23 "$work/new" "$work/failed" | sed 's/^\[[^]]*\] //' | sort -u |
        comm -23 - "$work/companions" >"$work/useless"
    count=$(wc -l <"$work/failed")
    if [ "$(cat "$work/$without.$name.rc")" = 0 ] || [ "$count" = 0 ] || [ -s "$work/useless" ]; then
        fail "self-test '$name': new cases of patch $number that pass without the script patch: $(cat "$work/useless")"
    else
        ok "self-test '$name': $count new or changed cases of patch $number fail without the script patch:"
        sed 's/^\[[^]]*\] //' "$work/failed" | sort -u | sed 's/^/        /'
    fi
}
new_cases run 02 without before
new_cases tables 04 without before
new_cases run 11 stored before without
new_cases tables 13 stored before without

if command -v shellcheck >/dev/null; then
    scripts=()
    for script in run.sh run-selftest.sh measure-tables.sh measure-tables-selftest.sh; do
        scripts+=("$work/after/hardware/$script")
    done
    if shellcheck "${scripts[@]}"; then ok "shellcheck"; else fail "shellcheck"; fi
else
    echo "SKIP  shellcheck is not installed"
fi

if [ "$bad" = 0 ]; then echo "PASS ($SECONDS s)"; else echo "FAIL ($SECONDS s)"; fi
exit "$bad"
