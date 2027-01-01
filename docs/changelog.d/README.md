# Changelog fragments

A fragment is a small file with the changelog entries of one change.
Before a release, a script can gather fragments into [docs/CHANGELOG.md](../CHANGELOG.md).

**Which rule is in force:** a change does not edit `docs/CHANGELOG.md`, and normally it adds no fragment.
Its entry is in the commit message; see [Changelog entries](../CONTRIBUTING.md#changelog-entries).
Use a fragment only if a maintainer asks for one.
`scripts/changelog_entries.sh` collects these entries at release time, in [release step 3](../CONTRIBUTING.md#-release-process).
The person who prepares a release may instead make fragments from the commit messages on the release branch, review them, and gather them.
So fragments exist only for a short time, as the step in which a person can correct the entries.

## Write the entry in the commit message

Put the entry at the end of the message body, before the trailers.
Two scripts read it: `scripts/changelog_entries.sh` in [release step 3](../CONTRIBUTING.md#-release-process), and `scripts/changelog_from_commits.sh`, which [makes fragments](#make-fragments-from-commit-messages).

```text
fix: draw a pie slice of 0 degrees as nothing

Changelog:
- **Pie charts draw a slice of 0 degrees as nothing.** Before, it was drawn as a full circle.

Co-Authored-By: A Name <name@example.com>
```

- For a breaking change, write `Changelog (breaking):` instead of `Changelog:`. A message can have both blocks.
- Below that line, write only Markdown bullets, in the style described under [Entries](#entries).
- Write that line exactly so, at the start of the line. Neither script reads a block whose line has other capitals or spaces in front. `changelog_from_commits.sh` warns of it.
- Start the bullets below that line. Neither script reads `Changelog: text` on one line: `changelog_entries.sh` warns of it, and for `changelog_from_commits.sh` it is a fault.
- Do not start a line of ordinary text with `Changelog:`. The scripts take it for the line that starts a block.
- The commit type gives the section: `feat` Added, `fix` Fixed, `perf` Performance, any other type Changed. For `docs`, `changelog_from_commits.sh` uses Documentation, and `changelog_entries.sh` uses Changed.
- For `changelog_from_commits.sh`, you can choose another section at the end of the bold title: `- **Title (Security):** text`. It takes the name out of the title. `changelog_entries.sh` leaves the name there and does not move the entry.
- A breaking entry always goes to "Breaking changes".
- If you want a heading of your own, make it the bold title of an entry in one of the seven [sections](#sections).

## Make fragments from commit messages

These steps are for correcting the entries as fragments. [Release step 3](../CONTRIBUTING.md#-release-process) normally copies the output of `scripts/changelog_entries.sh` instead. Use only one of the two ways.

Work on the release branch, in a clone with the full history and the tags. Replace `v0.4.0` by the tag of the last release.
If the clone does not have that tag, run `git fetch --tags`. If the tag still does not exist, use the id of the release commit instead.

1. `scripts/changelog_from_commits.sh missing v0.4.0..HEAD` prints the `feat`, `fix`, `perf` and breaking commits without an entry. Decide for each whether users must know of it. If so, write a fragment for it by hand. Commits from before this rule can have their entry in `docs/CHANGELOG.md` already. It also prints the breaking commits that have entries but no breaking one.
2. `scripts/changelog_from_commits.sh write v0.4.0..HEAD` writes one fragment for each commit with an entry. It never overwrites a fragment, and it commits nothing. If a commit of the range already has a fragment, it writes none.
3. Read all fragments and correct them: the section, the text, and entries of commits that were reverted later. Move a breaking entry to `### Breaking changes` if its commit had only a plain `Changelog:` block. The script warns of such commits and of [reverted commits](#reverted-commits).
   Remove bullets about internal tools or tests only, as [release step 3](../CONTRIBUTING.md#-release-process) does for the other way. A bullet that is an instruction, to correct or drop an older entry, you carry out by hand and then remove.
4. `scripts/changelog_fragments.sh check`, then `preview`, then `assemble`.
5. Review `docs/CHANGELOG.md` with `git diff`. Check that `### Breaking changes` is the first subsection of `[Unreleased]`, as [release step 3](../CONTRIBUTING.md#-release-process) asks: `assemble` does not move headings that are already there. Then commit the file.

`list` instead of `write` only prints the entries. `--help` prints all rules of the script.

**If a title or text occurs twice**, `list` and `write` report it, and `write` still writes every entry. `check` fails on a repeated title until you decide.

- Two commits of the range have it. The report names both, and says whether the text is the same or other. Normally keep the text of the later commit, and delete the other entry from its fragment. If they are two different changes, give one of them a new title.
- The same text with other line breaks can get another title, if it has no bold title. `list` and `write` report it, and `check` refuses it, so delete one of them.
- The title is already in `[Unreleased]`. The entry is a double, or it corrects the entry there. Delete a double from its fragment. For a correction, see [Correct an entry](#correct-an-entry).

Bullets after other text below a block are not entries. The script names each one in a note; check that none of them is missing.

**The reports do not find everything, so read all fragments:**

- A later commit can replace an earlier entry under a changed title. For example, "… does less work" can become "… does less work on ordinary data". Keep only the later one.
- A bullet that only tells how to change another entry, such as "In the entry X, drop these words", is not an entry. It is an instruction for the person who prepares the release, who carries it out and deletes the bullet.

### Reverted commits

`list` and `write` warn if a commit of the range reverts another one of the range that has an entry. They read git's line `This reverts commit <id>` and a line `Reverts <from>..<to>`, outside code blocks.
The warning names both commits. The entry stays, and the exit status does not change, because the change may have been applied again later.
Check whether the change is in the release. If it is not, delete its entry from its fragment. If it was applied again, keep one entry for it.
A warning that a range cannot be resolved or holds no commit means that you check by hand what was reverted.
A revert that is worded in another way gets no warning.

**If a block is faulty**, for example without a bullet, or with a bullet after a trailer or a `---` line, the script names the commit, and `write` writes nothing. Run `write` on each part of the range between the faulty commits, the oldest part first, and write the fragment of each faulty commit by hand. For two faulty commits, `<first>` being the older one:

```bash
scripts/changelog_from_commits.sh write 'v0.4.0..<first>^'
scripts/changelog_from_commits.sh write '<first>..<second>^'
scripts/changelog_from_commits.sh write '<second>..HEAD'
```

With one faulty commit, these are two runs. A part without an entry writes nothing. A run warns of a revert only if both commits are in its part, so run `list` on the whole range for the warnings; it prints them also when it reports faults.

### Special cases

- **Commits merged after `[Unreleased]` was renamed to the version:** run `write` for the new commits only, from the last commit that you gathered to `HEAD`. Run `assemble`. Then move these entries by hand from `[Unreleased]` into the section of the version, before you set the tag.
- **A patch release from an old tag:** copy its entries into `docs/CHANGELOG.md` on `main`. They must not be listed again at the next release, although their commits have them. `check` refuses an entry whose whole text stands in a released section. Delete it from the fragments.
- **The first release under this rule:** some entries can be both in `docs/CHANGELOG.md` and in a commit message, because older branches still edited the file. Delete such a double from the fragments. The text or the title can differ a little, so compare them yourself.

## The format of a fragment

There is one file per change: `docs/changelog.d/<slug>.md`. Two changes never use the same file.

- `changelog_from_commits.sh` makes the slug from a number and the commit id, for example `0007-39859ef8d71a.md`. The numbers follow the order of the commits.
- If you write a fragment by hand, take the slug from the name of the branch or work item, so that it is unique.
- Use only lower-case ASCII letters, digits and hyphens. Start with a letter or a digit.
- This `README.md` is the guide and not a fragment. Keep no other files here.

A fragment looks like this:

```markdown
### Fixed
- **Pie charts draw a slice of 0 degrees as nothing.** Before, it was drawn as a full circle.
- **Long labels are cut at a character boundary.** Details can follow in nested bullets:
  - the axis labels;
  - the legend labels.

  An indented paragraph after a blank line also belongs to the entry.

### Performance
- **Pie charts need 200 bytes less stack.** The pixels are the same.
```

### Sections

A fragment has one or more sections. Each starts with a line `### <Section>`, and `<Section>` is exactly one of these names:

1. Breaking changes
2. Added
3. Changed
4. Fixed
5. Performance
6. Documentation
7. Security

Other headings are not allowed. If you want a heading of your own, put its text into the bold title of the entry.

### Entries

- An entry starts with `- ` in column 1. Its text starts on the same line.
- It ends at the next such line or at the next heading.
- Write a bold title first and then the text: `- **Title.** Text`.
- Nested bullets, paragraphs, code blocks, links and non-ASCII text are allowed. Indent the lines after the first one by two spaces.
- Close every code block. Inside a code block, `- ` and `#` have no special meaning.
- A line that starts with three backticks counts as a code fence, however deeply it is indented, also inside an indented code block. To show such a line, do not use an indented code block. Use a fenced block, with `~~~` around the backticks.
- The script copies an entry byte for byte. It drops only the blank lines after an entry.
- Links are not changed. Write a relative link as it must be in `docs/CHANGELOG.md`, so relative to `docs/`.
- End lines with LF, not CR LF. Save the file without a byte order mark.
- Close every HTML comment in the entry that opens it.
- Do not put a line that starts with spaces and `## ` outside a code block. It is a heading in the rendered changelog.

### Titles

The title of an entry is the bold text at its start.
A prefix such as `perf: ` does not count, before the bold text or at its start.
If the entry does not start with bold text, or the bold text does not end on the first line, the whole first line is the title.
A `.` or `:` at the end of the title and the amount of white space do not count.

The title must say what changed. Do not use only a label such as `**Box plot:**`; write `**Box plot: a NaN median draws nothing.**`.

`changelog_from_commits.sh` writes a bold title that goes over several lines on one line.

A title must be new. It must not be the title of an entry in `[Unreleased]` or of another fragment entry.
For an entry without a bold title, the whole text must be new too, so other line breaks do not make it a new entry.
An HTML comment in `[Unreleased]` hides its titles; they do not count.
Titles that already occur twice in `docs/CHANGELOG.md` are not a fault.
An entry whose whole text already stands in a released section is refused, too.

### What `check` requires of the changelog

With fragments present, `check`, `preview` and `assemble` also refuse:

- a `docs/CHANGELOG.md` that is missing or empty, or has no `## [Unreleased]` heading;
- an unclosed code block or HTML comment in `[Unreleased]`;

- a `docs/CHANGELOG.md` that is not a regular file, for example a symbolic link;
- a `docs/CHANGELOG.md` with CR LF line ends;
- a heading inside an HTML comment in `[Unreleased]`.

### Breaking changes

[docs/POLICY.md](../POLICY.md) requires every breaking change under "Breaking changes" in the changelog.
In a commit message, put such a change under `Changelog (breaking):`. In a fragment, it stands under `### Breaking changes`, and `assemble` moves it under that heading in `[Unreleased]`.
So a fragment meets the rule once it is gathered.
For a release, [release step 3](../CONTRIBUTING.md#-release-process) brings the entries into the changelog; do not skip it.
`changelog_from_commits.sh list` shows the entries of the `Changelog (breaking):` blocks of a range under "Breaking changes", whether they are gathered or not. It does not move the entries of a plain block there, also when the commit is marked as breaking.

## Correct an entry

- **The entry is only in a commit message:** do not rewrite the commit. Correct the text at release time, or give the corrected text in the `Changelog:` block of a later commit. Keep the title in the later commit, so that `changelog_from_commits.sh` reports the two entries together.
- **The entry is still a fragment:** edit that fragment. To remove the entry, delete it there. Delete the file if no entry is left.
- **The entry is already in `docs/CHANGELOG.md`:** the change does not edit the file. It puts the full corrected entry, with the same title, into its commit message. On the release branch, the person who prepares the release replaces the old entry with it, and removes it from the fragment.
- **An entry in `docs/CHANGELOG.md` must only be removed:** write a bullet in the commit message that says which one. The person removes the entry, and deletes the bullet from the fragment.

## Commands

The scripts need bash 3.1 or later, git, an awk and the usual POSIX tools.
They are tested on Linux with gawk, mawk, busybox awk and one-true-awk.
They have not been run on macOS or BSD.

```bash
scripts/changelog_from_commits.sh list|missing|write <range>
scripts/changelog_fragments.sh check
scripts/changelog_fragments.sh preview
scripts/changelog_fragments.sh assemble
```

The first script is described under [Make fragments from commit messages](#make-fragments-from-commit-messages). The second one works on the fragments:

- `check` validates all fragments. It prints every fault as `file:line: message`. Run it before you commit a fragment.
- `preview` prints the `[Unreleased]` section as it will be after gathering. It changes nothing.
- `assemble` first runs the checks. Then it adds the entries to `[Unreleased]` and removes the fragments. Review the result with `git diff` and commit it.

`--root DIR` before the command makes either script work on another copy of the repository.
The exit status is 0 for success, 1 for a fault or a failure, and 2 for wrong usage.

`assemble` adds entries at the end of their section. It sorts them by file name in byte order, and keeps their order within a file.
It creates a missing section at its place in the list above. It changes no existing line.
Without fragments it does nothing, so you can run it again.

While a directory `docs/.changelog-commits.XXXXXX` or `docs/.changelog-fragments.XXXXXX/before` exists, `assemble` refuses to run. `check` and `preview` still run.

### After a kill

If `assemble` fails, or is stopped with Ctrl-C, it puts all files back.
It cannot do that after `kill -9` or a power loss. Then a directory `docs/.changelog-fragments.XXXXXX` can be left.

1. Look for a directory `before` in it. It holds the changelog and the fragments as they were.
2. If `before` exists, copy its content back: `cp -Rp docs/.changelog-fragments.XXXXXX/before/. docs/`. If it does not exist, copy nothing: either no file was changed yet, or the gathering was complete.
3. Delete the directory `docs/.changelog-fragments.XXXXXX`.
4. Look at `git status`, and run `assemble` again if fragments are left.

If `changelog_from_commits.sh write` was killed, delete the directory `docs/.changelog-commits.XXXXXX` and the new fragments, and run it again.
`write` does not check for that directory itself.
