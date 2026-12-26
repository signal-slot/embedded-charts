# Changelog fragments

A fragment is a small file with the changelog entries of one change.
Before a release, a script gathers all fragments into [docs/CHANGELOG.md](../CHANGELOG.md).
Two changes that each bring their own fragment do not conflict with each other.

**Which rule is in force:** the present project convention is a line in `docs/CHANGELOG.md` for every user-visible change.
It stays in force until the maintainers change it.
Until then, use a fragment only if a maintainer asks for one.

## Write a fragment

Create one file per change: `docs/changelog.d/<slug>.md`.

- Take the slug from the name of your branch or work item, so that no other change uses the same file.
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
- The script copies an entry byte for byte. It drops only the blank lines after an entry.
- Links are not changed. Write a relative link as it must be in `docs/CHANGELOG.md`, so relative to `docs/`.
- End lines with LF, not CR LF.

### Titles

The title of an entry is the bold text at its start.
A prefix such as `perf: ` before the bold text does not count.
If the entry does not start with bold text, or the bold text does not end on the first line, the whole first line is the title.
A `.` or `:` at the end of the title and the amount of white space do not count.

A title must be new. It must not be the title of an entry in `[Unreleased]` or of another fragment entry.
Titles that already occur twice in `docs/CHANGELOG.md` are not a fault.

### Breaking changes

[docs/POLICY.md](../POLICY.md) requires every breaking change under "Breaking changes" in the `[Unreleased]` section of the changelog.
Put such a change under `### Breaking changes` in your fragment.
`assemble` moves the entry to exactly that place, so the rule is met once the fragments are gathered.
Therefore gather the fragments before every release. Until then, `preview` shows the full list of breaking changes.

## Correct an entry

- **The entry is still a fragment:** edit that fragment. To remove the entry, delete it there. Delete the file if no entry is left.
- **The entry is already in `docs/CHANGELOG.md`:** edit or remove it there directly. Do not write a fragment for the correction.

## Commands

```bash
scripts/changelog_fragments.sh check
scripts/changelog_fragments.sh preview
scripts/changelog_fragments.sh assemble
```

- `check` validates all fragments. It prints every fault as `file:line: message`. Run it before you commit a fragment.
- `preview` prints the `[Unreleased]` section as it will be after gathering. It changes nothing.
- `assemble` is for the person who prepares a release. It first runs the checks. Then it adds the entries to `[Unreleased]` and removes the fragments. Review the result with `git diff` and commit it.

`--root DIR` before the command makes the script work on another copy of the repository.
The exit status is 0 for success, 1 for a fault or a failure, and 2 for wrong usage.

`assemble` adds entries at the end of their section. It sorts them by file name in byte order, and keeps their order within a file.
It creates a missing section at its place in the list above. It changes no existing line.
Without fragments it does nothing, so you can run it again.

### After a kill

If `assemble` fails, or is stopped with Ctrl-C, it puts all files back.
It cannot do that after `kill -9` or a power loss. Then a directory `docs/.changelog-fragments.XXXXXX` can be left.

1. Look for a directory `before` in it. It holds the changelog and the fragments as they were.
2. If `before` exists, copy its content back: `cp -Rp docs/.changelog-fragments.XXXXXX/before/. docs/`. If it does not exist, copy nothing: either no file was changed yet, or the gathering was complete.
3. Delete the directory `docs/.changelog-fragments.XXXXXX`.
4. Look at `git status`, and run `assemble` again if fragments are left.
