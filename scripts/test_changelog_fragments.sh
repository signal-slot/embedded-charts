#!/usr/bin/env bash
# Tests for scripts/changelog_fragments.sh, on temporary copies only.
#
# Usage: scripts/test_changelog_fragments.sh
#
# Each case builds a small repository below ${TMPDIR:-/tmp}, which is removed
# on exit. The cases that read fragments run once with each of gawk, mawk and
# busybox awk that is installed. At the end, each check of the script is
# disabled in a copy of it, and the matching case must fail against that copy.
# An edit that no longer matches the script fails the test: update it with the
# script. Exits 1 if a case fails.
#
# Needs bash 3.2 or later; the script under test runs with the same bash. An
# older bash for the version check of the script is taken from OLD_BASH, else
# from $CONNECTED_DEPS_DIR/portability-bin/bash-3.0 if it is there.
#
# The case functions are called by name, through "case_is" and "detects".
# The single-quoted texts of "detects" are lines of the script, not expansions.
# shellcheck disable=SC2016,SC2317,SC2329

# Only syntax that an old bash can parse, down to this check.
if [ -z "${BASH_VERSINFO:-}" ] || [ "${BASH_VERSINFO[0]}" -lt 3 ] ||
    { [ "${BASH_VERSINFO[0]}" -eq 3 ] && [ "${BASH_VERSINFO[1]}" -lt 2 ]; }; then
    echo "error: $0 needs bash 3.2 or later, this is bash ${BASH_VERSION:-unknown}" >&2
    exit 1
fi
set -euo pipefail
# A locale of the caller that is not installed would add warnings to stderr.
export LC_ALL=C

here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
original="$here/changelog_fragments.sh"
tool="$original"
tmp="$(mktemp -d "${TMPDIR:-/tmp}/changelog-fragments-test.XXXXXX")"
tmp="$(cd "$tmp" && pwd)"
finished=0
# An old bash can leave with status 0 after an error such as an unset variable.
cleanup() {
    local status=$?
    rm -rf "$tmp"
    if [ "$finished" -eq 0 ] && [ "$status" -eq 0 ]; then
        echo "error: the test stopped before its end" >&2
        status=1
    fi
    exit "$status"
}
trap cleanup EXIT
work="$tmp/case" # emptied before every case
repo="$work/repo"
awk_dir=""       # holds the "awk" link of the awk under test
env_run=()       # extra environment of the next runs
fails=0
bad=""           # what went wrong in the current case

real_mv="$(command -v mv)"
real_rm="$(command -v rm)"
real_cp="$(command -v cp)"

# --- Framework ---------------------------------------------------------------
attempt() { # FUNCTION [ARG...]: run a case in an empty directory; sets bad
    rm -rf "$work"
    mkdir "$work"
    bad=""
    rc=0
    env_run=()
    "$@"
}

case_is() { # NAME FUNCTION [ARG...]
    local name="$1"
    shift
    attempt "$@"
    if [ -z "$bad" ]; then
        echo "ok   $name"
    else
        echo "FAIL $name"
        printf '%s' "$bad" | sed 's/^/     /'
        fails=$((fails + 1))
    fi
}

wrong() { bad+="$1"$'\n'; }

run_tool() { # ARG...: sets rc; output in $work/out and $work/err
    rc=0
    env PATH="${awk_dir:+$awk_dir:}$PATH" ${env_run[@]+"${env_run[@]}"} \
        "$BASH" "$tool" "$@" > "$work/out" 2> "$work/err" || rc=$?
}

run() { run_tool --root "$repo" "$1"; } # COMMAND

want_rc() { # STATUS
    [ "$rc" -eq "$1" ] || wrong "exit $rc, not $1; stderr: $(cat "$work/err")"
}

same() { # LABEL WANT GOT: two files or directories have the same bytes
    local out
    out="$(diff -r "$2" "$3" 2>&1)" || wrong "$1 differs:"$'\n'"$out"
}

# stderr has exactly one line for each argument, and each line starts with it.
want_err() { # PREFIX...
    local lines i=0 prefix line
    lines=()
    while IFS= read -r line || [ -n "$line" ]; do
        lines[${#lines[@]}]="$line"
    done < "$work/err"
    if [ "${#lines[@]}" -ne "$#" ]; then
        wrong "want $# line(s) on stderr, got: $(cat "$work/err")"
        return
    fi
    for prefix in ${1+"$@"}; do # bash 4.0: an empty "$@" is unset
        [[ ${lines[i]} == "$prefix"* ]] || wrong "want '$prefix...', got '${lines[i]}'"
        i=$((i + 1))
    done
}

snapshot() {
    rm -rf "$work/before-run"
    cp -Rp "$repo" "$work/before-run"
}
unchanged() { same "${1:-the repository}" "$work/before-run" "$repo"; }

# The [Unreleased] section of a changelog, up to the next release.
section_of() { sed -n '/^## \[Unreleased\]/,/^## \[0/p' "$1" | sed '$d'; }

# Every line of OLD is in NEW, in the same order. The output formats of diff
# differ, so this does not use diff.
only_adds() { # OLD NEW
    awk 'FILENAME == ARGV[1] { old[++n] = $0; next }
         i < n && $0 "" == old[i + 1] "" { i++ }
         END { exit !(i == n) }' "$1" "$2" || wrong "existing lines were changed or removed"
}

# --- Fixtures ----------------------------------------------------------------
new_repo() { # a repository with a changelog and no fragments
    mkdir -p "$repo/docs/changelog.d"
    echo "# Guide" > "$repo/docs/changelog.d/README.md"
    cat > "$repo/docs/CHANGELOG.md" <<'EOF'
# Changelog

## [Unreleased]

### A free-form heading
- **Old free entry.** Text.

### Another free-form heading

Free text, with trailing spaces.
- **Old `code ** span` entry.** Text.

### Added
- **Old added entry.** Text.

### Documentation
- Old documentation entry.

## [0.1.0] - 2025-01-01

### Fixed
- **Old release.** Text.
EOF
}

fragment() { # NAME TEXT: TEXT is a printf format without arguments
    # shellcheck disable=SC2059
    printf "$2" > "$repo/docs/changelog.d/$1"
}

valid_fragment() { fragment "${1:-good.md}" '### Added\n- **Good.** Text.\n'; }

# The repository after assemble: the changelog is $work/want, and only it and
# the guide are left.
assemble_gives_want() {
    local left
    run assemble
    want_rc 0
    same "the changelog" "$work/want" "$repo/docs/CHANGELOG.md"
    left="$(cd "$repo/docs" && find . ! -type d | LC_ALL=C sort | tr '\n' ' ')"
    [ "$left" = "./CHANGELOG.md ./changelog.d/README.md " ] || wrong "files left: $left"
}

# check and preview change nothing, preview equals [Unreleased] after assemble,
# assemble gives $work/want, and a second assemble changes nothing.
gathers() {
    snapshot
    run check
    want_rc 0
    unchanged "after check"
    run preview
    want_rc 0
    unchanged "after preview"
    cp "$work/out" "$work/preview"
    assemble_gives_want
    section_of "$repo/docs/CHANGELOG.md" > "$work/section"
    same "preview and the assembled section" "$work/section" "$work/preview"
    only_adds "$work/before-run/docs/CHANGELOG.md" "$repo/docs/CHANGELOG.md"
    snapshot
    run assemble
    want_rc 0
    unchanged "after a second assemble"
}

# --- Gathering ---------------------------------------------------------------
case_existing_and_missing_section() {
    new_repo
    fragment b-change.md '### Fixed\n- **Fix B.** Text.\n\n  Second paragraph.\n\n### Added\n- **Entry B.** Text.\n'
    fragment a-change.md '### Added\n- **Entry A.** Text.\n'
    cat > "$work/want" <<'EOF'
# Changelog

## [Unreleased]

### A free-form heading
- **Old free entry.** Text.

### Another free-form heading

Free text, with trailing spaces.
- **Old `code ** span` entry.** Text.

### Added
- **Old added entry.** Text.
- **Entry A.** Text.
- **Entry B.** Text.

### Fixed
- **Fix B.** Text.

  Second paragraph.

### Documentation
- Old documentation entry.

## [0.1.0] - 2025-01-01

### Fixed
- **Old release.** Text.
EOF
    gathers
}

case_section_order() { # every section, written in reverse order
    local s
    new_repo
    for s in Security Documentation Performance Fixed Changed Added "Breaking changes"; do
        printf '### %s\n- **New in %s.** Text.\n\n' "$s" "$s"
    done > "$repo/docs/changelog.d/all.md"
    cat > "$work/want" <<'EOF'
# Changelog

## [Unreleased]

### A free-form heading
- **Old free entry.** Text.

### Another free-form heading

Free text, with trailing spaces.
- **Old `code ** span` entry.** Text.

### Breaking changes
- **New in Breaking changes.** Text.

### Added
- **Old added entry.** Text.
- **New in Added.** Text.

### Changed
- **New in Changed.** Text.

### Fixed
- **New in Fixed.** Text.

### Performance
- **New in Performance.** Text.

### Documentation
- Old documentation entry.
- **New in Documentation.** Text.

### Security
- **New in Security.** Text.

## [0.1.0] - 2025-01-01

### Fixed
- **Old release.** Text.
EOF
    gathers
}

case_only_free_headings() {
    new_repo
    printf '## [Unreleased]\n\n### Free\n- **Old.** Text.\n\n## [0.1.0]\n' > "$repo/docs/CHANGELOG.md"
    fragment a.md '### Fixed\n- **Fix.** Text.\n'
    fragment b.md '### Added\n- **New.** Text.\n'
    printf '## [Unreleased]\n\n### Free\n- **Old.** Text.\n\n### Added\n- **New.** Text.\n\n### Fixed\n- **Fix.** Text.\n\n## [0.1.0]\n' > "$work/want"
    gathers
}

case_empty_unreleased() {
    new_repo
    printf '## [Unreleased]\n## [0.1.0]\n' > "$repo/docs/CHANGELOG.md"
    valid_fragment
    printf '## [Unreleased]\n\n### Added\n- **Good.** Text.\n\n## [0.1.0]\n' > "$work/want"
    gathers
}

case_no_final_newline() {
    new_repo
    printf '## [Unreleased]\n\n### Added\n- **Old.** Text.' > "$repo/docs/CHANGELOG.md"
    fragment a.md '### Added\n- **New.** Text.'
    printf '## [Unreleased]\n\n### Added\n- **Old.** Text.\n- **New.** Text.\n' > "$work/want"
    run assemble
    want_rc 0
    same "the changelog" "$work/want" "$repo/docs/CHANGELOG.md"
}

# Code blocks with '- ' and '#' lines, links, nested bullets, indented
# paragraphs, non-ASCII text, tabs, trailing spaces, '%' and backslashes.
case_entry_bytes() {
    new_repo
    cat > "$work/entries" <<'EOF'
- **Code blocks.** Text with a [link](../README.md), <https://example.com/a_(b)?c=1&d=2> and `a \n b` 100 % %s.

  ```bash
- not an entry
### Added
# not a heading
## [0.2.0]

  ```
  ~~~~
  ```
  - not an entry either
### Nothing
  ~~~~
  - Nested bullet \
    - nested deeper, with trailing spaces
  	a tab-indented line

  An indented paragraph after a blank line.
- **Non-ASCII: Ünïcödé, 日本語, → ✓ 🎉.** Größe “quoted” — done.
- ```
  - in a block opened on the entry line
# still in it
  ```
EOF
    {
        echo "### Changed"
        cat "$work/entries"
        printf '\n\n' # blank lines after the last entry are dropped
    } > "$repo/docs/changelog.d/bytes.md"
    {
        sed -n '1,/^- \*\*Old added entry/p' "$repo/docs/CHANGELOG.md"
        printf '\n### Changed\n'
        cat "$work/entries"
        sed -n '/^- \*\*Old added entry/,$p' "$repo/docs/CHANGELOG.md" | sed 1d
    } > "$work/want"
    snapshot
    run preview
    want_rc 0
    cp "$work/out" "$work/preview"
    assemble_gives_want
    # section_of would stop at the "## [0." line inside the code block.
    sed -n '/^## \[Unreleased\]/,/^## \[0\.1\.0\]/p' "$repo/docs/CHANGELOG.md" |
        sed '$d' > "$work/section"
    same "preview and the assembled section" "$work/section" "$work/preview"
}

case_no_fragments() {
    local command
    new_repo
    snapshot
    for command in check preview assemble; do
        run "$command"
        want_rc 0
        want_err
        unchanged "after $command"
        if [ "$command" = preview ]; then
            section_of "$repo/docs/CHANGELOG.md" > "$work/section"
            same "the preview" "$work/section" "$work/out"
        fi
    done
}

# Comments without headings, and "<!--" that opens none, do not matter.
case_comments() {
    new_repo
    cat > "$repo/docs/CHANGELOG.md" <<'EOF'
<!--
## [Unreleased]
-->
## [Unreleased]

<!-- One line. --> <!-->
- Text with `<!--` and ``a ` <!-- b`` in code spans.
```html
<!--
```
<!--
- **Good.** Commented out.
```
-->

### Added
- **Old.** Text.
<!-- A note
over two lines. -->
EOF
    valid_fragment
    cp "$repo/docs/CHANGELOG.md" "$work/want"
    printf -- '- **Good.** Text.\n' >> "$work/want"
    run assemble
    want_rc 0
    same "the changelog" "$work/want" "$repo/docs/CHANGELOG.md"
}

# An entry that differs from a released one, also one that is only its
# beginning, is new.
case_not_released() {
    new_repo
    printf '## [Unreleased]\n\n## [0.1.0]\n- **Long.** Text.\n\n  More.\n- **Short.** Text.\n' \
        > "$repo/docs/CHANGELOG.md"
    fragment a.md '### Fixed\n- **Long.** Text.\n- **Short.** Text.\n\n  More.\n'
    run check
    want_rc 0
    want_err
}

# A title of a release, not of [Unreleased], may be used again.
case_released_title() {
    new_repo
    fragment a.md '### Fixed\n- **Old release.** Again.\n'
    snapshot
    run check
    want_rc 0
    want_err
    unchanged
}

# --- Faults ------------------------------------------------------------------
# Every command reports the fault, exits with 1 and changes nothing.
rejects() { # PREFIX...: the lines on stderr
    local command
    snapshot
    for command in check preview assemble; do
        run "$command"
        want_rc 1
        if [ "$command" = assemble ]; then
            # Said after the faults when assemble had started its work.
            sed -i '/^error: nothing was gathered; /d' "$work/err"
        fi
        want_err "$@"
        [ ! -s "$work/out" ] || wrong "$command wrote to stdout: $(cat "$work/out")"
        unchanged "after $command"
    done
}

# One fragment bad.md with TEXT, beside a valid one.
bad_fragment() { # TEXT PREFIX...
    new_repo
    valid_fragment
    fragment bad.md "$1"
    shift
    rejects "$@"
}

case_unknown_section() {
    bad_fragment '### Added\n- **One.** Text.\n\n### Improved\n- **Two.** Text.\n' \
        'docs/changelog.d/bad.md:4: unknown section'
}
case_wrong_heading_level() {
    bad_fragment '## Added\n- **One.** Text.\n' 'docs/changelog.d/bad.md:1: unknown section'
}
case_empty_entry() {
    bad_fragment '### Added\n- **One.** Text.\n- \n' 'docs/changelog.d/bad.md:3: empty entry'
}
case_section_without_entries() {
    bad_fragment '### Added\n- **One.** Text.\n\n### Fixed\n\n' \
        'docs/changelog.d/bad.md:4: section without entries'
}
case_empty_file() { bad_fragment '' 'docs/changelog.d/bad.md:1: empty file'; }
case_blank_file() { bad_fragment '\n  \n' 'docs/changelog.d/bad.md:1: empty file'; }
case_entry_outside_section() {
    bad_fragment '\n- **One.** Text.\n' 'docs/changelog.d/bad.md:2: entry outside a section'
}
case_text_outside_section() {
    bad_fragment 'Some text.\n### Added\n- **One.** Text.\n' \
        'docs/changelog.d/bad.md:1: text outside a section'
}
case_text_before_entry() {
    bad_fragment '### Added\nSome text.\n- **One.** Text.\n' \
        'docs/changelog.d/bad.md:2: text before the first entry'
}
case_crlf() {
    bad_fragment '### Added\r\n- **One.** Text.\r\n' \
        'docs/changelog.d/bad.md:1: line ends with CR LF'
}
case_unclosed_code() {
    bad_fragment '### Added\n- **One.** Text.\n  ```\n  code\n' \
        'docs/changelog.d/bad.md:3: unclosed code block'
}
case_title_in_unreleased() {
    bad_fragment '### Fixed\n- **Old added entry.** Other text.\n' \
        "docs/changelog.d/bad.md:2: title already present in [Unreleased] (docs/CHANGELOG.md:14): Old added entry; to correct that entry, see 'Correct an entry' in docs/changelog.d/README.md"
}
case_title_with_prefix() {
    bad_fragment '### Fixed\n- perf: **Old free entry** again.\n' \
        'docs/changelog.d/bad.md:2: title already present in [Unreleased]'
}
case_title_punctuation() {
    bad_fragment '### Fixed\n- **Old   added entry:** again.\n' \
        'docs/changelog.d/bad.md:2: title already present in [Unreleased]'
}
case_title_prefix_in_bold() {
    bad_fragment '### Fixed\n- **fix: Old added entry.** again.\n' \
        'docs/changelog.d/bad.md:2: title already present in [Unreleased]'
}
case_title_prefix_in_changelog() {
    new_repo
    printf '## [Unreleased]\n- **fix(pie)!: Foo bar.** Text.\n' > "$repo/docs/CHANGELOG.md"
    fragment bad.md '### Fixed\n- **Foo bar.** Again.\n'
    rejects 'docs/changelog.d/bad.md:2: title already present in [Unreleased] (docs/CHANGELOG.md:2)'
}
# The fragment was gathered, and then its entry was released.
case_released_entry() {
    new_repo
    fragment a.md '### Fixed\n- **Gathered.** Text.\n\n  ```\n## code\n  ```\n'
    cp "$repo/docs/changelog.d/a.md" "$work/a.md"
    run assemble
    want_rc 0
    sed -i 's/^## \[Unreleased\]$/&\n\n## [0.2.0] - 2026-01-01/' "$repo/docs/CHANGELOG.md"
    cp "$work/a.md" "$repo/docs/changelog.d/a.md"
    rejects "docs/changelog.d/a.md:2: entry already released in [0.2.0] - 2026-01-01 (docs/CHANGELOG.md:"
}
case_released_last_entry() { # in an older release, at the end of the file
    bad_fragment '### Fixed\n- **Old release.** Text.\n\n' \
        'docs/changelog.d/bad.md:2: entry already released in [0.1.0] - 2025-01-01 (docs/CHANGELOG.md:22); remove it from the fragment'
}

# A changelog with TEXT, and one valid fragment.
bad_changelog() { # TEXT PREFIX...
    new_repo
    valid_fragment
    # shellcheck disable=SC2059
    printf "$1" > "$repo/docs/CHANGELOG.md"
    shift
    rejects "$@"
}
case_heading_in_comment() {
    bad_changelog '## [Unreleased]\n\n<!--\n## hidden\n-->\n\n### Added\n- Old.\n' \
        'docs/CHANGELOG.md:4: heading inside an HTML comment in [Unreleased]'
}
case_section_in_comment() {
    bad_changelog '## [Unreleased]\n- Old. <!-- `a`\n### Added\n-->\n' \
        'docs/CHANGELOG.md:3: heading inside an HTML comment in [Unreleased]'
}
case_unclosed_comment() {
    bad_changelog '## [Unreleased]\n\n<!-- a --> <!--\ntext\n' \
        'docs/CHANGELOG.md:3: unclosed HTML comment in [Unreleased]'
}
case_crlf_changelog() {
    bad_changelog '## [Unreleased]\r\n\r\n### Added\r\n- Old.\r\n' \
        'docs/CHANGELOG.md:1: line ends with CR LF; use LF'
}
case_byte_order_mark() {
    bad_fragment '\357\273\277### Added\n- **One.** Text.\n' \
        'docs/changelog.d/bad.md:1: starts with a UTF-8 byte order mark'
}
case_symlinked_changelog() {
    new_repo
    valid_fragment
    mv "$repo/docs/CHANGELOG.md" "$repo/CHANGELOG.md"
    ln -s ../CHANGELOG.md "$repo/docs/CHANGELOG.md"
    rejects 'docs/CHANGELOG.md:1: is a symbolic link'
    [ -L "$repo/docs/CHANGELOG.md" ] || wrong "the link was replaced"
}

case_title_in_two_fragments() {
    new_repo
    fragment a.md '### Added\n- **Twice.** Text.\n'
    fragment b.md '### Fixed\n- **Twice.** Other.\n'
    rejects 'docs/changelog.d/b.md:2: title already used by another fragment entry (docs/changelog.d/a.md:2)'
}
case_title_twice_in_one() {
    bad_fragment '### Added\n- **Twice.** Text.\n- **Twice.** Other.\n' \
        'docs/changelog.d/bad.md:3: title already used by another fragment entry (docs/changelog.d/bad.md:2)'
}
case_two_faults() {
    bad_fragment '### Added\n- \n\n### Nope\n' \
        'docs/changelog.d/bad.md:2: empty entry' 'docs/changelog.d/bad.md:4: unknown section'
}

bad_name() { # NAME: a file with valid text and that name, beside a valid one
    new_repo
    valid_fragment
    fragment "$1" '### Added\n- **Named.** Text.\n'
    rejects "docs/changelog.d/$1:1: wrong file name"
}
case_bad_name_alone() {
    new_repo
    fragment notes.txt 'notes\n'
    rejects 'docs/changelog.d/notes.txt:1: wrong file name'
}
case_symlink() {
    new_repo
    valid_fragment
    printf '### Added\n- **Linked.** Text.\n' > "$work/target.md"
    ln -s "$work/target.md" "$repo/docs/changelog.d/link.md"
    rejects 'docs/changelog.d/link.md:1: not a regular file'
}
case_subdirectory() {
    new_repo
    valid_fragment
    mkdir "$repo/docs/changelog.d/sub"
    rejects 'docs/changelog.d/sub:1: not a regular file'
}
case_unreadable() {
    new_repo
    valid_fragment
    valid_fragment locked.md
    chmod 000 "$repo/docs/changelog.d/locked.md"
    # No snapshot: the file cannot be copied.
    local command
    for command in check preview assemble; do
        run "$command"
        want_rc 1
        want_err 'docs/changelog.d/locked.md:1: cannot be read'
    done
    [ -f "$repo/docs/changelog.d/good.md" ] || wrong "a fragment was removed"
}
case_missing_changelog() {
    new_repo
    valid_fragment
    rm "$repo/docs/CHANGELOG.md"
    rejects 'docs/CHANGELOG.md:1: file is missing'
}
case_empty_changelog() {
    new_repo
    valid_fragment
    : > "$repo/docs/CHANGELOG.md"
    rejects 'docs/CHANGELOG.md:1: empty file'
}
case_no_unreleased() {
    new_repo
    valid_fragment
    printf '# Changelog\n\n## [0.1.0]\n' > "$repo/docs/CHANGELOG.md"
    rejects 'docs/CHANGELOG.md:1: no "## [Unreleased]" heading'
}
case_unclosed_code_in_changelog() {
    new_repo
    valid_fragment
    printf '## [Unreleased]\n\n```\ncode\n' > "$repo/docs/CHANGELOG.md"
    rejects 'docs/CHANGELOG.md:3: unclosed code block in [Unreleased]'
}

# --- Order and environment ---------------------------------------------------
# In byte order a-c < a1 < ab < b; most locales ignore the hyphen.
ordered_repo() { # NAME...: create the fragments in this order
    local name
    rm -rf "$repo"
    new_repo
    for name in "$@"; do
        fragment "$name.md" "### Fixed\n- **From $name.** Text.\n"
    done
}
# shellcheck disable=SC2120
want_order() {
    local got
    got="$(sed -n 's/^- \*\*From \(.*\)\.\*\* Text\.$/\1/p' "$repo/docs/CHANGELOG.md" | tr '\n' ' ')"
    [ "$got" = "a-c a1 ab b " ] || wrong "order: $got"
}
case_order() { # LOCALE
    local names
    for names in "a-c a1 ab b" "b ab a1 a-c" "ab a-c b a1"; do
        # shellcheck disable=SC2086
        ordered_repo $names
        env_run=(LC_ALL="$1")
        run assemble
        want_rc 0
        want_order
    done
}
case_globignore() {
    ordered_repo b ab a1 a-c
    # bash 5.2 takes GLOBIGNORE from BASH_ENV, not from the environment.
    echo "GLOBIGNORE='$repo/docs/changelog.d/a*'" > "$work/bash_env"
    env_run=(BASH_ENV="$work/bash_env" GLOBSORT=-name)
    run assemble
    want_rc 0
    want_order
}
case_cdpath() { # a relative --root must not be looked up in CDPATH
    new_repo
    valid_fragment
    mkdir -p "$work/elsewhere/repo"
    cd "$work"
    env_run=(CDPATH="$work/elsewhere:.")
    run_tool --root repo assemble
    cd "$tmp"
    want_rc 0
    grep -q '^- \*\*Good\.\*\*' "$repo/docs/CHANGELOG.md" || wrong "not gathered"
}

# --- Rollback ----------------------------------------------------------------
stub() { # NAME BODY: a program that is found before the real one
    mkdir -p "$work/bin"
    printf '#!/bin/sh\n%s\n' "$2" > "$work/bin/$1"
    chmod +x "$work/bin/$1"
    env_run=(PATH="$work/bin:${awk_dir:+$awk_dir:}$PATH")
}

rollback_repo() {
    new_repo
    valid_fragment a.md
    fragment b.md '### Fixed\n- **Other.** Text.\n'
    chmod 640 "$repo/docs/CHANGELOG.md"
    snapshot
}

# assemble fails with the given stub, and all files are as before.
rolls_back() { # STATUS NAME BODY
    rollback_repo
    stub "$2" "$3"
    run assemble
    [ -e "$work/hit" ] || wrong "the stub $2 did not fail"
    want_rc "$1"
    unchanged
    [ -n "$(find "$repo/docs/CHANGELOG.md" -perm 640)" ] ||
        wrong "permissions of the changelog changed"
}

case_mv_fails() {
    rolls_back 1 mv ": > '$work/hit'; exit 1"
}
case_mv_changelog_fails() {
    rolls_back 1 mv "for last; do :; done
case \$last in */docs/CHANGELOG.md) : > '$work/hit'; exit 1 ;; esac
exec '$real_mv' \"\$@\""
}
case_mv_last_fails() { # after the changelog and the fragments were changed
    rolls_back 1 mv "for last; do :; done
case \$last in */done) : > '$work/hit'; exit 1 ;; esac
exec '$real_mv' \"\$@\""
}
case_rm_fails() { # removes one fragment, then fails
    rolls_back 1 rm "if [ \"\$1\" = -f ]; then '$real_rm' -f \"\$2\"; : > '$work/hit'; exit 1; fi
exec '$real_rm' \"\$@\""
}
case_terminated() { # TERM after the fragments are removed
    rolls_back 143 rm "'$real_rm' \"\$@\"
if [ \"\$1\" = -f ]; then : > '$work/hit'; kill -TERM \$PPID; fi"
}
case_restore_fails() { # the copies must be kept
    local kept
    rollback_repo
    stub rm "if [ \"\$1\" = -f ]; then '$real_rm' \"\$@\"; : > '$work/hit'; exit 1; fi
exec '$real_rm' \"\$@\""
    stub cp "case \$2 in */before/*) exit 1 ;; esac
exec '$real_cp' \"\$@\""
    run assemble
    [ -e "$work/hit" ] || wrong "the stub rm did not fail"
    want_rc 1
    grep -q '^error: could not put all files back' "$work/err" || wrong "stderr: $(cat "$work/err")"
    for kept in "$repo"/docs/.changelog-fragments.*/before; do
        same "the kept changelog" "$work/before-run/docs/CHANGELOG.md" "$kept/CHANGELOG.md"
        same "the kept fragment" "$work/before-run/docs/changelog.d/a.md" "$kept/changelog.d/a.md"
    done
}
case_killed_earlier() {
    new_repo
    valid_fragment
    mkdir -p "$repo/docs/.changelog-fragments.abc123/before"
    snapshot
    run assemble
    want_rc 1
    want_err 'error: an earlier assemble was killed' "see 'After a kill'"
    unchanged
}

# --- A full disk and wrong output --------------------------------------------
# No file can grow over 3 KiB: the fragment and its copy fit, the new
# changelog does not. Some awks report success when their last write fails.
limited() { # COMMAND: run it under that limit
    rc=0
    (
        trap '' XFSZ
        ulimit -f 3
        PATH="${awk_dir:+$awk_dir:}$PATH" exec "$BASH" "$tool" --root "$repo" "$1"
    ) > "$work/out" 2> "$work/err" || rc=$?
}
case_full_disk() { # COMMAND
    local long
    new_repo
    long="$(printf '%03000d' 0)"
    fragment big.md "### Added\n- **Big.** $long\n"
    snapshot
    limited "$1"
    want_rc 1
    unchanged
}

# An awk that reports success although its output is not what it should be.
bad_awk() { # FILTER
    local program
    rollback_repo
    program="$(PATH="${awk_dir:+$awk_dir:}$PATH" command -v awk)"
    stub awk "if [ \"\${CF_MODE:-}\" = assemble ]; then
    '$program' \"\$@\" | $1
    : > '$work/hit'
    exit 0
fi
exec '$program' \"\$@\""
    run assemble
    [ -e "$work/hit" ] || wrong "the stub awk did not run"
    want_rc 1
    grep -q '^error: the new changelog is not complete' "$work/err" ||
        wrong "stderr: $(cat "$work/err")"
    unchanged
}
# An added line is cut, and every old line is there.
case_short_output() { bad_awk "sed 's/^- \\*\\*Good.*/- **Go/'"; }
case_changed_output() { bad_awk "sed 's/Old added entry/Old added entrY/'"; }

case_tail_fails() {
    new_repo
    valid_fragment
    printf '## [Unreleased]' > "$repo/docs/CHANGELOG.md"
    stub tail "exit 1"
    rejects 'error: cannot read the end of docs/CHANGELOG.md'
}

# --- Directories -------------------------------------------------------------
case_closed_directory() { # DIRECTORY MODE
    local command
    new_repo
    valid_fragment
    chmod "$2" "$repo/$1"
    for command in check preview assemble; do
        run "$command"
        want_rc 1
        want_err "$1:1: cannot be read"
    done
    chmod 755 "$repo/$1"
    [ -f "$repo/docs/changelog.d/good.md" ] || wrong "a fragment was removed"
}
case_linked_directory() { # DIRECTORY
    new_repo
    valid_fragment
    mv "$repo/$1" "$work/outside"
    ln -s "$work/outside" "$repo/$1"
    cp -Rp "$work/outside" "$work/outside-before"
    rejects "$1:1: is a symbolic link"
    same "the directory outside" "$work/outside-before" "$work/outside"
}
case_not_a_directory() {
    new_repo
    rm -rf "$repo/docs/changelog.d"
    echo x > "$repo/docs/changelog.d"
    rejects 'docs/changelog.d:1: is not a directory'
}
case_commits_killed() {
    new_repo
    mkdir "$repo/docs/.changelog-commits.abc123"
    snapshot
    run assemble # also without any fragment
    want_rc 1
    valid_fragment
    snapshot
    run assemble
    want_rc 1
    want_err 'error: changelog_from_commits.sh is running or was killed' \
        'when it no longer runs, delete that directory and the fragments it wrote'
    unchanged
    run check
    want_rc 0
}

# --- Comments, headings and untitled entries in fragments --------------------
case_fragment_comment() {
    bad_fragment '### Added\n- **One.** `a` <!-- x\n  more\n' \
        'docs/changelog.d/bad.md:2: unclosed HTML comment'
}
# It must close in its own entry: the next one would be hidden.
case_comment_over_entries() {
    bad_fragment '### Added\n- **One.** Text.\n  <!--\n- **Two.** -->\n' \
        'docs/changelog.d/bad.md:3: unclosed HTML comment'
}
case_indented_heading() {
    bad_fragment '### Added\n- **One.** Text.\n\n  ## [9.0.0]\n' \
        'docs/changelog.d/bad.md:4: indented "## " heading'
}
case_hidden_text_accepted() {
    new_repo
    cat > "$repo/docs/changelog.d/a.md" <<'EOF'
### Added
- **Spans `<!--`.** And ``a ` <!-- b`` and `  ## x` too. <!-- closed --> <!-->
  <!-- over
  ```
  ## in a comment
  -->
  ```
  <!--
  ## in a code block
  ```
  Text.
EOF
    cp "$repo/docs/changelog.d/a.md" "$work/a.md"
    run assemble
    want_rc 0
    want_err
    [ "$(grep -c '## in a' "$repo/docs/CHANGELOG.md")" -eq 2 ] || wrong "not gathered"
}

case_wrapped_in_two_fragments() {
    new_repo
    fragment a.md '### Added\n- same words\n  and  more here\n'
    fragment b.md '### Fixed\n- same\n  words and more\n\n  here\n'
    rejects 'docs/changelog.d/b.md:2: text already used by another fragment entry (docs/changelog.d/a.md:2)'
}
case_wrapped_in_unreleased() {
    new_repo
    printf '## [Unreleased]\n\n### Added\n- same words\nand more\n  here\n\nFree text.\n' \
        > "$repo/docs/CHANGELOG.md"
    fragment bad.md '### Fixed\n- same\n  words and more here\n'
    rejects "docs/changelog.d/bad.md:2: text already present in [Unreleased] (docs/CHANGELOG.md:4); to correct that entry, see 'Correct an entry' in docs/changelog.d/README.md"
}
case_untitled_differ() {
    new_repo
    fragment a.md '### Added\n- same words\n  here\n- same\n  words there\n'
    run check
    want_rc 0
    want_err
}

# --- An old bash -------------------------------------------------------------
case_old_bash() {
    new_repo
    valid_fragment
    snapshot
    rc=0
    "$old_bash" "$tool" --root "$repo" assemble > "$work/out" 2> "$work/err" || rc=$?
    want_rc 1
    want_err "error: $tool needs bash 3.1 or later, this is bash "
    unchanged
}

# --- Usage -------------------------------------------------------------------
usage_error() { # ARG...
    new_repo
    valid_fragment
    snapshot
    run_tool "$@"
    want_rc 2
    grep -q '^usage: ' "$work/err" || wrong "no usage line: $(cat "$work/err")"
    unchanged
}
case_no_command() { usage_error --root "$repo"; }
case_two_commands() { usage_error --root "$repo" check assemble; }
case_unknown_argument() { usage_error --root "$repo" --force check; }
case_root_without_value() { usage_error check --root; }
case_no_such_root() { usage_error --root "$work/nowhere" check; }

# --- The real changelog, on a copy -------------------------------------------
case_real_changelog() { # FILE
    new_repo
    cp "$1" "$repo/docs/CHANGELOG.md"
    fragment zz-selftest.md '### Breaking changes\n- **Self-test entry 1.** Text.\n\n### Added\n- **Self-test entry 2.** Text.\n\n### Security\n- **Self-test entry 3.** Text.\n'
    snapshot
    run assemble
    want_rc 0
    only_adds "$1" "$repo/docs/CHANGELOG.md"
    [ "$(grep -c '^- \*\*Self-test entry' "$repo/docs/CHANGELOG.md")" -eq 3 ] ||
        wrong "entries missing"
}

# --- Run ---------------------------------------------------------------------
# Every case that lets awk read the files.
awk_cases() { # LABEL
    local c
    for c in existing_and_missing_section section_order only_free_headings \
        empty_unreleased no_final_newline entry_bytes no_fragments released_title \
        unknown_section wrong_heading_level empty_entry section_without_entries \
        empty_file blank_file entry_outside_section text_outside_section \
        text_before_entry crlf unclosed_code title_in_unreleased title_with_prefix \
        title_punctuation title_in_two_fragments title_twice_in_one two_faults \
        empty_changelog no_unreleased unclosed_code_in_changelog \
        comments not_released title_prefix_in_bold title_prefix_in_changelog \
        released_entry released_last_entry heading_in_comment section_in_comment \
        unclosed_comment crlf_changelog byte_order_mark short_output changed_output \
        fragment_comment comment_over_entries indented_heading hidden_text_accepted \
        wrapped_in_two_fragments wrapped_in_unreleased untitled_differ; do
        case_is "$1 $c" "case_$c"
    done
    case_is "$1 full disk, assemble" case_full_disk assemble
    case_is "$1 full disk, preview" case_full_disk preview
}

awks=0
for name in gawk mawk busybox; do
    if ! program="$(command -v "$name")"; then
        echo "skip $name: not installed"
        continue
    fi
    awk_dir="$tmp/awk-$name"
    mkdir "$awk_dir"
    ln -s "$program" "$awk_dir/awk"
    awk_cases "[$name]"
    awks=$((awks + 1))
done
awk_dir=""
[ "$awks" -gt 0 ] || awk_cases "[awk]"

for name in Upper.md a_b.md a.b.md -a.md readme.md .hidden.md .swp notes.txt no-extension .md; do
    case_is "wrong name $name" bad_name "$name"
done
case_is "wrong name without any fragment" case_bad_name_alone
case_is "symbolic link" case_symlink
case_is "subdirectory" case_subdirectory
if [ "$(id -u)" -ne 0 ]; then
    case_is "unreadable fragment" case_unreadable
else
    echo "skip unreadable fragment: root can read every file"
fi
case_is "missing changelog" case_missing_changelog
case_is "symbolic link as changelog" case_symlinked_changelog
case_is "symbolic link as docs" case_linked_directory docs
case_is "symbolic link as docs/changelog.d" case_linked_directory docs/changelog.d
case_is "docs/changelog.d is a file" case_not_a_directory
if [ "$(id -u)" -ne 0 ]; then
    case_is "unlistable docs/changelog.d" case_closed_directory docs/changelog.d 333
    case_is "unsearchable docs/changelog.d" case_closed_directory docs/changelog.d 644
    case_is "unsearchable docs" case_closed_directory docs 644
else
    echo "skip closed directories: root can read every directory"
fi
case_is "failing tail" case_tail_fails
case_is "killed changelog_from_commits.sh" case_commits_killed
old_bash="${OLD_BASH:-${CONNECTED_DEPS_DIR:-/nonexistent}/portability-bin/bash-3.0}"
if [ -x "$old_bash" ]; then
    case_is "bash older than 3.1" case_old_bash
else
    echo "skip bash older than 3.1: none found; set OLD_BASH"
    old_bash=""
fi

# Another locale, preferably one that collates differently from C.
locales="$(locale -a 2> /dev/null || true)"
other="$(grep -ivE '^(C|POSIX)([.].*)?$' <<< "$locales" | grep -im1 '^en_US' || true)"
[ -n "$other" ] || other="$(grep -ivm1 -E '^(C|POSIX)([.].*)?$' <<< "$locales" || true)"
[ -n "$other" ] || other="$(grep -im1 '^C[.]' <<< "$locales" || true)"
case_is "order under LC_ALL=C" case_order C
if [ -n "$other" ]; then
    case_is "order under LC_ALL=$other" case_order "$other"
else
    echo "skip order under another locale: locale -a lists only C and POSIX"
fi
# Whether that locale can show a missing LC_ALL=C at all.
collates=0
if [ -n "$other" ]; then
    mkdir "$tmp/collate"
    : > "$tmp/collate/a-c"
    : > "$tmp/collate/ab"
    first="$(cd "$tmp/collate" && LC_ALL="$other" bash -c 'set -- *; echo "$1"')"
    [ "$first" = a-c ] || collates=1
fi

case_is "GLOBIGNORE and GLOBSORT of the caller" case_globignore
case_is "CDPATH of the caller" case_cdpath
for c in mv_fails mv_changelog_fails mv_last_fails rm_fails terminated restore_fails \
    killed_earlier no_command two_commands unknown_argument root_without_value no_such_root; do
    case_is "$c" "case_$c"
done

real="$here/../docs/CHANGELOG.md"
if grep -q '^## \[Unreleased\]' "$real" 2> /dev/null; then
    case_is "a copy of docs/CHANGELOG.md only gains lines" case_real_changelog "$real"
else
    echo "skip a copy of docs/CHANGELOG.md: none with [Unreleased] beside this script"
fi

# --- Disabled checks are noticed ---------------------------------------------
# A copy of the script, with the one place that reads OLD replaced by NEW,
# must still check a valid fragment and must fail the case.
detects() { # CHECK OLD NEW FUNCTION [ARG...]
    local name="$1" old="$2" new="$3" text rest before
    shift 3
    text="$(cat "$original")"
    rest="${text#*"$old"}"
    if [ "$rest" = "$text" ] || [[ $rest == *"$old"* ]]; then
        echo "FAIL $name: the edit does not match exactly one place of the script: $old"
        fails=$((fails + 1))
        return
    fi
    mkdir -p "$tmp/mutant"
    # Not "${text/.../...}": bash before 4.3 keeps the quotes of the new text.
    before="${text%%"$old"*}"
    printf '%s\n' "$before$new$rest" > "$tmp/mutant/changelog_fragments.sh"
    tool="$tmp/mutant/changelog_fragments.sh"
    attempt sound
    if [ -n "$bad" ]; then
        echo "FAIL $name: the edited copy does not work at all: $bad"
        fails=$((fails + 1))
    else
        attempt "$@"
        if [ -n "$bad" ]; then
            echo "ok   detected: $name disabled"
        else
            echo "FAIL not detected: $name disabled"
            fails=$((fails + 1))
        fi
    fi
    tool="$original"
}
sound() {
    new_repo
    valid_fragment
    run check
    want_rc 0
}

detects "unknown section" 'if (!section) {' 'if (0) {' case_unknown_section
detects "empty entry" 'if (blank(substr($0, 2))) {' 'if (0) {' case_empty_entry
detects "section without entries" 'if (section != "" && !entries)' 'if (0)' case_section_without_entries
detects "empty file" 'if (!(ARGV[i] in seen))' 'if (0)' case_empty_file
detects "entry outside a section" 'if (section == "") { fault' 'if (0) { fault' case_entry_outside_section
detects "text outside an entry" '!blank($0) && !outside {' '0 {' case_text_before_entry
detects "CR LF line ends" '/\r$/ && !cr {' '0 {' case_crlf
detects "unclosed code block" 'if (fence != "") fault' 'if (0) fault' case_unclosed_code
detects "code blocks hide their lines" 'if (fence != "") {' 'if (0) {' case_entry_bytes
detects "title already in [Unreleased]" 'if (t in listed)
' 'if (0)
' case_title_in_unreleased
detects "title used by two fragment entries" 'else if (t in used)' 'else if (0)' case_title_in_two_fragments
detects "title prefix is ignored" 'sub(/^[a-z]+(\([^)]*\))?!?: +/, "", bold)' 'bold = bold' case_title_with_prefix
detects "title prefix inside the bold marks is ignored" 'sub(/^[a-z]+(\([^)]*\))?!?: +/, "", s)' 's = s' case_title_prefix_in_bold
detects "released entry" 'if (k > lines || line[k] !~ /^[ \t]/) return i' 'continue' case_released_last_entry
detects "beginning of a released entry is new" 'line[k] !~ /^[ \t]/' '1' case_not_released
detects "heading in an HTML comment" 'if (state == 1 && /^##?#?([ \t]|$)/)' 'if (0)' case_heading_in_comment
detects "unclosed HTML comment" 'if (comment && state == 1)' 'if (0)' case_unclosed_comment
detects "CR LF changelog" 'if (!cr && $0 ~ /\r$/)' 'if (0)' case_crlf_changelog
detects "symbolic link as changelog" 'if [ -L "$changelog" ]; then' 'if false; then' case_symlinked_changelog
detects "byte order mark" 'FNR == 1 && index($0, "\357\273\277") == 1 {' '0 {' case_byte_order_mark
detects "final . or : of a title is ignored" 'sub(/[.:]$/, "", s)' 's = s' case_title_punctuation
detects "wrong file name" '"$name" | "" | -* | *[!a-z0-9-]* | readme)' 'disabled-check)' bad_name Upper.md
detects "file name starting with a hyphen" '| -* |' '|' bad_name -a.md
detects "reserved name readme.md" ' | readme)' ')' bad_name readme.md
detects "hidden files" 'shopt -s nullglob dotglob' 'shopt -s nullglob' bad_name .swp
detects "not a regular file" 'if [ -L "$path" ] || [ ! -f "$path" ]; then' 'if false; then' case_symlink
if [ "$(id -u)" -ne 0 ]; then
    detects "unreadable fragment" 'if [ ! -r "$path" ]; then' 'if false; then' case_unreadable
fi
detects "name faults stop the run" 'if [ "$name_faults" -gt 0 ]; then' 'if false; then' bad_name Upper.md
detects "name faults without fragments" '[ "$name_faults" -eq 0 ] || exit 1' ':' case_bad_name_alone
detects "missing changelog" 'if [ ! -f "$changelog" ] || [ ! -r "$changelog" ]; then' 'if false; then' case_missing_changelog
detects "empty changelog" 'if (!lines) fault' 'if (0) fault' case_empty_changelog
detects "no [Unreleased] heading" 'if (!state)
' 'if (0)
' case_no_unreleased
detects "unclosed code block in [Unreleased]" 'if (fence != "" && state == 1)' 'if (0)' case_unclosed_code_in_changelog
detects "faults stop assemble" '} || exit 1' '} || true' case_unknown_section
detects "leftover of a killed assemble" '[ -d "$left" ] || continue
        echo "error: an earlier' 'continue
        echo "error: an earlier' case_killed_earlier
detects "rollback" 'trap finish EXIT' ':' case_rm_fails
detects "rollback of the changelog" 'put_back "$work/before/CHANGELOG.md" "$changelog" || ok=0' ':' case_mv_last_fails
detects "rollback of the fragments" 'put_back "$work/before/changelog.d/${path##*/}" "$path" || ok=0' ':' case_rm_fails
detects "failed rollback keeps the copies" 'if [ "$ok" -eq 0 ]; then' 'if false; then' case_restore_fails
if [ "$collates" -eq 1 ]; then
    detects "byte order in every locale" 'export LC_ALL=C' ':' case_order "$other"
else
    echo "skip disabled byte order: no installed locale collates differently from C"
fi
detects "GLOBIGNORE of the caller" 'unset GLOBIGNORE GLOBSORT CDPATH' 'unset GLOBSORT CDPATH' case_globignore
detects "CDPATH of the caller" 'unset GLOBIGNORE GLOBSORT CDPATH' 'unset GLOBIGNORE GLOBSORT' case_cdpath
detects "no command" '|| wrong_usage "no command"' '|| command=check' case_no_command
detects "two commands" '[ -z "$command" ] || wrong_usage "more than one command"' ':' case_two_commands
detects "unknown argument" '*) wrong_usage "unknown argument '\''$1'\''" ;;' '*) ;;' case_unknown_argument
detects "--root without a value" '[ $# -ge 2 ] || wrong_usage' 'true || wrong_usage' case_root_without_value
detects "no such root directory" '[ -d "$root" ] || wrong_usage' 'true || wrong_usage' case_no_such_root

detects "length of the new changelog" '[ "$size" -eq "$1" ]' 'true' case_short_output
detects "old lines in the new changelog" 'END { exit !(i == n) }' 'END { exit 0 }' case_changed_output
# Only an awk that loses the failure of its last write shows a missing "cat".
for name in gawk busybox; do
    [ -d "$tmp/awk-$name" ] || continue
    awk_dir="$tmp/awk-$name"
    detects "failed write of the preview ($name)" 'gather "$command" | cat ||' 'gather "$command" ||' case_full_disk preview
    awk_dir=""
done
detects "symbolic link as directory" 'if [ -L "$root/$dir" ]; then' 'if false; then' case_linked_directory docs/changelog.d
detects "not a directory" 'if [ ! -d "$root/$dir" ]; then' 'if false; then' case_not_a_directory
if [ "$(id -u)" -ne 0 ]; then
    detects "closed directory" 'if [ ! -x "$root/$dir" ] ||' 'if false &&' case_closed_directory docs/changelog.d 333
fi
detects "failing tail" 'if ! end="$(tail -c 1 "$changelog")"; then' 'if end="$(tail -c 1 "$changelog")" && false; then' case_tail_fails
detects "leftover of changelog_from_commits.sh" 'for left in "$root"/docs/.changelog-commits.*; do' 'for left in; do' case_commits_killed
detects "unclosed comment in a fragment" 'if (hidden)
' 'if (0)
' case_fragment_comment
detects "indented heading" '/^[ \t]+##([ \t\r]|$)/ {' '0 {' case_indented_heading
detects "untitled text in two fragments" 'else if (t in used_whole)' 'else if (0)' case_wrapped_in_two_fragments
detects "untitled text in [Unreleased]" 'if (t in listed_whole)
' 'if (0)
' case_wrapped_in_unreleased
if [ -n "$old_bash" ]; then
    detects "bash version" '[ "${BASH_VERSINFO[1]}" -lt 1 ]' 'false' case_old_bash
fi

finished=1
echo
if [ "$fails" -gt 0 ]; then
    echo "$fails test(s) failed"
    exit 1
fi
echo "all tests passed"
