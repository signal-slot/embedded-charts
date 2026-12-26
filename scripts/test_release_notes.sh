#!/usr/bin/env bash
# Tests scripts/release_notes.sh. Needs no network.
#
# Usage: bash scripts/test_release_notes.sh

# The single-quoted backticks are Markdown fences, not commands.
# shellcheck disable=SC2016

set -euo pipefail

# The caller's locale must not reach the tools run here: bash warns about one
# that is not installed, and that lands in the messages the tests compare. The
# last case sets other locales for the script itself.
export LC_ALL=C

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
  sed '$d' "$work/out" | sed '$d' | { LC_ALL=C grep -vxFf "$1" || true; } > "$work/partial"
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

# real_section FILE: the notes of a section taken from docs/CHANGELOG.md, copied
# if it fits and shortened if not.
real_section() {
  # First the text as it is, which the release job will be given. $work/full is
  # the whole section with its links rewritten, whose size is what the script
  # goes by.
  sed 's/^MAX_BYTES=.*/MAX_BYTES=999999999/' "$script" > "$work/unlimited.sh"
  bash "$work/unlimited.sh" 9.9.9 "$1" "$url" > "$work/full" 2> "$work/err" ||
    fail "the script failed without a limit: $(cat "$work/err")"
  run "$1"
  [ "$(size "$work/out")" -le "$limit" ] || fail "$(size "$work/out") bytes is over the limit"
  if [ "$(size "$work/full")" -le 124000 ]; then
    echo "$case_name: $(size "$work/full") bytes, not shortened"
    cmp -s "$work/full" "$work/out" || fail "a section that fits was not copied whole"
    [ ! -s "$work/err" ] || fail "unexpected message: $(cat "$work/err")"
  else
    echo "$case_name: $(size "$work/full") bytes, shortened to $(size "$work/out")"
    check_shortened "$work/full"
  fi
  # Relative links come out longer; take the added start off again to compare
  # with the changelog. The closing sentence of shortened notes has its own
  # link, which stays.
  sed -e "/^These release notes were shortened /!s|](${url%CHANGELOG.md}|](|g" \
    -e "/^These release notes were shortened /!s|](${url%docs/CHANGELOG.md}|](../|g" \
    "$work/out" > "$work/short_links"
  mv "$work/short_links" "$work/out"
  if [ "$(size "$work/full")" -le 124000 ]; then
    same_as_old "$1"
  else
    check_shortened "$1"
  fi
  # Undoing the rewriting cannot tell a link the changelog writes in full from a
  # rewritten one, so the lines are also compared, with nothing undone, on a copy
  # in which a space keeps every link from being one.
  sed -e 's/](/] (/g' -e 's/]:/] :/g' "$1" > "$work/plain.md"
  run "$work/plain.md"
  old_step "$work/plain.md" > "$work/old"
  if [ "$(size "$work/old")" -le 124000 ]; then
    same_as_old "$work/plain.md"
  else
    check_shortened "$work/plain.md"
  fi
}
real_section "$work/current.md"

# The same section grown over the limit, however long it is today.
case_name="newest section, lengthened"
{
  cat "$work/current.md"
  repeat 1800 "$filler"
} > "$work/lengthened.md"
real_section "$work/lengthened.md"
[ "$(size "$work/full")" -gt 124000 ] || fail "not over the limit"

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

# A line that starts with "##" inside a code block or comment is text.
case_name="F1: heading inside a code block"
printf '## [9.9.9]\n- Before.\n```\n## 2 is not a heading\n```\n- After.\n' > "$work/f1.md"
run "$work/f1.md"
cmp -s "$work/f1.md" "$work/out" || fail "not the whole section"

case_name="F1: version heading inside a code block"
printf '## [9.9.10]\n```\n## [9.9.9]\n```\n- Other.\n## [9.9.9]\n- Mine.\n' > "$work/f1b.md"
run "$work/f1b.md"
[ "$(cat "$work/out")" = "$(printf '## [9.9.9]\n- Mine.')" ] || fail "started in the wrong place"

# before_the_link FILE FORMAT: the shortened notes are exactly the lines of
# FORMAT, a blank line and the final sentence.
before_the_link() {
  run "$1"
  check_shortened "$1"
  # shellcheck disable=SC2059 # the format is the expected text
  printf "$2\n" > "$work/expected"
  sed '$d' "$work/out" | sed '$d' | cmp -s "$work/expected" - ||
    fail "wrong lines before the final sentence: $(head -n 8 "$work/out" | cut -c 1-60 | tr '\n' '|')"
}

# The cut falls inside a block, which must not swallow the link.
# block_at_the_cut NAME OPENING CLOSING
block_at_the_cut() {
  case_name=$1
  {
    printf '## [9.9.9]\n- A.\n%s\n' "$2"
    repeat 2000 "$filler"
    printf '%s\n' "$3"
  } > "$work/block.md"
  before_the_link "$work/block.md" '## [9.9.9]\n- A.'
}
block_at_the_cut "F2: tilde fence at the cut" '~~~' '~~~'
block_at_the_cut "F2: four backticks at the cut" $'````md\n```' '````'
block_at_the_cut "F2: comment at the cut" '<!--' '-->'

case_name="F3: code block in a list item"
{
  printf '## [9.9.9]\n- ```\n  x\n  ```\n```\n'
  repeat 2000 "$filler"
  printf '```\n'
} > "$work/f3.md"
before_the_link "$work/f3.md" '## [9.9.9]\n- ```\n  x\n  ```'

# breaking_stays_together NAME LINE...: the lines belong to the breaking changes.
breaking_stays_together() {
  case_name=$1
  shift
  {
    printf '## [9.9.9]\n### Added\n- A.\n### Breaking changes\n'
    printf '%s\n' "$@"
    printf '### Fixed\n'
    repeat 2000 "$filler"
  } > "$work/f4.md"
  run "$work/f4.md"
  check_shortened "$work/f4.md"
  printf '%s\n' '## [9.9.9]' '### Breaking changes' "$@" '### Added' > "$work/expected"
  head -n "$(wc -l < "$work/expected")" "$work/out" | cmp -s "$work/expected" - ||
    fail "wrong start: $(head -n 8 "$work/out" | cut -c 1-60 | tr '\n' '|')"
}
breaking_stays_together "F4: heading in a code block in the breaking changes" '```' '## note' '```' '- B2.'
breaking_stays_together "F4: ## without a space in the breaking changes" '- B1' '##[warning] text' '- B2'

# starts_with FORMAT: the notes start with the lines of FORMAT.
starts_with() {
  # shellcheck disable=SC2059 # the format is the expected text
  printf "$1\n" > "$work/expected"
  head -n "$(wc -l < "$work/expected")" "$work/out" | cmp -s "$work/expected" - ||
    fail "wrong start: $(head -n 8 "$work/out" | cut -c 1-60 | tr '\n' '|')"
}

# Text before the first subsection is never put under the breaking changes.
# highlights NAME FORMAT: FORMAT is that text.
highlights() {
  case_name=$1
  {
    # shellcheck disable=SC2059 # the format is the text
    printf "## [9.9.9]\n\n$2\n\n### Breaking changes\n- B.\n\n### Added\n"
    repeat 2000 "$filler"
  } > "$work/f5.md"
  run "$work/f5.md"
  check_shortened "$work/f5.md"
  starts_with "## [9.9.9]\n\n$2\n\n### Breaking changes\n- B."
}
highlights "F5: text before the first subsection" 'Intro.'
highlights "F5: smaller heading in that text" 'Intro.\n#### Note\nMore.'
highlights "F5: heading in a code block in that text" '```\n### not a heading\n```\nMore.'

# A block that is never closed hides only what is printed after it.
case_name="unclosed code block before the breaking changes"
{
  printf '## [9.9.9]\n### Added\n```\n'
  repeat 2000 "$filler"
  printf '### Breaking changes\n- B.\n'
} > "$work/unclosed.md"
before_the_link "$work/unclosed.md" '## [9.9.9]\n### Breaking changes\n- B.'

# Relative links are written for docs/; GitHub reads them from the repository
# root, so they have to be made absolute. In the expected texts @D/ stands for
# docs/ at the tag and @R/ for the root of the repository at the tag.
docs=${url%CHANGELOG.md}
repo=${docs%docs/}

# links NAME: the section on stdin, then the expected notes after a line "=====".
links() {
  case_name=$1
  cat > "$work/both"
  sed '/^=====$/,$d' "$work/both" > "$work/links.md"
  sed -e '1,/^=====$/d' -e "s|@D/|$docs|g" -e "s|@R/|$repo|g" "$work/both" > "$work/expected"
  run "$work/links.md"
  cmp -s "$work/expected" "$work/out" ||
    fail "$(diff "$work/expected" "$work/out" | head -n 20 || true)"
}

links "links: files, anchors and parent directories" <<'END'
## [9.9.9]
- A [file](POLICY.md), an [anchor](MIGRATION.md#7-behaviour-changes) and the [README](../README.md).
- [Here](./POLICY.md "A title"), [there](<MIGRATION.md>), [up](../examples/) and [root](/LICENSE-MIT).
- [`code` in the text](POLICY.md) and a [wrapped
  link](
  MIGRATION.md).
| [table](POLICY.md) | ` |
> Quoted [link](POLICY.md).
![image](assets/a.png)
=====
## [9.9.9]
- A [file](@D/POLICY.md), an [anchor](@D/MIGRATION.md#7-behaviour-changes) and the [README](@R/README.md).
- [Here](@D/POLICY.md "A title"), [there](<@D/MIGRATION.md>), [up](@R/examples/) and [root](@R/LICENSE-MIT).
- [`code` in the text](@D/POLICY.md) and a [wrapped
  link](
  @D/MIGRATION.md).
| [table](@D/POLICY.md) | ` |
> Quoted [link](@D/POLICY.md).
![image](@D/assets/a.png?raw=true)
END

links "links: reference definitions" <<'END'
## [9.9.9]
See [the policy][policy].

[policy]: POLICY.md
[guide]: <MIGRATION.md#x> "The guide"
   [readme]: ../README.md 'Read me'
[site]: https://example.com/a.md
[Note]: this is text, not a definition
=====
## [9.9.9]
See [the policy][policy].

[policy]: @D/POLICY.md
[guide]: <@D/MIGRATION.md#x> "The guide"
   [readme]: @R/README.md 'Read me'
[site]: https://example.com/a.md
[Note]: this is text, not a definition
END

# These stay as they are.
kept() {
  { cat; echo =====; } > "$work/kept"
  { sed '$d' "$work/kept"; echo =====; sed '$d' "$work/kept"; } | links "$1"
}
kept "links: absolute URLs, mail and anchors" <<'END'
## [9.9.9]
- [Web](https://example.com/a.md), [mail](mailto:a@example.com), [anchor](#added), [host](//example.com/x).
- [Outside the repository](../../elsewhere.md), \[not](POLICY.md) a link, nor is this](POLICY.md).
END
kept "links: code spans" <<'END'
## [9.9.9]
- `[span](POLICY.md)` and ``a ` [double](POLICY.md)``.
- A span `over two
  lines [here](POLICY.md)` too.
END
kept "links: fenced code blocks" <<'END'
## [9.9.9]
```md
[fenced](POLICY.md)

[reference]: POLICY.md
```
- ~~~
  [tilde](POLICY.md)
  ~~~
> ```
> [quoted](POLICY.md)
>
> [still quoted](POLICY.md)
> ```
````
```
[four](POLICY.md)
````
```
[never closed](POLICY.md)
END
kept "links: HTML comments" <<'END'
## [9.9.9]
<!-- [one line](POLICY.md) -->
<!--
[block](POLICY.md)

[reference]: POLICY.md
-->
Text <!-- [inline](POLICY.md)
still [inline](POLICY.md) --> text.
END

links "links: after code and comments" <<'END'
## [9.9.9]
- `code` [a](POLICY.md) <!-- comment --> [b](POLICY.md)
- A stray ` backtick.
- [c](POLICY.md) and another ` one.

```
code
```
> ```
> never closed, but the quotation ends
[d](POLICY.md)
=====
## [9.9.9]
- `code` [a](@D/POLICY.md) <!-- comment --> [b](@D/POLICY.md)
- A stray ` backtick.
- [c](@D/POLICY.md) and another ` one.

```
code
```
> ```
> never closed, but the quotation ends
[d](@D/POLICY.md)
END

# The longer links count towards the limit.
case_name="links push the section over the limit"
{
  printf '## [9.9.9]\n\n### Added\n'
  repeat 1500 'See [the policy](POLICY.md) for this change.'
} > "$work/grow.md"
[ "$(size "$work/grow.md")" -le 124000 ] || fail "over the limit before the links are rewritten"
run "$work/grow.md"
[ "$(size "$work/out")" -le 124000 ] || fail "$(size "$work/out") bytes is over the limit"
tail -n 1 "$work/out" | grep -qF "were shortened" || fail "not shortened"
grep -qF "[the policy](${docs}POLICY.md)" "$work/out" || fail "links not rewritten"
grep -qF '](POLICY.md)' "$work/out" && fail "left a relative link"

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
for changelog in "$work/long.md" "$work/utf8.md"; do
  LC_ALL=C bash "$script" 9.9.9 "$changelog" "$url" > "$work/c" 2> /dev/null || fail "failed under C"
  # ja_JP.UTF-8 is usually not installed; "" sets no locale variable at all.
  for locale in LC_ALL=C.UTF-8 LC_ALL=ja_JP.UTF-8 LC_CTYPE=C.UTF-8 LANG=C.UTF-8 ''; do
    case_name="locale '$locale'"
    env -u LC_ALL -u LC_CTYPE -u LANG ${locale:+"$locale"} \
      bash "$script" 9.9.9 "$changelog" "$url" > "$work/other" 2> /dev/null || fail "the script failed"
    cmp -s "$work/c" "$work/other" || fail "differs from the result under C"
  done
done

if [ "$failures" -ne 0 ]; then
  echo "$failures failure(s)"
  exit 1
fi
echo "release notes: all tests passed"
