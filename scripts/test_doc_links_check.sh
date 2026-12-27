#!/usr/bin/env bash
# Tests scripts/doc_links_check.sh with small made-up documents. Needs no
# network.
#
# Usage: bash scripts/test_doc_links_check.sh

# The made-up documents hold backticks that must stay as they are.
# shellcheck disable=SC2016

set -euo pipefail

root=$(cd "$(dirname "$0")/.." && pwd)
script=$root/scripts/doc_links_check.sh

work=$(mktemp -d "${TMPDIR:-/tmp}/doc-links-test.XXXXXX")
trap 'rm -rf "$work"' EXIT
pkg=$work/pkg

failures=0
case_name=

fail() {
  echo "FAIL: $case_name: $1"
  failures=$((failures + 1))
}

# new_package NAME: an empty package with a packaged picture, a second
# document and a file that the package leaves out.
new_package() {
  case_name=$1
  rm -rf "$pkg"
  mkdir -p "$pkg/docs" "$pkg/img" "$pkg/internal"
  : > "$pkg/img/a.png"
  : > "$pkg/internal/notes.md"
  printf '# Guide\n\n## Set up\n' > "$pkg/docs/GUIDE.md"
  printf 'README.md\ndocs/GUIDE.md\ndocs/page.md\nimg/a.png\n' > "$work/files"
}

# page LINE...: the document under test, docs/page.md.
page() { printf '%s\n' "$@" > "$pkg/docs/page.md"; }

# expect FAULT...: run the check; it must report exactly these lines.
expect() {
  local status=0 want=0
  [ -f "$pkg/README.md" ] || : > "$pkg/README.md"
  [ -f "$pkg/docs/page.md" ] || : > "$pkg/docs/page.md"
  bash "$script" "$pkg" "$work/files" > "$work/out" 2> "$work/err" || status=$?
  [ $# -eq 0 ] || want=1
  [ "$status" -eq "$want" ] || fail "exit $status, not $want: $(cat "$work/err")"
  : > "$work/expected"
  [ $# -eq 0 ] || printf '%s\n' "$@" > "$work/expected"
  diff "$work/expected" "$work/out" > "$work/diff" || fail "wrong faults:
$(cat "$work/diff")"
}

outside='target is not in the package'
missing='target does not exist'
docsrs='relative link, which does not work on docs.rs'

new_package "good links"
page '# Page' '' \
  '[guide](GUIDE.md) [heading](GUIDE.md#set-up) [self](#page) [dir](../img)' \
  '[up](../docs/./GUIDE.md "a title") [angle](<GUIDE.md>) [query](../img/a.png?raw=true)' \
  '[web](https://example.invalid/x.md) [mail](mailto:a@example.invalid) [host](//example.invalid/x)' \
  '[![badge](https://example.invalid/b.svg)](GUIDE.md)' \
  '[split over' 'two lines](GUIDE.md)' \
  '[ref]: GUIDE.md#guide'
expect

new_package "missing file"
page 'text' '[gone](nowhere.md) and [two](GUIDE.md) [three](gone(1).md)' '' '[ref]: <no file.md>'
expect "docs/page.md:2: nowhere.md: $missing" \
  "docs/page.md:2: gone(1).md: $missing" \
  "docs/page.md:4: no file.md: $missing"

new_package "file outside the package"
page '[notes](../internal/notes.md)' '[above](../../elsewhere.md)'
expect "docs/page.md:1: ../internal/notes.md: $outside" \
  "docs/page.md:2: ../../elsewhere.md: target is outside the package"

new_package "missing heading"
page '# Page' '[a](GUIDE.md#no-such) [b](#gone)' '[c](GUIDE.md#Set-up)'
expect "docs/page.md:2: GUIDE.md#no-such: no such heading in docs/GUIDE.md" \
  "docs/page.md:2: #gone: no such heading in docs/page.md" \
  "docs/page.md:3: GUIDE.md#Set-up: no such heading in docs/GUIDE.md"

new_package "heading anchors"
page '# 📄 License' '## 🛡️ Safety' '## The `no_std` <b>mode</b>, really? ##' \
  '## _Emphasis_ and **bold** snake_case' '## [Linked](GUIDE.md) heading' \
  '## Twice' '## Twice' 'Underlined' '----------' '## Größe 1.0 → 2.0' \
  '<a name="named"></a>' '' \
  '[1](#-license) [2](#️-safety) [3](#the-no_std-mode-really) [4](#emphasis-and-bold-snake_case)' \
  '[5](#linked-heading) [6](#twice) [7](#twice-1) [8](#underlined) [9](#gr%C3%B6%C3%9Fe-10--20)' \
  '[10](#named)' '[11](#license)'
expect "docs/page.md:16: #license: no such heading in docs/page.md"

new_package "link in a code block"
page '```markdown' '[a](gone-1.md)' '```' '' \
  '~~~~' '~~~' '[b](gone-2.md)' '~~~~' '' \
  '    [c](gone-3.md)' '    [c](gone-3b.md)' '' \
  '- item' '' '  ```' '  [d](gone-4.md)' '  ```' '' \
  '> ```' '> [e](gone-5.md)' '> ```' '' \
  'Inline `[f](gone-6.md)` and ``a ` [g](gone-7.md)``, over `two' 'lines [h](gone-8.md)`.' \
  '<!-- [i](gone-9.md) -->' '<!--' '```' '[j](gone-10.md)' '-->' \
  '\[k](gone-11.md) and a lone ` backtick' '' \
  '[after](gone-12.md)' '' \
  '- item' '' '    [in the item](gone-13.md)'
expect "docs/page.md:32: gone-12.md: $missing" \
  "docs/page.md:36: gone-13.md: $missing"

new_package "images and HTML"
page '![here](../img/a.png) ![gone](../img/b.png)' '' \
  '<p align="center">' '  <img' '    src="../img/c.png" alt="c"/>' \
  '  <a href="../img/a.png"><img src="../img/a.png"></a>' '</p>' \
  '[![badge](../img/d.png)](../img/e.png)'
expect "docs/page.md:1: ../img/b.png: $missing" \
  "docs/page.md:5: ../img/c.png: $missing" \
  "docs/page.md:8: ../img/d.png: $missing" \
  "docs/page.md:8: ../img/e.png: $missing"

new_package "relative links in README.md"
printf '%s\n' '# Top' '[guide](docs/GUIDE.md) [top](#top)' \
  '<img src="img/a.png">' '[web](https://example.invalid/) [gone](gone.md)' > "$pkg/README.md"
expect "README.md:2: docs/GUIDE.md: $docsrs" \
  "README.md:2: #top: $docsrs" \
  "README.md:3: img/a.png: $docsrs" \
  "README.md:4: gone.md: $missing"

# Without a file list the script asks cargo.
case_name="cargo package --list"
rm -rf "$pkg"
mkdir -p "$pkg/src" "$pkg/internal"
: > "$pkg/src/lib.rs"
: > "$pkg/internal/notes.md"
printf '[package]\nname = "made-up"\nversion = "0.0.0"\nedition = "2021"\nexclude = ["internal/"]\n\n[workspace]\n' > "$pkg/Cargo.toml"
printf '[lib](https://example.invalid/)\n' > "$pkg/README.md"
printf '[notes](internal/notes.md) [lib](src/lib.rs)\n' > "$pkg/GUIDE.md"
status=0
bash "$script" "$pkg" > "$work/out" 2> "$work/err" || status=$?
[ "$status" -eq 1 ] || fail "exit $status, not 1: $(cat "$work/err")"
[ "$(cat "$work/out")" = "GUIDE.md:1: internal/notes.md: $outside" ] || fail "wrong faults: $(cat "$work/out")"

case_name="check cannot run"
status=0
bash "$script" "$work/absent" > /dev/null 2>&1 || status=$?
[ "$status" -eq 2 ] || fail "exit $status, not 2"

if [ "$failures" -ne 0 ]; then
  echo "$failures failure(s)"
  exit 1
fi
echo "doc links check: all tests passed"
