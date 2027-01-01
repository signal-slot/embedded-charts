#!/usr/bin/env bash
# Tests for scripts/changelog_from_commits.sh, on temporary repositories only.
#
# Usage: scripts/test_changelog_from_commits.sh
#
# Builds small git repositories below ${TMPDIR:-/tmp}, which are removed on
# exit. Runs every case with each awk that is installed (gawk, mawk, busybox,
# original-awk),
# and gathers the result with scripts/changelog_fragments.sh. Exits 1 if a case
# fails.
set -euo pipefail

here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
tool="$here/changelog_from_commits.sh"
gather="$here/changelog_fragments.sh"
tmp="$(mktemp -d "${TMPDIR:-/tmp}/changelog-commits-test.XXXXXX")"
trap 'rm -rf "$tmp"' EXIT
fails=0
awk_name=""

# Keep the caller's git settings and repository out of the test.
unset GIT_DIR GIT_WORK_TREE GIT_INDEX_FILE
export GIT_CONFIG_GLOBAL=/dev/null GIT_CONFIG_NOSYSTEM=1
# With a locale that is not installed, every new bash warns on stderr, which
# the cases read. A usable locale of the caller is kept.
[ -z "$(bash -c : 2>&1)" ] || export LC_ALL=C

verdict() { # NAME STATUS DETAIL
    if [ "$2" -eq 0 ]; then echo "ok   $awk_name $1"
    else echo "FAIL $awk_name $1: $3"; fails=$((fails + 1)); fi
}

same() { # NAME WANT GOT: two files or directories are equal
    local rc=0
    diff -r "$2" "$3" > "$tmp/diff" 2>&1 || rc=1
    verdict "$1" "$rc" "$(cat "$tmp/diff")"
}

run() { # REPO ARGUMENT...: sets rc; output in $tmp/out and $tmp/err
    local repo="$1"
    shift
    rc=0
    bash "$tool" --root "$repo" "$@" > "$tmp/out" 2> "$tmp/err" || rc=$?
}

exits() { # NAME STATUS: the last run ended with STATUS
    local bad=0
    [ "$rc" -eq "$2" ] || bad=1
    verdict "$1" "$bad" "exit $rc: $(cat "$tmp/err")"
}

says() { # NAME TEXT [FILE]: a line of the error output (or FILE) has TEXT
    local bad=0
    grep -qF -- "$2" "${3:-$tmp/err}" || bad=1
    verdict "$1" "$bad" "no '$2' in: $(cat "${3:-$tmp/err}")"
}

new_repo() { # DIR: a repository with a changelog, the guide and a tag
    mkdir -p "$1/docs/changelog.d"
    git init -q "$1"
    git -C "$1" config user.name Test
    git -C "$1" config user.email test@example.com
    git -C "$1" config commit.gpgsign false
    echo "# Guide" > "$1/docs/changelog.d/README.md"
    cat > "$1/docs/CHANGELOG.md" <<'EOF'
# Changelog

## [Unreleased]

### A free-form heading
- **Old entry.** Text.

### Fixed
- **Old fix.** Text.

## [0.1.0] - 2025-01-01

### Fixed
- **Released fix.** Text.
EOF
    git -C "$1" add -A
    git -C "$1" commit -q -m "chore: start"
    git -C "$1" tag v0.1.0
}

commit() { # REPO: an empty commit with the message on standard input
    git -C "$1" commit -q --allow-empty --cleanup=verbatim -F -
}

id() { git -C "$1" rev-parse "$2" | cut -c1-12; } # REPO REVISION

# --- The repositories; the cases only work on copies of them -----------------
rules="$tmp/rules"
new_repo "$rules"

commit "$rules" <<'EOF'
feat(axes): add a thing

An example in a code block is not an entry:

```text
Changelog:
- Not an entry.
```

Changelog:
- **Größe in µm — 日本語.** Text with a [link](POLICY.md):

  ```rust
  - let x = "**not a title**";
  # Changelog:

  let y = 1;
  ```

  Last paragraph.
- Second entry
  over two lines:
  - nested;
    * deeper.

Co-Authored-By: A <a@example.com>
Reviewed-on: somewhere
Signed-off-by: B <b@example.com>
EOF

commit "$rules" <<'EOF'
fix!: remove a thing

Changelog (breaking):
- **The thing is gone (Fixed):** use the other thing.
Co-Authored-By: A <a@example.com>
EOF

commit "$rules" <<'EOF'
fix: several kinds of change

Changelog:
  * **Hint one (Performance):** faster.

  * **A title that goes
    over `three
    lines` (Security).** The text
    stays as it is.
  * **Not a section (Speed):** text
that is not indented.
    - nested
EOF

# The files that the message would create if anything evaluated it.
commit "$rules" <<EOF
perf: \$(touch $tmp/ran-1) \`touch $tmp/ran-2\`

Changelog:
- **Shell \$(touch $tmp/ran-3).** \`touch $tmp/ran-4\` "; touch $tmp/ran-5; ' \\n %s & \${HOME}
EOF

commit "$rules" <<'EOF'
Big change (#12)

* feat: part one

Changelog:
- **Squashed one.** Text.
Co-Authored-By: B <b@example.com>

* fix: part two

Some text.

Changelog (breaking):
- **Squashed two.** Text.

* part three

Changelog:
- **Squashed three (Fixed).** Text.

---------

Co-authored-by: A <a@example.com>
EOF

commit "$rules" <<'EOF'
docs: tell more

Squashed commit of the following:

commit 0123456789012345678901234567890123456789
Author: A <a@example.com>

    docs: part one

    Changelog:
    - **Indented by git.** Text.

commit 1123456789012345678901234567890123456789
Author: A <a@example.com>

    docs: part two
EOF

printf 'fix: no entry\n\nOnly text.\n' | commit "$rules"
printf 'test: no entry is needed\n' | commit "$rules"
printf 'refactor!: no breaking entry\n' | commit "$rules"
printf 'chore: footer\n\nBREAKING CHANGE: something is gone.\n' | commit "$rules"

range=v0.1.0..HEAD
name() { printf '%s-%s.md' "$1" "$(id "$rules" "HEAD~$2")"; } # NUMBER AGE

# What write must create.
want="$tmp/want"
mkdir "$want"
echo "# Guide" > "$want/README.md"
cat > "$want/$(name 0001 9)" <<'EOF'
### Added
- **Größe in µm — 日本語.** Text with a [link](POLICY.md):

  ```rust
  - let x = "**not a title**";
  # Changelog:

  let y = 1;
  ```

  Last paragraph.
- Second entry
  over two lines:
  - nested;
    * deeper.
EOF
cat > "$want/$(name 0002 8)" <<'EOF'
### Breaking changes
- **The thing is gone:** use the other thing.
EOF
cat > "$want/$(name 0003 7)" <<'EOF'
### Fixed
- **Not a section (Speed):** text
  that is not indented.
  - nested

### Performance
- **Hint one:** faster.

### Security
- **A title that goes over `three lines`.** The text
  stays as it is.
EOF
cat > "$want/$(name 0004 6)" <<EOF
### Performance
- **Shell \$(touch $tmp/ran-3).** \`touch $tmp/ran-4\` "; touch $tmp/ran-5; ' \\n %s & \${HOME}
EOF
cat > "$want/$(name 0005 5)" <<'EOF'
### Breaking changes
- **Squashed two.** Text.

### Changed
- **Squashed one.** Text.

### Fixed
- **Squashed three.** Text.
EOF
cat > "$want/$(name 0006 4)" <<'EOF'
### Documentation
- **Indented by git.** Text.
EOF

# The changelog after assemble.
cat > "$tmp/want-changelog" <<EOF
# Changelog

## [Unreleased]

### A free-form heading
- **Old entry.** Text.

### Breaking changes
- **The thing is gone:** use the other thing.
- **Squashed two.** Text.

### Added
$(sed 1d "$want/$(name 0001 9)")

### Changed
- **Squashed one.** Text.

### Fixed
- **Old fix.** Text.
- **Not a section (Speed):** text
  that is not indented.
  - nested
- **Squashed three.** Text.

### Performance
- **Hint one:** faster.
$(sed 1d "$want/$(name 0004 6)")

### Documentation
- **Indented by git.** Text.

### Security
- **A title that goes over \`three lines\`.** The text
  stays as it is.

## [0.1.0] - 2025-01-01

### Fixed
- **Released fix.** Text.
EOF

# Titles that occur twice.
twice="$tmp/twice"
new_repo "$twice"
printf 'fix: one\n\nChangelog:\n- **Same title.** Old text.\n- **Old entry:** Again.\n' | commit "$twice"
printf 'fix: two\n\nChangelog:\n- **Same\n  title:** Corrected text.\n' | commit "$twice"

# Faulty blocks between two good ones.
faulty="$tmp/faulty"
new_repo "$faulty"
printf 'fix: good\n\nChangelog:\n- **Good one.** Text.\n' | commit "$faulty"
printf 'fix: bad\n\nChangelog:\nNo bullet here.\n\nCo-Authored-By: A <a@example.com>\n' | commit "$faulty"
printf 'fix: good again\n\nChangelog:\n- **Good two.** Text.\n' | commit "$faulty"

# A commit marked as breaking, with and without a breaking entry.
marks="$tmp/marks"
new_repo "$marks"
printf 'feat!: plain block\n\nChangelog:\n- **Plain one.** Text.\n' | commit "$marks"
printf 'chore: footer\n\nChangelog:\n- **Plain two.** Text.\n\nBREAKING CHANGE: gone.\n' | commit "$marks"
printf 'Squash (#1)\n\n* feat(a)!: part\n\nChangelog:\n- **Plain three.** Text.\n' | commit "$marks"
printf 'fix!: both blocks\n\nChangelog:\n- **Normal.** Text.\n\nChangelog (breaking):\n- **Broken one.** Text.\n' | commit "$marks"
printf 'fix!: named in the title\n\nChangelog:\n- **Broken two (Breaking changes).** Text.\n' | commit "$marks"
printf 'fix: not marked\n\nChangelog:\n- **Harmless.** Text.\n' | commit "$marks"

# The same bullet in several commits, among other bullets.
bullets="$tmp/bullets"
new_repo "$bullets"
commit "$bullets" <<'EOF'
fix: first

Changelog:
- `hardware/qemu-an505/check.sh` can be run from any directory, including its own.
- Fixed the Dependabot configuration, which GitHub rejected as invalid.
EOF
commit "$bullets" <<'EOF'
test: second

Changelog:
- The Cortex-M4 FPU emulator check fails on an old image or host program,
  on deleted commands and on draws that fail on both sides.
- Fixed the Dependabot configuration, which GitHub rejected as invalid.
EOF
commit "$bullets" <<'EOF'
ci: third, the same text on other lines

Changelog:
- Fixed the Dependabot configuration,
  which GitHub rejected as invalid.
- The Cortex-M4 FPU emulator check fails on an old image or host program,
  and on an empty one.
EOF

# Titles in [Unreleased] and in the range, with a prefix inside the bold marks.
prefixed="$tmp/prefixed"
new_repo "$prefixed"
sed 's/^- \*\*Old fix\.\*\*/- **fix: Old fix.**/' "$prefixed/docs/CHANGELOG.md" > "$tmp/prefixed.md"
cp "$tmp/prefixed.md" "$prefixed/docs/CHANGELOG.md"
git -C "$prefixed" commit -q -a -m "chore: a prefixed title"
git -C "$prefixed" tag -f v0.1.0 > /dev/null
printf 'fix: one\n\nChangelog:\n- **fix: Old entry.** Corrected.\n- **Old fix.** Text.\n- **Twice.** Text.\n' | commit "$prefixed"
printf 'fix: two\n\nChangelog:\n- **perf(data)!: Twice:** Text.\n- **fix:no space.** Text.\n- **no space.** Text.\n' | commit "$prefixed"

# A line from "git cherry-pick -x" after the block, with and without a blank line.
picked="$tmp/picked"
new_repo "$picked"
printf 'fix: a\n\nChangelog:\n- **Picked one.** Text.\n\nCo-Authored-By: A <a@example.com>\n(cherry picked from commit fd26cd817265163cb963697a25ed3f65725c984b)\n' | commit "$picked"
printf 'fix: b\n\nChangelog:\n- **Picked two.** Text.\n(cherry picked from commit fd26cd817265163cb963697a25ed3f65725c984b)\n' | commit "$picked"
printf 'fix: c\n\nChangelog:\n- **Picked three.** Text.\n\n(cherry picked from commit fd26cd817265163cb963697a25ed3f65725c984b)\n' | commit "$picked"
cat > "$tmp/want-picked" <<'EOF'
- **Picked one.** Text.
- **Picked two.** Text.
- **Picked three.** Text.
EOF

# Messages as they occur in this project's history. Bodies and some long
# entries are shortened.
samples="$tmp/samples"
new_repo "$samples"
# A bold title over two lines.
commit "$samples" <<'EOF'
fix: keep points moved by the scatter Offset strategy in the plot area

Changelog:
- **A point moved by the `CollisionStrategy::Offset` scatter collision
  strategy now stays in the plot area.** It still moves `min_distance`
  pixels right and down.

Co-Authored-By: Claude Sonnet 5.6 <noreply@anthropic.com>
EOF
# Wrapped, without a title, with inline code.
commit "$samples" <<'EOF'
test: make the maths comparison refuse old programs and lost inputs

Changelog:
- The maths comparison between the host and the emulated processors
  (`tests/no-std-run/maths/check.sh`) now fails on a program left over from an
  earlier build and on an input group missing from every output.

Co-Authored-By: Claude Sonnet 5.6 <noreply@anthropic.com>
EOF
# The section named in the title; words about the changelog in the body.
commit "$samples" <<'EOF'
fix: medians, means and LTTB near the f32 limit, with smaller and faster code

Note for the release changelog: in the existing Unreleased entry "An
infinite mean is no longer NaN", drop the last sentence.

Changelog:
- **Means of finite values near the `f32` limit are finite (Fixed):** old text.
- **`downsample_lttb` does less work (Performance):** about 26 % fewer instructions.

Co-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>
EOF
# Replaces entries of the commit before; one under a changed title.
commit "$samples" <<'EOF'
fix: LTTB keeps the right points for subnormal values

The last changelog bullets below replace the entries of the same titles in
the message of the commit before.

Changelog:
- **Means of finite values near the `f32` limit are finite (Fixed):** new text.
- **`downsample_lttb` does less work on ordinary data (Performance):** 26 to 31 % fewer instructions.

Co-Authored-By: Claude Sonnet 5.6 <noreply@anthropic.com>
EOF
# Words about changelogs, but no entry.
commit "$samples" <<'EOF'
test: add a script that collects changelog entries from commit messages

A change no longer edits docs/CHANGELOG.md; its commit message carries the
entry. The script prints the Changelog: entries of the commits of a release,
and reports the commits that edited the changelog themselves.

Co-Authored-By: Claude Sonnet 5.6 <noreply@anthropic.com>
EOF
commit "$samples" <<'EOF'
perf: skip the pixel search on an axis wider than f32::MAX

No changelog line: no release had the slow version.

Co-Authored-By: Claude Sonnet 5.6 <noreply@anthropic.com>
EOF
cat > "$tmp/want-samples" <<'EOF'
### Changed
- The maths comparison between the host and the emulated processors
  (`tests/no-std-run/maths/check.sh`) now fails on a program left over from an
  earlier build and on an input group missing from every output.

### Fixed
- **A point moved by the `CollisionStrategy::Offset` scatter collision strategy now stays in the plot area.** It still moves `min_distance`
  pixels right and down.
- **Means of finite values near the `f32` limit are finite:** old text.
- **Means of finite values near the `f32` limit are finite:** new text.

### Performance
- **`downsample_lttb` does less work:** about 26 % fewer instructions.
- **`downsample_lttb` does less work on ordinary data:** 26 to 31 % fewer instructions.
EOF

# A repository with a tag, for one message at a time.
one="$tmp/one"
new_repo "$one"

# The stubs for a removal that fails: only the first link works.
stubs="$tmp/stubs"
mkdir "$stubs"
cat > "$stubs/ln" <<EOF
#!/bin/sh
[ ! -e "$tmp/linked" ] || exit 1
: > "$tmp/linked"
exec "$(command -v ln)" "\$@"
EOF
cat > "$stubs/rm" <<EOF
#!/bin/sh
case "\$*" in *docs/changelog.d/*) exit 1 ;; esac
exec "$(command -v rm)" "\$@"
EOF
chmod +x "$stubs/ln" "$stubs/rm"

message() { # MESSAGE COMMAND: COMMAND on a commit with MESSAGE, a printf format
    repo="$tmp/work-one"
    rm -rf "$repo"
    cp -R "$one" "$repo"
    # shellcheck disable=SC2059  # MESSAGE is a format of this file
    printf "$1" | commit "$repo"
    run "$repo" "$2" HEAD~1..HEAD
}

entries_are() { # NAME LINE...: the entry lines that list printed
    local name="$1"
    shift
    printf '%s\n' "$@" > "$tmp/want-lines"
    grep -e '^- ' -e '^  ' "$tmp/out" > "$tmp/lines" || true
    same "$name" "$tmp/want-lines" "$tmp/lines"
}

quiet() { # NAME: the last run had no fault, note or warning
    printf 'commits: 1, entries: %s\n' "$(grep -c '^- ' "$tmp/out")" > "$tmp/want-err"
    same "$1" "$tmp/want-err" "$tmp/err"
}

lost_cases() {
    local head='fix: x\n\nChangelog:\n' line name left

    # A line like a trailer, with more text after it, belongs to the entry.
    for line in 'link: https://example.com/a' 'fix: #12 and' 'see: gh-3' 'commit 1234abc'; do
        message "$head- **A.** see the\n$line\n- **B.** y\n" list
        exits "wrapped-exit ($line)" 0
        entries_are "wrapped ($line)" '- **A.** see the' "  $line" '- **B.** y'
        quiet "wrapped-quiet ($line)"
    done
    message "$head- A see\nlink: https://example.com/a\nand more.\n" list
    entries_are wrapped-before-text '- A see' '  link: https://example.com/a' '  and more.'
    message "$head- A.\nlink: https://example.com/a\n" list
    entries_are trailer-at-the-end '- A.'
    quiet trailer-at-the-end-quiet

    # A bullet after the end of a block stops the script and is named.
    for left in '---' 'Signed-off-by: q' '\nCo-Authored-By: q\n' '(cherry picked from commit 1234567)' \
        '\nlink: https://example.com/a'; do
        for name in list write; do
            message "$head- A.\n$left\n- **B.** y\n  more\n- C.\n" "$name"
            exits "left-out-fault-$name ($left)" 1
            says "left-out-fault-B ($left)" \
                "commit $(id "$repo" HEAD): bullet after the end of the Changelog block would be left out: - **B.** y"
            says "left-out-fault-C ($left)" "would be left out: - C."
        done
        same "left-out-writes-nothing ($left)" "$one/docs" "$repo/docs"
    done

    # After prose it is a note, which names each bullet.
    message "$head- A.\n\nSome prose.\n\n- **B.** y\n- C.\n" list
    exits left-out-after-prose 0
    says left-out-prose "note: text after the entries is left out: Some prose."
    says left-out-prose-B "note: bullet after the entries is left out: - **B.** y"
    says left-out-prose-C "note: bullet after the entries is left out: - C."
    message "$head- A.\n\nBREAKING CHANGE: gone:\n- thing\n" list
    exits left-out-footer 0
    says left-out-footer-note "note: bullet after the entries is left out: - thing"
    message "$head- A.\n\n* fix: b\n" list
    says left-out-star-note "note: bullet after the entries is left out: * fix: b"
    message "$head* A.\n\n* fix: b\n" list
    says left-out-star-block-note "note: bullet after the entries is left out: * fix: b"

    # The bullets of another squashed commit are not of the block.
    message "Sq (#1)\n\n* fix: one\n\nChangelog:\n- A.\n\n* fix: two\n\n- did\n\n---------\n\nCo-authored-by: q\n" list
    exits squash-by-github 0
    quiet squash-by-github-quiet
    message "x\n\nSquashed commit of the following:\n\ncommit 0123456\n\n    fix: p\n\n    Changelog:\n    - A.\n\ncommit 1123456\n\n    fix: q\n\n    - did\n" list
    exits squash-by-git 0
    quiet squash-by-git-quiet
}

warning_cases() {
    local line
    for line in 'changelog:' '  Changelog:' 'CHANGELOG (Breaking):' '\tchangelog (breaking):'; do
        message "fix: x\n\n$line\n- A.\n" list
        exits "other-form-exit ($line)" 0
        says "other-form-warning ($line)" "commit $(id "$repo" HEAD): warning: not read as a block"
        says "other-form-no-entry ($line)" "entries: 0"
    done
    message 'fix: x\n\nChangelog:\n- A, with the line\n  changelog: in its text.\n' list
    quiet indented-in-an-entry
}

full_disk_case() {
    local long
    long="$(printf '%03000d' 0)"
    repo="$tmp/work-full"
    rm -rf "$repo"
    cp -R "$one" "$repo"
    printf 'fix: long\n\nChangelog:\n- **Long.** %s\n' "$long" | commit "$repo"
    rc=0
    # A file of this shell may then have 1024 bytes. The pipe is not limited.
    (trap '' XFSZ; ulimit -f 1; bash "$tool" --root "$repo" write HEAD~1..HEAD 2>&1) |
        cat > "$tmp/err" || rc=$?
    exits full-disk-exit 1
    same full-disk-writes-nothing "$one/docs" "$repo/docs"
}

removal_case() {
    local left
    repo="$tmp/work-stuck"
    rm -rf "$repo" "$tmp/linked"
    cp -R "$one" "$repo"
    printf 'fix: a\n\nChangelog:\n- A.\n' | commit "$repo"
    printf 'fix: b\n\nChangelog:\n- B.\n' | commit "$repo"
    PATH="$stubs:$PATH" run "$repo" write HEAD~2..HEAD
    left="docs/changelog.d/0001-$(id "$repo" HEAD~1).md"
    exits stuck-exit 1
    says stuck-names-the-file "remove them by hand: $left"
    left=0
    grep -qF 'is as before' "$tmp/err" && left=1
    verdict stuck-does-not-claim-as-before "$left" "$(cat "$tmp/err")"
}

link_cases() {
    local link
    for link in docs docs/changelog.d; do
        repo="$tmp/work-link"
        rm -rf "$repo" "$tmp/outside"
        cp -R "$one" "$repo"
        printf 'fix: a\n\nChangelog:\n- A.\n' | commit "$repo"
        mv "$repo/$link" "$tmp/outside"
        ln -s "$tmp/outside" "$repo/$link"
        cp -R "$tmp/outside" "$tmp/outside-before"
        run "$repo" write HEAD~1..HEAD
        exits "link-exit ($link)" 1
        says "link-named ($link)" "$link is a symbolic link"
        same "link-writes-nothing ($link)" "$tmp/outside-before" "$tmp/outside"
        rm -rf "$tmp/outside-before"
    done
}

# A title that an HTML comment hides is not in [Unreleased]: check does not
# refuse it, so list and write must not call it a double either.
comment_case() {
    repo="$tmp/work-comment"
    rm -rf "$repo"
    new_repo "$repo"
    cat > "$repo/docs/CHANGELOG.md" <<'EOF'
# Changelog

## [Unreleased]

<!-- One line: <!-- -->
<!--
## Not a heading
- **Hidden.** Text.
```
-->
Code `<!--` opens nothing.

### Fixed
- **Shown.** Text. <!-- a note
that ends here -->
EOF
    printf 'fix: a\n\nChangelog:\n- **Hidden.** New.\n- **Shown.** New.\n' | commit "$repo"
    run "$repo" write v0.1.0..HEAD
    exits comment-write 0
    says comment-shown-title-is-reported "title already present in [Unreleased] (docs/CHANGELOG.md:14): Shown"
    says comment-hidden-title-is-not-reported "already in [Unreleased]: 1;"
    rc=0
    bash "$gather" --root "$repo" check > "$tmp/out" 2> "$tmp/err" || rc=$?
    exits comment-check 1
    says comment-check-agrees "title already present in [Unreleased] (docs/CHANGELOG.md:14): Shown"
    bad=0
    [ "$(grep -c 'title already present' "$tmp/err")" -eq 1 ] || bad=1
    verdict comment-check-refuses-one "$bad" "$(cat "$tmp/err")"
}

shallow_case() {
    local command
    repo="$tmp/work-shallow"
    rm -rf "$repo" "$tmp/full"
    cp -R "$one" "$tmp/full"
    printf 'fix: a\n' | commit "$tmp/full"
    printf 'fix: b\n' | commit "$tmp/full"
    git clone -q --depth 2 "file://$tmp/full" "$repo"
    for command in write missing; do
        run "$repo" "$command" HEAD~1..HEAD
        exits "shallow-$command" 0
        says "shallow-$command-warns" "this is a shallow clone; commits of the range can be absent"
    done
}

# A commit that reverts another one of the range whose entry is gathered.
revert_case() {
    local command base before last first second taken range back ranged short nothing unknown zero
    repo="$tmp/work-revert"
    rm -rf "$repo"
    cp -R "$one" "$repo"
    base=$(git -C "$repo" rev-parse HEAD)

    printf 'feat: taken back\n\nChangelog:\n- **Taken back.** Text.\n' | commit "$repo"
    taken=$(git -C "$repo" rev-parse HEAD)
    printf 'Revert "feat: taken back"\n\nThis reverts commit %s.\n' "$taken" | commit "$repo"
    back=$(id "$repo" HEAD)
    for command in list write; do
        run "$repo" "$command" "$base..HEAD"
        exits "revert-exit-$command" 0
        says "revert-warns-$command" \
            "commit $back: warning: reverts commit ${taken:0:12}, whose entry is still gathered"
    done
    says revert-keeps-the-entry "**Taken back.**" "$repo/docs/changelog.d/0001-${taken:0:12}.md"
    rm -f "$repo"/docs/changelog.d/0*.md

    before=$(git -C "$repo" rev-parse HEAD)
    printf 'fix: one\n\nChangelog:\n- **Rebased one.** Text.\n' | commit "$repo"
    first=$(id "$repo" HEAD)
    printf 'chore: no entry\n' | commit "$repo"
    printf 'fix: two\n\nChangelog:\n- **Rebased two.** Text.\n' | commit "$repo"
    second=$(id "$repo" HEAD)
    last=$(git -C "$repo" rev-parse HEAD)
    printf 'revert merge of a branch\n\nReverts %s..%s (the commits of a rebase merge).\n' \
        "$before" "$last" | commit "$repo"
    ranged=$(id "$repo" HEAD)
    printf 'revert again\n\nReverts %s..%s.\n' "${before:0:12}" "${last:0:12}" | commit "$repo"
    short=$(id "$repo" HEAD)
    run "$repo" list "$base..HEAD"
    exits revert-range-exit 0
    for command in "$ranged $first" "$ranged $second" "$short $first" "$short $second"; do
        says "revert-range ($command)" \
            "commit ${command% *}: warning: reverts commit ${command#* }, whose entry is still gathered"
    done

    zero=0123456789abcdef0123456789abcdef01234567
    printf 'revert unknown\n\nReverts %s..%s.\n' "$zero" "$last" | commit "$repo"
    unknown=$(id "$repo" HEAD)
    printf 'revert nothing\n\nReverts %s..%s\n' "$last" "$last" | commit "$repo"
    nothing=$(id "$repo" HEAD)
    run "$repo" write HEAD~2..HEAD~0
    exits revert-unresolved-exit 0
    says revert-unresolved \
        "commit $unknown: warning: reverts the range $zero..$last, which cannot be resolved"
    says revert-empty-range \
        "commit $nothing: warning: reverts the range $last..$last, which holds no commit"

    # Neither code blocks nor sentences are revert lines.
    before=$(git -C "$repo" rev-parse HEAD)
    printf 'fix: kept\n\nChangelog:\n- **Kept.** Text.\n' | commit "$repo"
    taken=$(git -C "$repo" rev-parse HEAD)
    range="$before..$taken"
    # shellcheck disable=SC2016  # the backticks are a code fence
    printf 'docs: how it is written\n\n```\nThis reverts commit %s.\nReverts %s\n```\n' \
        "$taken" "$range" | commit "$repo"
    run "$repo" list "$before..HEAD"
    printf 'commits: 2, entries: 1\n' > "$tmp/want-err"
    same revert-in-a-code-block "$tmp/want-err" "$tmp/err"
    printf 'docs: prose\n\nReverts are rare.\nReverts %s would lose it.\nIt says: Reverts %s\nReverts added..faded\n' \
        "$range" "$range" | commit "$repo"
    run "$repo" list "$before..HEAD"
    printf 'commits: 3, entries: 1\n' > "$tmp/want-err"
    same sentences-with-reverts "$tmp/want-err" "$tmp/err"
}

all_cases() {
    local repo command text bad

    lost_cases
    warning_cases
    full_disk_case
    removal_case
    link_cases
    shallow_case
    comment_case
    revert_case

    # --- Write, check and assemble -------------------------------------------
    repo="$tmp/work"
    rm -rf "$repo"
    cp -R "$rules" "$repo"
    run "$repo" write "$range"
    exits write-exit 0
    same write-fragments "$want" "$repo/docs/changelog.d"
    bad=0
    git -C "$repo" diff --quiet HEAD -- && [ "$(id "$repo" HEAD)" = "$(id "$rules" HEAD)" ] || bad=1
    verdict write-changes-only-fragments "$bad" "$(git -C "$repo" status --short)"
    text="$(cd "$repo/docs" && find . -name '.changelog*')"
    bad=0; [ -z "$text" ] || bad=1
    verdict write-leaves-no-work-files "$bad" "$text"

    rm -rf "$tmp/before"
    cp -R "$repo/docs" "$tmp/before"
    run "$repo" write "$range"
    exits second-write-is-refused 1
    says second-write-names-the-fragment "docs/changelog.d/$(name 0002 8)"
    same second-write-changes-nothing "$tmp/before" "$repo/docs"

    rc=0
    bash "$gather" --root "$repo" check > "$tmp/out" 2> "$tmp/err" || rc=$?
    exits fragments-pass-check 0
    rc=0
    bash "$gather" --root "$repo" assemble > "$tmp/out" 2> "$tmp/err" || rc=$?
    exits fragments-assemble 0
    same assembled-text "$tmp/want-changelog" "$repo/docs/CHANGELOG.md"

    # --- List and missing, which write nothing --------------------------------
    run "$rules" list "$range"
    exits list-exit 0
    says list-names-the-commit "commit $(id "$rules" HEAD~8) fix!: remove a thing" "$tmp/out"
    cat > "$tmp/want-headings" <<'EOF'
### Breaking changes
### Added
### Changed
### Fixed
### Performance
### Documentation
### Security
EOF
    grep '^### ' "$tmp/out" > "$tmp/headings" || true
    same list-sections "$tmp/want-headings" "$tmp/headings"
    # The same entries as in the fragments.
    grep -h -v -e '^###' -e '^$' "$want"/0*.md | sort > "$tmp/want-lines"
    grep -v -e '^###' -e '^$' -e '^commit ' "$tmp/out" | sort > "$tmp/lines"
    same list-entries "$tmp/want-lines" "$tmp/lines"

    run "$rules" missing "$range"
    exits missing-exit 0
    cat > "$tmp/want-missing" <<EOF
$(id "$rules" HEAD~3) fix: no entry
$(id "$rules" HEAD~1) refactor!: no breaking entry [breaking]
$(id "$rules" HEAD) chore: footer [breaking]
EOF
    same missing-commits "$tmp/want-missing" "$tmp/out"
    text="$(git -C "$rules" status --short)"
    bad=0; [ -z "$text" ] || bad=1
    verdict list-and-missing-write-nothing "$bad" "$text"

    # --- Nothing in the messages was run --------------------------------------
    text="$(find "$tmp" -maxdepth 1 -name 'ran-*')"
    bad=0; [ -z "$text" ] || bad=1
    verdict messages-are-not-evaluated "$bad" "$text"

    # --- Repeated titles: both written, both places named ----------------------
    repo="$tmp/work-twice"
    rm -rf "$repo"
    cp -R "$twice" "$repo"
    for command in list write; do
        run "$repo" "$command" "$range"
        exits "repeated-title-$command" 0
        says "repeated-title-$command-commits" \
            "commit $(id "$repo" HEAD): title already used by commit $(id "$repo" HEAD~1) (other text): Same title"
        says "repeated-title-$command-unreleased" \
            "commit $(id "$repo" HEAD~1): title already present in [Unreleased] (docs/CHANGELOG.md:6): Old entry"
    done
    rc=0
    bash "$gather" --root "$repo" check > "$tmp/out" 2> "$tmp/err" || rc=$?
    exits repeated-title-fails-check 1
    # The way on in the guide: keep the corrected text, delete the other one.
    rm "$repo/docs/changelog.d/0001-$(id "$repo" HEAD~1).md"
    rc=0
    bash "$gather" --root "$repo" check > "$tmp/out" 2> "$tmp/err" || rc=$?
    exits repeated-title-decided 0

    # --- Breaking commits without a breaking entry ------------------------------
    repo="$tmp/work-marks"
    rm -rf "$repo"
    cp -R "$marks" "$repo"
    for command in list write; do
        run "$repo" "$command" "$range"
        exits "breaking-$command" 0
        for text in 5:"feat!: plain block" 4:"chore: footer" 3:"Squash (#1)"; do
            says "breaking-$command-warns" \
                "commit $(id "$repo" "HEAD~${text%%:*}"): warning: marked as breaking, but it has no \"Changelog (breaking):\" block"
            says "breaking-$command-subject" "${text#*:}"
        done
        says "breaking-$command-count" "breaking commits without a breaking entry: 3"
        bad=0
        [ "$(grep -c ': warning: marked as breaking' "$tmp/err")" -eq 3 ] || bad=1
        verdict "breaking-$command-no-others" "$bad" "$(cat "$tmp/err")"
    done
    run "$repo" missing "$range"
    exits breaking-missing 0
    cat > "$tmp/want-missing" <<EOF
$(id "$repo" HEAD~5) feat!: plain block [breaking, but no breaking entry]
$(id "$repo" HEAD~4) chore: footer [breaking, but no breaking entry]
$(id "$repo" HEAD~3) Squash (#1) [breaking, but no breaking entry]
EOF
    same breaking-missing-commits "$tmp/want-missing" "$tmp/out"

    # --- The same bullet in several commits ------------------------------------
    repo="$tmp/work-bullets"
    rm -rf "$repo"
    cp -R "$bullets" "$repo"
    for command in list write; do
        run "$repo" "$command" "$range"
        exits "bullets-$command" 0
        says "bullets-$command-same" \
            "commit $(id "$repo" HEAD~1): title already used by commit $(id "$repo" HEAD~2) (same text): Fixed the Dependabot"
        says "bullets-$command-rewrapped" \
            "commit $(id "$repo" HEAD): title already used by commit $(id "$repo" HEAD~1) (same text, other line breaks or spaces): Fixed the Dependabot configuration,"
        says "bullets-$command-other" \
            "commit $(id "$repo" HEAD): title already used by commit $(id "$repo" HEAD~1) (other text): The Cortex-M4"
        says "bullets-$command-count" "repeated in the range: 3;"
    done
    # Nothing is dropped.
    bad=0
    [ "$(cat "$repo"/docs/changelog.d/0*.md | grep -c '^- ')" -eq 6 ] || bad=1
    verdict bullets-all-written "$bad" "$(cat "$repo"/docs/changelog.d/0*.md)"

    # --- [Unreleased] and the range are reported apart --------------------------
    run "$prefixed" list "$range"
    exits prefixed-exit 0
    says prefixed-unreleased-entry \
        "commit $(id "$prefixed" HEAD~1): title already present in [Unreleased] (docs/CHANGELOG.md:6): Old entry"
    says prefixed-in-the-changelog \
        "commit $(id "$prefixed" HEAD~1): title already present in [Unreleased] (docs/CHANGELOG.md:9): Old fix"
    says prefixed-in-the-range \
        "commit $(id "$prefixed" HEAD): title already used by commit $(id "$prefixed" HEAD~1) (other text): Twice"
    says prefixed-count-range "repeated in the range: 1;"
    says prefixed-count-unreleased "already in [Unreleased]: 2; each is a double or a correction"

    # --- "git cherry-pick -x" --------------------------------------------------
    run "$picked" list "$range"
    exits picked-exit 0
    grep -e '^- ' -e '^  ' "$tmp/out" > "$tmp/lines" || true
    same picked-entries "$tmp/want-picked" "$tmp/lines"
    printf 'commits: 3, entries: 3\n' > "$tmp/want-err"
    same picked-no-fault-or-note "$tmp/want-err" "$tmp/err"

    # --- Messages from the history ---------------------------------------------
    repo="$tmp/work-samples"
    rm -rf "$repo"
    cp -R "$samples" "$repo"
    run "$repo" list "$range"
    exits samples-list 0
    sed '/^commit /d' "$tmp/out" > "$tmp/lines"
    same samples-entries "$tmp/want-samples" "$tmp/lines"
    says samples-replaced-entry \
        "commit $(id "$repo" HEAD~2): title already used by commit $(id "$repo" HEAD~3) (other text): Means of finite"
    # The changed title is not seen as a repeat; a person has to.
    says samples-changed-title "repeated in the range: 1;"
    run "$repo" missing "$range"
    exits samples-missing 0
    printf '%s perf: skip the pixel search on an axis wider than f32::MAX\n' "$(id "$repo" HEAD)" > "$tmp/want-missing"
    same samples-prose-is-no-entry "$tmp/want-missing" "$tmp/out"

    # --- A block without a bullet ----------------------------------------------
    repo="$tmp/work-faulty"
    rm -rf "$repo"
    cp -R "$faulty" "$repo"
    for command in list missing write; do
        run "$repo" "$command" "$range"
        exits "no-bullet-$command" 1
        says "no-bullet-$command-commit" "commit $(id "$repo" HEAD~1): a Changelog block does not start with a bullet"
    done
    same no-bullet-writes-nothing "$faulty/docs" "$repo/docs"
    # The way on in the guide: two runs around the commit.
    run "$repo" write "v0.1.0..HEAD~1^"
    exits around-the-fault-first 0
    run "$repo" write "HEAD~1..HEAD"
    exits around-the-fault-second 0
    printf '%s\n' "0001-$(id "$repo" HEAD~2).md" "0002-$(id "$repo" HEAD).md" README.md > "$tmp/want-names"
    (cd "$repo/docs/changelog.d" && LC_ALL=C ls) > "$tmp/names"
    same around-the-fault-numbers "$tmp/want-names" "$tmp/names"

    # Other faults, each in a commit of its own.
    fault_case empty-block 'Changelog:\n\nCo-Authored-By: A <a@example.com>\n' "does not start with a bullet"
    fault_case block-at-the-end 'Changelog:\n' "no bullet below the line"
    fault_case text-on-the-line 'Changelog: some text\n' "no bullet below the line"
    fault_case unknown-kind 'Changelog (Fixed):\n- Text.\n' "unknown kind of block"
    fault_case empty-bullet 'Changelog:\n- One.\n-\n' "empty bullet"

    # Text that cannot belong to an entry is not left out silently.
    repo="$tmp/work-note"
    rm -rf "$repo"
    cp -R "$twice" "$repo"
    printf 'fix: x\n\nChangelog:\n- One.\n\nMore text.\n' | commit "$repo"
    run "$repo" list HEAD~1..HEAD
    exits left-out-text 0
    says left-out-text-note "text after the entries is left out: More text."

    # --- Ranges ----------------------------------------------------------------
    run "$rules" list HEAD..HEAD
    exits empty-range 0
    says empty-range-text "no commits in HEAD..HEAD"
    run "$rules" list v9.9.9..HEAD
    exits unknown-range 1
    run "$rules" list
    exits range-is-required 2
    run "$rules" --help
    exits help-exit 0
    bad=0
    grep -q -e BASH_VERSINFO -e '^set ' "$tmp/out" && bad=1
    verdict help-is-the-header-only "$bad" "$(cat "$tmp/out")"
    run "$rules" list "--output=$tmp/ran-option"
    exits option-as-range 2
}

fault_case() { # NAME BLOCK MESSAGE
    local repo="$tmp/work-fault"
    rm -rf "$repo"
    cp -R "$twice" "$repo"
    # shellcheck disable=SC2059  # BLOCK is a format of this file
    { printf 'fix: x\n\n'; printf "$2"; } | commit "$repo"
    run "$repo" write HEAD~1..HEAD
    exits "$1-exit" 1
    says "$1-text" "commit $(id "$repo" HEAD): "
    says "$1-text" "$3"
    same "$1-writes-nothing" "$twice/docs" "$repo/docs"
}

# --- Run the cases with every awk --------------------------------------------
path="$PATH"
tried=0
for awk_name in gawk mawk busybox original-awk; do
    program="$(command -v "$awk_name")" || { echo "skip $awk_name: not installed"; continue; }
    if [ "$awk_name" = busybox ] && ! busybox awk 'BEGIN { exit 0 }' 2> /dev/null; then
        echo "skip busybox: it has no awk"
        continue
    fi
    mkdir "$tmp/bin-$awk_name"
    ln -s "$program" "$tmp/bin-$awk_name/awk"
    PATH="$tmp/bin-$awk_name:$path"
    all_cases
    tried=$((tried + 1))
done
PATH="$path"
if [ "$tried" -eq 0 ]; then
    awk_name="awk"
    all_cases
fi

echo
if [ "$fails" -gt 0 ]; then
    echo "$fails test(s) failed"
    exit 1
fi
echo "all tests passed"
