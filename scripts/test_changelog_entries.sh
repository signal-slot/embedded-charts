#!/usr/bin/env bash
# Tests scripts/changelog_entries.sh. Needs no network.
#
# Usage: bash scripts/test_changelog_entries.sh

set -euo pipefail

root=$(cd "$(dirname "$0")/.." && pwd)
script=$root/scripts/changelog_entries.sh

work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT

# Keep the caller's git settings and repository out of the test.
unset GIT_DIR GIT_WORK_TREE GIT_INDEX_FILE
export GIT_CONFIG_GLOBAL=/dev/null GIT_CONFIG_NOSYSTEM=1
export GIT_AUTHOR_NAME=test GIT_AUTHOR_EMAIL=test@example.com
export GIT_COMMITTER_NAME=test GIT_COMMITTER_EMAIL=test@example.com

failures=0

# run CASE [ARGS...]: output in $work/out, messages in $work/err.
run() {
  case_name=$1
  shift
  bash "$script" "$@" > "$work/out" 2> "$work/err" || {
    echo "FAIL: $case_name: the script failed: $(cat "$work/err")"
    failures=$((failures + 1))
  }
}

# expect FILE: compares FILE with the text on stdin.
expect() {
  cat > "$work/expected"
  diff -u "$work/expected" "$1" || {
    echo "FAIL: $case_name: unexpected $(basename "$1")"
    failures=$((failures + 1))
  }
}

# Every commit is a minute younger than the one before.
clock=1900000000
tick() {
  clock=$((clock + 60))
  export GIT_AUTHOR_DATE="$clock +0000" GIT_COMMITTER_DATE="$clock +0000"
}

commit() {
  tick
  git commit -q --allow-empty --cleanup=verbatim -m "$1"
}

git init -q -b main "$work/repo"
cd "$work/repo"

commit $'old\n\nChangelog:\n- Released already.'
git tag -a v0.1.0 -m v0.1.0

commit $'one\n\nBody text.\n\nChangelog:\n- First entry,\n  on two lines.\n\nCo-Authored-By: A <a@example.com>\nSigned-off-by: B <b@example.com>'
commit $'no entry\n\nJust a body.\n\nCo-Authored-By: A <a@example.com>'
commit $'two\n\nChangelog (breaking):\n- First breaking entry.\nRefs: #1'

git checkout -q -b side
commit $'side\n\nChangelog:\n- Entry from a branch.'
git checkout -q main
commit $'three\n\nChangelog:\n- Third entry.\n- Fourth entry.\n\nChangelog (breaking):\n- Second breaking entry.'
tick
git merge -q --no-ff side -m $'merge side\n\nChangelog:\n- Entry of a merge commit.'

# The same change, committed a second time.
commit $'two again\n\nChangelog (breaking):\n- First breaking entry.\n\n(cherry picked from commit 0123abc)'
# A squash merge of two commits, as GitHub writes it.
commit $'squash (#2)\n\n* part one\n\nChangelog:\n- Squashed one.\n\n* part two\n\nChangelog:\n- Squashed two.\n\n---------\n\nCo-authored-by: A <a@example.com>'

run "default range"
expect "$work/out" <<'END'
### Breaking changes
- First breaking entry.
- Second breaking entry.

### Changes
- First entry,
  on two lines.
- Entry from a branch.
- Third entry.
- Fourth entry.
- Squashed one.
- Squashed two.
END
expect "$work/err" < /dev/null

run "two refs" HEAD~2 HEAD~1
expect "$work/out" <<'END'
### Breaking changes
- First breaking entry.
END

git tag v0.2.0
run "nothing since the tag"
expect "$work/out" < /dev/null

commit $'four\n\nChangelog: written on the same line'
run "entry without bullets"
expect "$work/out" < /dev/null
grep -q 'without bullets' "$work/err" || {
  echo "FAIL: $case_name: no warning"
  failures=$((failures + 1))
}

git tag -d v0.1.0 v0.2.0 > /dev/null
if bash "$script" > /dev/null 2>&1; then
  echo "FAIL: no release tag: the script succeeded"
  failures=$((failures + 1))
fi

if [ "$failures" -ne 0 ]; then
  echo "$failures failure(s)"
  exit 1
fi
echo "changelog entries: all tests passed"
