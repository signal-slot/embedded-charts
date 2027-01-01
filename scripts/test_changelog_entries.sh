#!/usr/bin/env bash
# Tests scripts/changelog_entries.sh. Needs no network.
#
# Usage: bash scripts/test_changelog_entries.sh

# Backticks and the like in single quotes are text of the commit messages.
# shellcheck disable=SC2016

set -euo pipefail

root=$(cd "$(dirname "$0")/.." && pwd)
script=$root/scripts/changelog_entries.sh

work=$(mktemp -d "${TMPDIR:-/tmp}/changelog_entries.XXXXXX")
trap 'rm -rf "$work"' EXIT

# A repository that no setting of the caller reaches.
unset GIT_DIR GIT_WORK_TREE GIT_INDEX_FILE GIT_COMMON_DIR GIT_OBJECT_DIRECTORY
export GIT_CONFIG_GLOBAL=/dev/null GIT_CONFIG_NOSYSTEM=1
# A locale of the caller that is not installed makes bash warn on stderr.
export LC_ALL=C
export GIT_AUTHOR_NAME=Test GIT_AUTHOR_EMAIL=test@example.invalid
export GIT_COMMITTER_NAME=Test GIT_COMMITTER_EMAIL=test@example.invalid
repo=$work/repo
git init -q -b main "$repo"
cd "$repo"

failures=0
case_name=

fail() {
  echo "FAIL: $case_name: $1"
  failures=$((failures + 1))
}

# commit LINE...: a commit whose message is these lines. Sets $id.
commit() {
  printf '%s\n' "$@" | git commit -q --allow-empty --cleanup=verbatim -F -
  id=$(git log -1 --format=%h)
}

# run ARGUMENT...: entries in $work/out, messages in $work/err.
run() {
  status=0
  bash "$script" "$@" > "$work/out" 2> "$work/err" || status=$?
}

# expect FILE LINE...: FILE holds exactly these lines, or nothing without any.
expect() {
  local file=$1
  shift
  if [ "$#" -eq 0 ]; then
    : > "$work/expected"
  else
    printf '%s\n' "$@" > "$work/expected"
  fi
  diff -u "$work/expected" "$file" > "$work/difference" ||
    fail "$(basename "$file") differs:
$(cat "$work/difference")"
}

warning='changelog_entries: warning: commit'
none='changelog_entries: no changelog entries in this range'
edited='changelog_entries: these commits changed docs/CHANGELOG.md themselves; their lines are already in the file:'
co='Co-Authored-By: Someone <someone@example.invalid>'

commit 'chore: start'
start=$id

# start_case NAME: the following commits are the range $base.
start_case() {
  case_name=$1
  base=$(git rev-parse HEAD)
}

start_case "normal entry"
commit 'feat(gauge): add a needle' '' 'Why it is there.' '' 'Changelog:' '- A needle.'
normal=$id
run "$base"
[ "$status" -eq 0 ] || fail "exit status $status"
expect "$work/out" '### Added' '' "<!-- commits: $normal -->" '- A needle.'
expect "$work/err"

start_case "breaking entry"
commit 'fix!: rename draw' '' 'Changelog (breaking):  ' '- `draw` is now `render`.' '' "$co"
breaking=$id
run "$base..HEAD"
expect "$work/out" '### Breaking changes' '' "<!-- commits: $breaking -->" '- `draw` is now `render`.'
expect "$work/err"

start_case "both kinds in one message"
commit 'perf: faster fill' '' 'Changelog (breaking):' '- Removed `slow_fill`.' '' \
  'Changelog:' '- Fills are faster.' '' "$co"
both=$id
run "$base"
expect "$work/out" '### Breaking changes' '' "<!-- commits: $both -->" '- Removed `slow_fill`.' '' \
  '### Performance' '' "<!-- commits: $both -->" '- Fills are faster.'
expect "$work/err"

start_case "several bullets followed by trailers"
commit 'fix: three things' '' 'Changelog:' '' '- First,' '  on two lines.' '  - Nested.' '' \
  '- Second.' '* Third.' "$co" 'Signed-off-by: Someone <someone@example.invalid>'
several=$id
run "$base"
expect "$work/out" '### Fixed' '' "<!-- commits: $several -->" '- First,' '  on two lines.' \
  '  - Nested.' '' '- Second.' '* Third.'
expect "$work/err"

start_case "trailers after a blank line, and footers"
commit 'docs: words' '' 'Changelog:' '- Words.' '' 'BREAKING CHANGE: no' "$co"
words=$id
run "$base"
expect "$work/out" '### Changed' '' "<!-- commits: $words -->" '- Words.'
expect "$work/err" "$warning $words is marked as breaking but has no \"Changelog (breaking):\" entry"

start_case "commit without an entry"
commit 'refactor: move code' '' "$co"
run "$base"
[ "$status" -eq 0 ] || fail "exit status $status"
expect "$work/out"
expect "$work/err" "$none"

start_case "line that only begins with the word Changelog"
commit 'test: tables' '' 'Changelog lines and the table (turn 1)' '- Not an entry.' \
  'Changelog line for charts' '  Changelog:' '- Not one either.'
run "$base"
expect "$work/out"
expect "$work/err" "$none"

start_case "duplicate entry"
commit 'fix: land it' '' 'Changelog:' '- Landed.' '' "$co"
first=$id
commit 'chore: land it again' '' 'Changelog:' '- Landed.  ' ''
second=$id
run "$base"
expect "$work/out" '### Fixed' '' "<!-- commits: $first $second -->" '- Landed.'
expect "$work/err"

start_case "empty entry"
commit 'feat: nothing to say' '' 'Changelog:' '' "$co"
empty=$id
commit 'fix: only prose' '' 'Changelog:' 'No bullet here.'
prose=$id
run "$base"
[ "$status" -eq 0 ] || fail "exit status $status"
expect "$work/out"
expect "$work/err" "$warning $empty has a \"Changelog:\" line without any bullet" \
  "$warning $prose has a \"Changelog:\" line without any bullet" "$none"

start_case "breaking subject without a breaking entry"
commit 'feat(api)!: new names' '' 'Changelog:' '- New names.'
bang=$id
run "$base"
expect "$work/out" '### Added' '' "<!-- commits: $bang -->" '- New names.'
expect "$work/err" "$warning $bang is marked as breaking but has no \"Changelog (breaking):\" entry"

# Also: nothing in a message is run or read as a format.
start_case "non-ASCII text and text that looks like code"
odd='- é µ → 図表 😀 %s %n \n $(touch ran) `touch ran` "$HOME" \1 &'
commit 'fix: 図表 %s' '' 'Changelog:' "$odd"
unicode=$id
run "$base"
expect "$work/out" '### Fixed' '' "<!-- commits: $unicode -->" "$odd"
expect "$work/err"
[ ! -e ran ] || fail "ran a command from a message"

start_case "without commit ids"
run --no-ids "$first~1..$second"
expect "$work/out" '### Fixed' '' '- Landed.'

start_case "merge commits"
git checkout -q -b side
commit 'fix: on a side branch' '' 'Changelog:' '- From the side.'
side=$id
git checkout -q main
commit 'chore: meanwhile'
git merge -q --no-ff -m 'Merge branch side' side
run "$base"
expect "$work/out" '### Fixed' '' "<!-- commits: $side -->" '- From the side.'
expect "$work/err"

start_case "message of a merge commit"
git checkout -q -b side2
commit 'fix: branch work' '' 'Changelog:' '- Branch work.'
work_commit=$id
git checkout -q main
commit 'chore!: just before the merge' '' 'Changelog (breaking):' '- Before the merge.'
before_merge=$id
git merge -q --no-ff -m 'Merge branch side2' -m 'Changelog:
- Entry of a merge commit.' side2
run "$base"
expect "$work/out" '### Breaking changes' '' "<!-- commits: $before_merge -->" '- Before the merge.' '' \
  '### Fixed' '' "<!-- commits: $work_commit -->" '- Branch work.'
expect "$work/err"

start_case "squash merge of two commits"
commit 'fix: squash (#2)' '' '* part one' '' 'Changelog:' '- Squashed one.' '' '* part two' '' \
  'Changelog:' '- Squashed two.' '' '---------' '' "$co"
pair=$id
run "$base"
expect "$work/out" '### Fixed' '' "<!-- commits: $pair -->" '- Squashed one.' '- Squashed two.'
expect "$work/err"

start_case "commits that changed the changelog"
mkdir docs
echo '# Changelog' > docs/CHANGELOG.md
git add docs/CHANGELOG.md
commit 'fix: edit the file' '' 'Changelog:' '- Edited.'
editor=$id
cd docs
run "$base"
cd ..
expect "$work/out" '### Fixed' '' "<!-- commits: $editor -->" '- Edited.'
expect "$work/err" "$edited" "  $editor fix: edit the file"

start_case "order of the groups"
run --no-ids "$start"
grep '^### ' "$work/out" | tr '\n' ' ' > "$work/titles"
echo >> "$work/titles"
expect "$work/titles" '### Breaking changes ### Added ### Fixed ### Performance ### Changed '

start_case "empty range"
run HEAD..HEAD
[ "$status" -eq 0 ] || fail "exit status $status"
expect "$work/out"
expect "$work/err" "$none"

case_name="invalid range"
for range in no-such-commit "no-such-commit..HEAD" "$start..no-such-commit"; do
  run "$range"
  [ "$status" -eq 1 ] || fail "'$range': exit status $status"
  expect "$work/out"
  expect "$work/err" "changelog_entries: invalid range '$range': 'no-such-commit' is not a commit"
done
run "$start...HEAD"
[ "$status" -eq 1 ] || fail "three dots: exit status $status"
expect "$work/err" "changelog_entries: invalid range '$start...HEAD': use FROM..TO, not three dots"
for arguments in '' --all; do
  run "$arguments"
  [ "$status" -eq 2 ] || fail "'$arguments': exit status $status"
done
run "$start" HEAD HEAD
[ "$status" -eq 2 ] || fail "three arguments: exit status $status"

start_case "text inside an entry that looks like a trailer"
commit 'fix: wrapped' '' 'Changelog:' '- Works on' 'Cortex-M0: again.' '- Second.' 'Built-in: fonts too.' '' "$co"
wrapped=$id
run "$base"
expect "$work/out" '### Fixed' '' "<!-- commits: $wrapped -->" '- Works on' 'Cortex-M0: again.' \
  '- Second.' 'Built-in: fonts too.'
expect "$work/err"

start_case "lines that git and GitHub add"
commit 'fix: picked' '' 'Changelog:' '- Once.' '' '(cherry picked from commit 0123456789abcdef0123456789abcdef01234567)'
picked=$id
commit 'fix: squashed' '' 'Changelog:' '- Once.' '' '---------' '' "$co"
squashed=$id
commit 'fix: conflicted' '' 'Changelog:' '- Once.' '' '# Conflicts:' '#	src/lib.rs'
conflicted=$id
run "$base"
expect "$work/out" '### Fixed' '' "<!-- commits: $picked $squashed $conflicted -->" '- Once.'
expect "$work/err"

start_case "shallow clone"
git tag shallow-start
commit 'fix: one' '' 'Changelog:' '- One.'
commit 'fix: two' '' 'Changelog:' '- Two.'
git clone -q --depth 1 "file://$repo" "$work/shallow"
git -C "$work/shallow" fetch -q --depth 1 origin tag shallow-start
cd "$work/shallow"
run shallow-start
cd "$repo"
[ "$status" -eq 1 ] || fail "exit status $status"
expect "$work/out"
expect "$work/err" "changelog_entries: shallow clone: the history of 'shallow-start' is cut off; run git fetch --unshallow"

start_case "code blocks"
commit 'fix: the format' '' '```' 'Changelog:' '- example' '```' '' 'Changelog:' '- Real:' '```' 'Signed-off-by: x' '```' '- Last.'
block=$id
run "$base"
expect "$work/out" '### Fixed' '' "<!-- commits: $block -->" '- Real:' '```' 'Signed-off-by: x' '```' '- Last.'
expect "$work/err" "$warning $block has a \"Changelog:\" line in a code block, which is not read"

start_case "code blocks that open on a bullet or are indented"
commit 'fix: in a list' '' 'Changelog:' '- ```' '  a' '  ```' '- Then:' '```' 'Signed-off-by: x' '```' '- Last.'
listed_block=$id
commit 'fix: indented' '' 'Changelog:' '- Output:' '  ```' '---------' '  ```' '' "$co"
indented_block=$id
commit 'docs: the footer' '' '```' 'BREAKING CHANGE: example' '```'
run "$base"
expect "$work/out" '### Fixed' '' "<!-- commits: $listed_block -->" '- ```' '  a' '  ```' '- Then:' '```' 'Signed-off-by: x' '```' '- Last.' \
  "<!-- commits: $indented_block -->" '- Output:' '  ```' '---------' '  ```'
expect "$work/err"

start_case "lines that are almost a marker"
commit 'fix: typos' '' ' Changelog (breaking):' '- Gone.' '' '**Changelog:**' '' '- Bold.' '' '    Changelog:' '    - Squashed.'
typo=$id
run "$base"
expect "$work/out"
expect "$work/err" "$warning $typo has a line \" Changelog (breaking):\" that is not read as a marker" \
  "$warning $typo has a line \"**Changelog:**\" that is not read as a marker" \
  "$warning $typo has a line \"    Changelog:\" that is not read as a marker" "$none"

start_case "revert of a commit with an entry"
commit 'feat: taken back' '' 'Changelog:' '- Taken back.'
taken=$id
commit 'docs: how git words it' '' '```' "This reverts commit $(git rev-parse HEAD)." '```'
commit 'Revert "feat: taken back"' '' "This reverts commit $(git rev-parse HEAD~1)."
revert=$id
run "$base"
expect "$work/out" '### Added' '' "<!-- commits: $taken -->" '- Taken back.'
expect "$work/err" "$warning $revert reverts commit $taken, whose entry is still listed"

start_case "revert of a range of commits"
commit 'docs: before the range'
before=$(git rev-parse HEAD)
commit 'fix: merged by rebase' '' 'Changelog:' '- Rebased one.'
rebased_one=$id
commit 'chore: without an entry'
commit 'feat: merged by rebase too' '' 'Changelog:' '- Rebased two.'
rebased_two=$id
last=$(git rev-parse HEAD)
commit 'revert merge of a branch' '' 'Taken out again.' '' \
  "Reverts $before..$last (the commits of a rebase merge)."
range_revert=$id
commit 'revert it once more, with short ids' '' "Reverts ${before:0:12}..${last:0:12}"
short_revert=$id
run "$base"
[ "$status" -eq 0 ] || fail "exit status $status"
expect "$work/out" '### Added' '' "<!-- commits: $rebased_two -->" '- Rebased two.' '' \
  '### Fixed' '' "<!-- commits: $rebased_one -->" '- Rebased one.'
expect "$work/err" "$warning $range_revert reverts commit $rebased_one, whose entry is still listed" \
  "$warning $range_revert reverts commit $rebased_two, whose entry is still listed" \
  "$warning $short_revert reverts commit $rebased_one, whose entry is still listed" \
  "$warning $short_revert reverts commit $rebased_two, whose entry is still listed"

start_case "revert of a range that cannot be resolved"
commit 'fix: stays' '' 'Changelog:' '- Stays.'
stays=$id
unknown=0123456789abcdef0123456789abcdef01234567
head=$(git rev-parse HEAD)
commit 'revert an unknown start' '' "Reverts $unknown..$head."
unknown_start=$id
commit 'revert an unknown end' '' "Reverts $head..$unknown."
unknown_end=$id
commit 'revert nothing' '' "Reverts $head..$head."
nothing=$id
commit 'fix: after them' '' 'Changelog:' '- After them.'
after_them=$id
run "$base"
[ "$status" -eq 0 ] || fail "exit status $status"
expect "$work/out" '### Fixed' '' "<!-- commits: $stays -->" '- Stays.' \
  "<!-- commits: $after_them -->" '- After them.'
expect "$work/err" "$warning $unknown_start reverts the range $unknown..$head, which cannot be resolved" \
  "$warning $unknown_end reverts the range $head..$unknown, which cannot be resolved" \
  "$warning $nothing reverts the range $head..$head, which holds no commit"

start_case "sentences with the word Reverts"
before=$(git rev-parse HEAD)
commit 'fix: kept' '' 'Changelog:' '- Kept.'
kept=$id
range=$before..$(git rev-parse HEAD)
commit 'docs: prose' '' 'Reverts are rare here.' 'Reverts the default... for now.' \
  "Reverts $range would lose the fix, so it stays." "It says: Reverts $range" \
  "Reverts $range (a guess), which nobody ran." "Reverts ${range/../...}" \
  'Reverts added..faded' '' '```' "Reverts $range" '```'
run "$base"
expect "$work/out" '### Fixed' '' "<!-- commits: $kept -->" '- Kept.'
expect "$work/err"

start_case "subject that begins with the word Changelog"
commit 'Changelog corrections for the release' '' '- Not an entry.'
run "$base"
expect "$work/out"
expect "$work/err" "$none"

start_case "ends swapped"
run "HEAD..$start"
[ "$status" -eq 0 ] || fail "exit status $status"
expect "$work/out"
expect "$work/err" "changelog_entries: warning: 'HEAD..$start' lists nothing, its end is older than its start" "$none"

start_case "one-line form"
commit 'fix: plain' '' 'Changelog: inline text'
plain=$id
commit 'fix: breaking' '' 'Changelog (breaking): `draw` is gone.' '' "$co"
oneline=$id
commit 'fix: bold' '' '**Changelog (breaking):** Gone too.'
bold=$id
commit 'fix: squashed' '' 'Squashed commit of the following:' '' '    Changelog (breaking): Gone as well.'
indented=$id
commit 'fix: after a block' '' 'Changelog:' '- Kept.' '' 'changelog (breaking): Lower case.'
after=$id
run "$base"
[ "$status" -eq 0 ] || fail "exit status $status"
expect "$work/out" '### Fixed' '' "<!-- commits: $after -->" '- Kept.' '' 'changelog (breaking): Lower case.'
expect "$work/err" "$warning $plain has a line \"Changelog: inline text\" that is not read as a marker" \
  "$warning $oneline has a line \"Changelog (breaking): \`draw\` is gone.\" that is not read as a marker" \
  "$warning $bold has a line \"**Changelog (breaking):** Gone too.\" that is not read as a marker" \
  "$warning $indented has a line \"    Changelog (breaking): Gone as well.\" that is not read as a marker" \
  "$warning $after has a line \"changelog (breaking): Lower case.\" that is not read as a marker"

start_case "one-line words in a subject, in a code block and in the text of an entry"
commit 'Changelog: a subject' '' '```' 'Changelog (breaking): example' '```' '' 'Changelog:' '- The line' '  Changelog: is read.'
quiet=$id
run "$base"
expect "$work/out" '### Changed' '' "<!-- commits: $quiet -->" '- The line' '  Changelog: is read.'
expect "$work/err"

start_case "entry on a merge commit"
git checkout -q -b topic
commit 'chore: topic work'
git checkout -q main
commit 'chore: meanwhile again'
git merge -q --no-ff -m 'Merge branch topic' -m 'Changelog (breaking):
- From the merge.' topic
git checkout -q -b topic2
commit 'chore: more topic work'
git checkout -q main
git merge -q --no-ff -m 'Merge branch topic2' -m 'Changelog (breaking): One line on a merge.' topic2
run "$base"
expect "$work/out"
expect "$work/err" "$none"

start_case "last line that wraps to a word with a colon"
commit 'fix: wrapped word' '' 'Changelog:' '- Runs on' 'Cortex-M0: the tick.' '' "$co"
word=$id
commit 'fix: wrapped footer name' '' 'Changelog:' '- Now' 'Fixes: the tick.' '' "$co"
name=$id
run "$base"
expect "$work/out" '### Fixed' '' "<!-- commits: $word -->" '- Runs on' 'Cortex-M0: the tick.' \
  "<!-- commits: $name -->" '- Now'
expect "$work/err" "$warning $name has a line \"Fixes: the tick.\" that is left out of the entry as a trailer"

start_case "indented block from git merge --squash"
git checkout -q -b squashed
commit 'fix!: on the squashed branch' '' 'Changelog (breaking):' '- Squashed away.'
git checkout -q main
git merge -q --squash squashed > /dev/null
git commit -q --allow-empty -F "$(git rev-parse --git-path SQUASH_MSG)"
squash=$(git log -1 --format=%h)
run "$base"
expect "$work/out"
expect "$work/err" "$warning $squash has a line \"    Changelog (breaking):\" that is not read as a marker" "$none"

start_case "breaking commits that changed the changelog themselves"
echo '- A file line.' >> docs/CHANGELOG.md
git add docs/CHANGELOG.md
commit 'fix!: in the file'
filed=$id
echo '- A footer line.' >> docs/CHANGELOG.md
git add docs/CHANGELOG.md
commit 'refactor: footer in the file' '' 'BREAKING CHANGE: gone'
footered=$id
echo '- Both.' >> docs/CHANGELOG.md
git add docs/CHANGELOG.md
commit 'fix!: in the file and in the message' '' 'Changelog (breaking):' '- Both places.'
both_places=$id
commit 'fix!: nowhere'
nowhere=$id
run "$base"
[ "$status" -eq 0 ] || fail "exit status $status"
expect "$work/out" '### Breaking changes' '' "<!-- commits: $both_places -->" '- Both places.'
expect "$work/err" "$warning $nowhere is marked as breaking but has no \"Changelog (breaking):\" entry" \
  "$edited" "  $filed fix!: in the file (breaking commit)" \
  "  $footered refactor: footer in the file (breaking commit)" \
  "  $both_places fix!: in the file and in the message"

start_case "repeated bullets"
commit 'fix: one' '' 'Changelog:' '- Shared.' '- Own one,' '  continued.'
one=$id
commit 'fix: two' '' 'Changelog:' '- Own two.' '' '- Shared.' '' '- Same start,' '  tail A.'
two=$id
commit 'fix: three' '' 'Changelog:' '- Shared.' '- Same start,' '  tail B.' '- Own one,' '  continued.'
three=$id
run "$base"
expect "$work/out" '### Fixed' '' "<!-- commits: $one $two $three -->" '- Shared.' \
  "<!-- commits: $one $three -->" '- Own one,' '  continued.' \
  "<!-- commits: $two -->" '- Own two.' '' '- Same start,' '  tail A.' \
  "<!-- commits: $three -->" '- Same start,' '  tail B.'
expect "$work/err"
run --no-ids "$base"
expect "$work/out" '### Fixed' '' '- Shared.' '- Own one,' '  continued.' '- Own two.' '' \
  '- Same start,' '  tail A.' '- Same start,' '  tail B.'

start_case "nested bullets and code blocks stay with their bullet"
commit 'fix: nested' '' 'Changelog:' '- First:' '  - Detail.' '```' '- In code.' '```'
nested=$id
commit 'fix: nested again' '' 'Changelog:' '- Second:' '  - Detail.' '```' '- In code.' '```' \
  '- ```' '- In code.' '  ```' '- First:' '  - Detail.' '```' '- In code.' '```'
again=$id
run "$base"
expect "$work/out" '### Fixed' '' "<!-- commits: $nested $again -->" '- First:' '  - Detail.' '```' '- In code.' '```' \
  "<!-- commits: $again -->" '- Second:' '  - Detail.' '```' '- In code.' '```' '- ```' '- In code.' '  ```'
expect "$work/err"

start_case "a bullet that is plain in one commit and breaking in another"
commit 'fix: plain first' '' 'Changelog:' '- Gone.' '- Kept.'
plain_first=$id
commit 'fix!: then breaking' '' 'Changelog (breaking):' '- Gone.'
then_breaking=$id
commit 'fix: plain again' '' 'Changelog:' '- Gone.'
plain_again=$id
run "$base"
expect "$work/out" '### Breaking changes' '' "<!-- commits: $plain_first $then_breaking $plain_again -->" '- Gone.' '' \
  '### Fixed' '' "<!-- commits: $plain_first -->" '- Kept.'
expect "$work/err"

start_case "entries of other commit types"
commit 'chore: tidy' '' 'Changelog:' '- Tidied.'
run --no-ids "$base"
expect "$work/out" '### Changed' '' '- Tidied.'
expect "$work/err"

case_name="default range"
run --no-ids
[ "$status" -eq 1 ] || fail "no release tag: exit status $status"
expect "$work/out"
expect "$work/err" 'changelog_entries: no release tag found; fetch the tags or give the start commit'
git tag -a v0.1.0 -m v0.1.0
commit 'fix: after the release' '' 'Changelog:' '- After the release.'
released=$id
git tag not-a-release
commit 'chore: last'
run
[ "$status" -eq 0 ] || fail "exit status $status"
expect "$work/out" '### Fixed' '' "<!-- commits: $released -->" '- After the release.'
expect "$work/err"

start_case "two refs"
run --no-ids v0.1.0 HEAD~1
expect "$work/out" '### Fixed' '' '- After the release.'
expect "$work/err"

if [ "$failures" -ne 0 ]; then
  echo "$failures failure(s)"
  exit 1
fi
echo "changelog entries: all tests passed"
