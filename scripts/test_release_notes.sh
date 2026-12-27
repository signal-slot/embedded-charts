#!/usr/bin/env bash
# Tests scripts/release_notes.sh. Needs no network.
#
# Usage: bash scripts/test_release_notes.sh

set -euo pipefail

root=$(cd "$(dirname "$0")/.." && pwd)
script=$root/scripts/release_notes.sh
url=https://github.com/signal-slot/embedded-charts/blob/v9.9.9/docs/CHANGELOG.md
limit=125000 # GitHub's limit for a release body

work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT

failures=0
case_name=

fail() {
  echo "FAIL: $case_name: $1"
  failures=$((failures + 1))
}

# run CHANGELOG [VERSION]: notes in $work/out, messages in $work/err.
run() {
  bash "$script" "${2:-9.9.9}" "$1" "$url" > "$work/out" 2> "$work/err" ||
    fail "the script failed: $(cat "$work/err")"
}

size() { wc -c < "$1" | tr -d ' '; }

# The awk step that release.yml ran before the script.
old_step() {
  awk -v v=9.9.9 'index($0, "## [" v "]") == 1 { p = 1; print; next } p && /^## \[?[0-9]/ { exit } p' "$1"
}

# repeat COUNT TEXT: COUNT list entries, numbered so that each line is unique.
repeat() {
  TEXT=$2 awk -v n="$1" 'BEGIN { for (i = 1; i <= n; i++) printf "- %d %s\n", i, ENVIRON["TEXT"] }'
}

filler='A change that is described at some length, as entries in the changelog are.'

same_as_old() {
  old_step "$1" > "$work/old"
  cmp -s "$work/old" "$work/out" || fail "differs from the old awk step"
}

# What every shortened body must satisfy. $1 is the changelog.
check_shortened() {
  [ "$(size "$work/out")" -le "$limit" ] || fail "$(size "$work/out") bytes is over the limit"
  tail -n 1 "$work/out" | grep -qF "were shortened" || fail "does not say it was shortened"
  tail -n 1 "$work/out" | grep -qF "($url)." || fail "does not end with the link"
  # Cut only at line boundaries: every other line is a whole line of the input.
  sed '$d' "$work/out" | { LC_ALL=C grep -vxFf "$1" || true; } > "$work/partial"
  [ ! -s "$work/partial" ] || fail "holds a line that is not in the changelog"
  # The line before the blank one and the final sentence has content.
  sed '$d' "$work/out" | sed '$d' | tail -n 1 > "$work/last"
  if LC_ALL=C grep -qE '^#+[[:space:]]|^[[:space:]]*$' "$work/last"; then
    fail "ends with a heading or a blank line: $(cat "$work/last")"
  fi
  grep -q '^::warning::' "$work/err" || fail "no warning"
}

case_name="short section"
{
  printf '# Changelog\n\n## [9.9.9] - 2030-01-01\n\n### Added\n- One.\n\n'
  printf '### Breaking changes\n- Two.\n\n## [9.9.8]\n- Old.\n'
} > "$work/short.md"
run "$work/short.md"
same_as_old "$work/short.md"
[ ! -s "$work/err" ] || fail "unexpected message: $(cat "$work/err")"

case_name="output file"
bash "$script" 9.9.9 "$work/short.md" "$url" "$work/file" > "$work/stdout" || fail "the script failed"
cmp -s "$work/file" "$work/old" || fail "wrong file contents"
[ ! -s "$work/stdout" ] || fail "wrote to stdout too"

# The newest section that has text, which is Unreleased until a release renames
# it. It is given a test version in a scratch copy.
case_name="newest section of docs/CHANGELOG.md"
awk '
  /^## / { if (text) exit; held = ""; section = $0; sub(/^## \[[^]]*\]/, "## [9.9.9]", section); next }
  section != "" && !text && !/^[ \t]*$/ && !/^#/ { text = 1; printf "%s\n%s", section, held }
  section != "" && !text { held = held $0 "\n"; next }
  text
' "$root/docs/CHANGELOG.md" > "$work/current.md"
[ -s "$work/current.md" ] || fail "no section found"
run "$work/current.md"
old_step "$work/current.md" > "$work/old"
if [ "$(size "$work/old")" -le 124000 ]; then
  echo "newest section: $(size "$work/old") bytes, copied unchanged"
  same_as_old "$work/current.md"
else
  echo "newest section: $(size "$work/old") bytes, shortened to $(size "$work/out")"
  check_shortened "$work/current.md"
fi

case_name="section over the limit"
{
  printf '## [9.9.9]\n\n### Added\n'
  repeat 900 "$filler"
  printf '\n### Breaking changes\n- BREAKING one.\n- BREAKING two.\n\n### Fixed\n'
  repeat 900 "$filler"
  printf '\n## [9.9.8]\n- Old.\n'
} > "$work/long.md"
old_step "$work/long.md" > "$work/old"
[ "$(size "$work/old")" -gt "$limit" ] || fail "the old step's body is not over the limit"
echo "over-limit section: the old step gives $(size "$work/old") bytes"
run "$work/long.md"
check_shortened "$work/long.md"
[ "$(sed -n '1,4p' "$work/out")" = "$(printf '## [9.9.9]\n### Breaking changes\n- BREAKING one.\n- BREAKING two.')" ] ||
  fail "does not start with the breaking changes"
# The rest follows in its original order.
[ "$(grep '^### ' "$work/out" | tr '\n' ' ')" = "### Breaking changes ### Added ### Fixed " ] ||
  fail "wrong order: $(grep '^### ' "$work/out" | tr '\n' ' ')"
grep -qF 'incomplete' "$work/out" && fail "calls complete breaking changes incomplete"
echo "over-limit section: the script gives $(size "$work/out") bytes"

case_name="highlights that fit"
printf '## [9.9.9]\n\n> **Highlights.** First.\n\n### Added\n- One.\n\n### Breaking changes\n- Two.\n' > "$work/intro-short.md"
run "$work/intro-short.md"
cmp -s "$work/intro-short.md" "$work/out" || fail "a section that fits was not copied byte for byte"

# Text above the first subsection stays on top of shortened notes.
case_name="text above the first subsection"
{
  printf '## [9.9.9]\n\n> **Highlights.** First.\n\n### Added\n'
  repeat 1800 "$filler"
  printf '\n### Breaking changes\n- BREAKING one.\n'
} > "$work/intro.md"
run "$work/intro.md"
check_shortened "$work/intro.md"
[ "$(sed -n '1,6p' "$work/out")" = "$(printf '## [9.9.9]\n\n> **Highlights.** First.\n\n### Breaking changes\n- BREAKING one.')" ] ||
  fail "does not start with the highlights and then the breaking changes"
grep -qF 'incomplete' "$work/out" && fail "calls complete breaking changes incomplete"

case_name="highlights and breaking changes over the limit"
{
  printf '## [9.9.9]\n\n> **Highlights.** First.\n\n### Added\n- Added.\n\n### Breaking changes\n'
  repeat 2000 "$filler"
} > "$work/intro-breaking.md"
run "$work/intro-breaking.md"
check_shortened "$work/intro-breaking.md"
[ "$(sed -n '1,5p' "$work/out")" = "$(printf '## [9.9.9]\n\n> **Highlights.** First.\n\n### Breaking changes')" ] ||
  fail "does not start with the highlights and then the breaking changes"
grep -qF 'list of breaking changes is incomplete' "$work/out" || fail "does not say the list is incomplete"

case_name="highlights over the limit"
{
  printf '## [9.9.9]\n\n'
  repeat 2000 "$filler" | sed 's/^/> /'
  printf '\n### Breaking changes\n- BREAKING one.\n'
} > "$work/intro-long.md"
run "$work/intro-long.md"
check_shortened "$work/intro-long.md"
[ "$(sed -n '1,3p' "$work/out")" = "$(sed -n '1,3p' "$work/intro-long.md")" ] ||
  fail "does not start with the highlights"
grep -qF 'list of breaking changes is incomplete' "$work/out" || fail "does not say the list is incomplete"
[ "$(size "$work/out")" -gt 123000 ] || fail "cut far too much"

case_name="breaking changes over the limit"
{
  printf '## [9.9.9]\n\n### Added\n- Added.\n\n### Breaking changes\n'
  repeat 2000 "$filler"
} > "$work/breaking.md"
run "$work/breaking.md"
check_shortened "$work/breaking.md"
[ "$(sed -n 2p "$work/out")" = "### Breaking changes" ] || fail "does not start with the breaking changes"
grep -qF 'list of breaking changes is incomplete' "$work/out" || fail "does not say the list is incomplete"
grep -qxF -- '- Added.' "$work/out" && fail "kept a later entry although breaking changes were cut"
[ "$(size "$work/out")" -gt 123000 ] || fail "cut far too much"

case_name="line longer than the limit"
long_line=$(head -c 130000 /dev/zero | tr '\0' x)
printf '## [9.9.9]\n\n### Breaking changes\n- Short.\n\n### Added\n- %s\n- After.\n' "$long_line" > "$work/line.md"
run "$work/line.md"
check_shortened "$work/line.md"
[ "$(sed '$d' "$work/out")" = "$(printf '## [9.9.9]\n### Breaking changes\n- Short.\n')" ] ||
  fail "wrong content before the final sentence"
grep -qF 'incomplete' "$work/out" && fail "calls complete breaking changes incomplete"

case_name="only one long line"
printf '## [9.9.9]\n\n### Breaking changes\n- %s\n' "$long_line" > "$work/only.md"
run "$work/only.md"
check_shortened "$work/only.md"
[ "$(grep -c . "$work/out")" -eq 1 ] || fail "left a heading with nothing under it"

case_name="code block at the cut"
{
  printf '## [9.9.9]\n\n### Added\n- First.\n\n```rust\n'
  repeat 2000 "$filler"
  printf '```\n'
} > "$work/fence.md"
run "$work/fence.md"
check_shortened "$work/fence.md"
grep -q '```' "$work/out" && fail "left a code block open"

case_name="missing section"
run "$work/short.md" 1.2.3
printf 'Release 1.2.3\n\nSee [CHANGELOG.md](%s) for details.\n' "$url" > "$work/expected"
cmp -s "$work/expected" "$work/out" || fail "wrong generic notes"
grep -q '^::warning::' "$work/err" || fail "no warning"
bash "$script" 1.2.3 "$work/short.md" "$url" "$work/file" > "$work/stdout" || fail "the script failed"
grep -q '^::warning::' "$work/stdout" || fail "no warning on stdout with an output file"

case_name="missing changelog"
run "$work/absent.md"
printf 'Release 9.9.9\n\n## Changes\n\nThis release includes various improvements and bug fixes.\n\nFor detailed information, see the commit history.\n' > "$work/expected"
cmp -s "$work/expected" "$work/out" || fail "wrong basic notes"

# Two, three and four byte characters on every line; shift the cut through them.
for pad in '' x xx xxx xxxx; do
  case_name="non-ASCII text at the cut (pad '$pad')"
  {
    printf '## [9.9.9]\n\n### Fixed\n- %s\n' "$pad"
    repeat 3000 'é µ → 図表 😀 é µ → 図表 😀 é µ → 図表 😀'
  } > "$work/utf8.md"
  run "$work/utf8.md"
  check_shortened "$work/utf8.md"
  iconv -f UTF-8 -t UTF-8 "$work/out" > /dev/null 2>&1 || fail "not valid UTF-8"
done

# The caller's locale must not change the result.
case_name="locales"
for changelog in "$work/long.md" "$work/utf8.md"; do
  LC_ALL=C bash "$script" 9.9.9 "$changelog" "$url" > "$work/c" 2> /dev/null || fail "failed under C"
  LC_ALL=C.UTF-8 bash "$script" 9.9.9 "$changelog" "$url" > "$work/u" 2> /dev/null || fail "failed under C.UTF-8"
  cmp -s "$work/c" "$work/u" || fail "C and C.UTF-8 differ"
done

if [ "$failures" -ne 0 ]; then
  echo "$failures failure(s)"
  exit 1
fi
echo "release notes: all tests passed"
