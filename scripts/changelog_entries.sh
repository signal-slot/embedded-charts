#!/usr/bin/env bash
# Collects the changelog entries from the commit messages of a range, for a
# release.
#
# Usage: scripts/changelog_entries.sh [--no-ids]
#        scripts/changelog_entries.sh [--no-ids] START
#        scripts/changelog_entries.sh [--no-ids] FROM..TO
#        scripts/changelog_entries.sh [--no-ids] FROM TO
#
# Without a start, it is the last release tag (v*) that HEAD contains. START is
# short for START..HEAD, and FROM TO is the same as FROM..TO. The range holds what `git log FROM..TO` lists,
# so the start commit itself is left out. Run it in the repository whose history
# is to be read. It changes no file.
#
# Choosing the start commit: it is the commit of the previous release. With a
# release tag, that is the tag, which is the default. Without one, take the
# first commit that this prints, with the previous version filled in:
#
#   git log --reverse --format='%h %ad %s' -G'^version = "0.4.0"' -- Cargo.toml
#
# Commits from before the entries moved into commit messages hold none; they
# edited docs/CHANGELOG.md themselves and are listed as such.
#
# An entry starts at a line that is exactly "Changelog:" or
# "Changelog (breaking):" and holds Markdown bullets. It ends at the next such
# line, at the trailers (Co-Authored-By: and the like), at the "* " line with
# which a squash merge starts the next commit (after a blank line, in an entry
# of "- " bullets) or with the message. The
# lines that git adds there ("(cherry picked from commit ...)", "---------",
# "# Conflicts:") are left out too. Markers, trailers and revert lines in a
# code block are not read.
#
# A marker with its text on the same line, as in "Changelog (breaking): text", is
# not read; a warning names the commit. The subject, lines in a code block and
# indented lines of an entry are not meant here.
#
# Known limits of telling a trailer from the text of an entry:
#  - A "Word-word:" line that is the last line of an entry after a blank line,
#    or a last line that starts "Fixes:" (also Closes:, Resolves:, Refs:,
#    Link:, Cc:, Bug:), is read as a trailer and left out. The latter is named in
#    a warning when it stands right below the text of the entry.
#  - A "Word-word:" trailer that does not end in "-by:" or "-Id:" and stands
#    right below the last bullet, with no blank line, stays in the entry.
#
# The messages of merge commits are not read.
#
# A revert is a line "This reverts commit ID" of git, with the full id, or a
# whole line "Reverts FROM..TO", which may end in a note in parentheses and a
# full stop. FROM and TO are ids of 7 digits or more, and the reverted commits
# are those of `git log FROM..TO`.
#
# Entries go to stdout as Markdown: the breaking ones first, then the others by
# the commit type of the subject, the oldest first. The comment above each entry
# names its commits; --no-ids leaves the comments out. A bullet is printed once,
# however many commits hold it; two bullets are the same if all their lines are,
# continuation and nested lines included. If one of those commits has it as
# breaking, it is printed among the breaking ones.
# A commit type other than feat, fix and perf is printed as "Changed".
#
# stderr gets warnings (a marker without a bullet or one that is not read, a
# line right below an entry that is left out as a trailer, a breaking commit
# without a breaking entry, a reverted commit whose entry is still listed,
# a reverted range that cannot be resolved or holds no commit, swapped range
# ends) and the commits that changed
# docs/CHANGELOG.md themselves, whose lines are already in the file. A breaking
# commit among these that has no breaking entry gets no warning; the list marks
# it as "(breaking commit)" instead. Warnings do not change the exit status: 0,
# also without any entry, 1 for an invalid range or a shallow clone that cuts it
# off and 2 for wrong usage.

set -euo pipefail

# Treat commit messages as bytes, whatever the caller's locale is.
export LC_ALL=C

usage() {
  echo "usage: $0 [--no-ids] [START | FROM..TO | FROM TO]" >&2
  exit 2
}

die() {
  printf 'changelog_entries: %s\n' "$1" >&2
  exit 1
}

ids=1
if [ "${1:-}" = --no-ids ]; then
  ids=0
  shift
fi
[ "$#" -le 2 ] || usage
for argument in "$@"; do
  case $argument in
    '' | -*) usage ;;
  esac
done
if [ "$#" -eq 2 ]; then
  set -- "$1..$2"
elif [ "$#" -eq 0 ]; then
  git rev-parse --git-dir > /dev/null 2>&1 || die "not in a git repository"
  tag=$(git describe --tags --abbrev=0 --match 'v[0-9]*' HEAD 2> /dev/null) ||
    die "no release tag found; fetch the tags or give the start commit"
  set -- "$tag"
fi
range=$1
case $range in
  *...*) die "invalid range '$range': use FROM..TO, not three dots" ;;
  *..*)
    from=${range%%..*}
    to=${range#*..}
    ;;
  *)
    from=$range
    to=HEAD
    ;;
esac

git rev-parse --git-dir > /dev/null 2>&1 || die "not in a git repository"

# Prints the commit that $1 names; an empty name is HEAD, as in git.
resolve() {
  git rev-parse --verify --quiet --end-of-options "${1:-HEAD}^{commit}" ||
    die "invalid range '$range': '${1:-HEAD}' is not a commit"
}

from_id=$(resolve "$from")
to_id=$(resolve "$to")

if [ "$from_id" != "$to_id" ] && git merge-base --is-ancestor "$to_id" "$from_id"; then
  echo "changelog_entries: warning: '$range' lists nothing, its end is older than its start" >&2
fi

work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT

git rev-list --reverse --topo-order --parents "$from_id..$to_id" > "$work/commits"

# A shallow clone lists only a part of a range that reaches its boundary.
if [ "$(git rev-parse --is-shallow-repository)" = true ]; then
  git rev-list "$from_id..$to_id" > "$work/ids"
  if grep -qxFf "$(git rev-parse --git-path shallow)" "$work/ids"; then
    die "shallow clone: the history of '$range' is cut off; run git fetch --unshallow"
  fi
fi

# For each commit a line "=ID" and, unless it is a merge, the lines of its
# message behind ">".
: > "$work/messages"
: > "$work/edited"
: > "$work/breaking"
while read -r commit _ second; do
  format='%h %H%n%B'
  [ -z "$second" ] || format='%h %H'
  git log -1 --no-show-signature --encoding=UTF-8 --format="$format" "$commit" -- |
    sed -e '1s/^/=/' -e '1!s/^/>/' >> "$work/messages"
  # A line "E" if the commit changed the changelog.
  # --cc shows a merge only where it differs from all of its parents.
  git diff-tree --cc -p --root --no-commit-id "$commit" -- ':(top)docs/CHANGELOG.md' > "$work/diff"
  if grep -q '^@@' "$work/diff"; then
    git log -1 --no-show-signature --encoding=UTF-8 --format='  %h %s' "$commit" -- |
      tr -d '\000-\010\013-\037\177' >> "$work/edited"
    echo E >> "$work/messages"
  fi
done < "$work/commits"

# awk writes to $work/breaking the ids of the commits to mark in that list.
breaking_list="$work/breaking" awk -v ids="$ids" '
  function warn(text) {
    print "changelog_entries: warning: commit " id " " text > "/dev/stderr"
  }

  function blank(text) { return text ~ /^[ \t]*$/ }

  # Never text of an entry.
  function trailer(text) {
    return text ~ /^[A-Za-z]+(-[A-Za-z]+)*-([Bb]y|I[Dd]):[ \t]/ ||
      text ~ /^BREAKING[ -]CHANGE(:|$)/ ||
      text ~ /^\(cherry picked from commit [0-9a-f]+\)$/ ||
      text ~ /^🤖 Generated with /
  }

  function footer_name(text) {
    return text ~ /^(Fixes|Closes|Resolves|Refs|Link|Cc|Bug):[ \t]/
  }

  # A trailer only among the closing lines of an entry.
  function footer(text) {
    return trailer(text) || footer_name(text) ||
      text ~ /^[A-Z][A-Za-z0-9]*(-[A-Za-z0-9]+)+:[ \t]/
  }

  # The last line of the entry before its closing trailers.
  function closing(first, last,    i, end) {
    end = last
    for (i = last; i >= first; i--) {
      if (i in fenced)
        break
      if (blank(line[i]) || line[i] ~ /^([ \t]|#\t)/)
        continue
      if (line[i] == "---------" || line[i] == "# Conflicts:") {
        end = i - 1
        continue
      }
      if (!footer(line[i]))
        break
      # "Built-in: ..." right below a bullet continues that bullet.
      if (!trailer(line[i]) && !footer_name(line[i]) && i > first &&
          !blank(line[i - 1]) && !footer(line[i - 1]))
        break
      end = i - 1
    }
    return end
  }

  # Marks the lines of closed code blocks, and in "opening" their first lines.
  function fences(    i, j, k, open, close_) {
    split("", fenced)
    split("", opening)
    for (i = 1; i <= lines; i++) {
      if (!match(line[i], /^[ \t]*([-*+][ \t]+)?(```+|~~~+)/))
        continue
      open = substr(line[i], 1, RLENGTH)
      if (open ~ /`/ && substr(line[i], RLENGTH + 1) ~ /`/)
        continue
      sub(/^[ \t]*([-*+][ \t]+)?/, "", open)
      for (j = i + 1; j <= lines; j++) {
        close_ = line[j]
        sub(/^[ \t]*/, "", close_)
        if (index(close_, open) == 1 && close_ ~ /^(`+|~+)$/) {
          opening[i] = 1
          for (k = i; k <= j; k++)
            fenced[k] = 1
          i = j
          break
        }
      }
    }
  }

  # Warns about a line that was probably meant as a marker. "open" says that the
  # line is in an entry, where an indented line is its text.
  function near_miss(i, open,    low, j) {
    low = tolower(line[i])
    # The text on the line of the marker.
    if (i > 1 && !(open && line[i] ~ /^[ \t]/) &&
        low ~ /^[ \t]*(#+ )?[*_]*changelog ?(\(breaking( change)?\))? ?[*_]* ?:[*_]*[ \t]*[^ \t*_]/) {
      warn("has a line \"" line[i] "\" that is not read as a marker")
      return
    }
    if (low !~ /^(#+ )?[*_]*changelog ?(\(breaking( change)?\))? ?[*_]*:?[*_]*$/ &&
        low !~ /^[ \t]+changelog ?\(breaking/ &&
        line[i] !~ /^    Changelog:$/)
      return
    for (j = i + 1; j <= lines && blank(line[j]); j++)
      ;
    if (j <= lines && line[j] ~ /^[ \t]*[-*+][ \t]/)
      warn("has a line \"" line[i] "\" that is not read as a marker")
  }

  # The indent of a line that starts a bullet, or -1 for any other line.
  function indent(text) {
    if (text !~ /^ ? ? ?[-*+][ \t]+[^ \t]/)
      return -1
    match(text, /^ */)
    return RLENGTH
  }

  # Stores the bullet that runs from line "first" to line "last".
  function store_bullet(first, last, breaking,    i, text, gap) {
    gap = blank(line[first - 1])
    while (blank(line[last]))
      last--
    text = line[first]
    for (i = first + 1; i <= last; i++)
      text = text "\n" line[i]
    if (!(text in seen)) {
      seen[text] = ++count
      entry[count] = text
      group[count] = type
      spaced[count] = gap
    }
    i = seen[text]
    if (breaking)
      group[i] = "breaking"
    if (!((i, id) in named)) {
      named[i, id] = 1
      commits[i] = commits[i] (commits[i] == "" ? "" : " ") id
    }
  }

  # Stores the entry that runs from line "first" to line "last".
  function store(first, last, breaking,    i, start, marker, dropped, end, top, depth) {
    marker = breaking ? "Changelog (breaking):" : "Changelog:"
    end = closing(first, last)
    # Right below the text of the entry, it may be its last line, wrapped.
    if (end < last && end >= first && !blank(line[end]) && footer_name(line[end + 1]))
      warn("has a line \"" line[end + 1] "\" that is left out of the entry as a trailer")
    last = end
    for (i = first; i <= last; i++) {
      if (indent(line[i]) >= 0) {
        start = i
        break
      }
      if (!blank(line[i]))
        dropped = 1
    }
    if (!start) {
      warn("has a \"" marker "\" line without any bullet")
      return
    }
    if (dropped)
      warn("has text between \"" marker "\" and the first bullet, which is left out")
    # The next commit of a squash merge is not part of the entry.
    for (i = start + 1; i <= last; i++) {
      if (line[start] ~ /^ *-/ && !(i in fenced) && line[i] ~ /^\* / && blank(line[i - 1])) {
        last = i - 1
        break
      }
    }

    if (breaking)
      has_breaking = 1
    listed[full] = id
    # A bullet ends where the next one starts that is not nested in it.
    top = indent(line[start])
    for (i = start + 1; i <= last; i++) {
      depth = indent(line[i])
      if (depth < 0 || depth > top || ((i in fenced) && !(i in opening)))
        continue
      store_bullet(start, i - 1, breaking)
      start = i
    }
    store_bullet(start, last, breaking)
  }

  function reverted(target) {
    if (target in listed)
      warn("reverts commit " listed[target] ", whose entry is still listed")
  }

  # Reverts every commit of "range", which is FROM..TO in commit ids only, so it
  # is safe to pass to the shell.
  function reverted_range(range,    command, text, i, n, targets, resolved) {
    command = "git rev-list --reverse --topo-order " range " -- 2> /dev/null && echo end"
    while ((command | getline text) > 0) {
      if (text == "end")
        resolved = 1
      else
        targets[++n] = text
    }
    close(command)
    if (!resolved)
      warn("reverts the range " range ", which cannot be resolved")
    else if (!n)
      warn("reverts the range " range ", which holds no commit")
    else
      for (i = 1; i <= n; i++)
        reverted(targets[i])
  }

  # Reads the message of one commit.
  function finish(    i, open, first, breaking, bang, footer_seen, target, dots) {
    # A merge commit has no lines.
    if (id == "" || !lines)
      return
    type = "other"
    if (line[1] ~ /^[A-Za-z]+(\([^)]*\))?!?:/) {
      i = line[1]
      sub(/[(!:].*/, "", i)
      i = tolower(i)
      if (i == "feat" || i == "fix" || i == "perf")
        type = i
    }
    bang = line[1] ~ /^[A-Za-z]+(\([^)]*\))?!:/
    has_breaking = 0

    fences()
    for (i = 1; i <= lines; i++) {
      if (line[i] == "Changelog:" || line[i] == "Changelog (breaking):") {
        if (i in fenced) {
          warn("has a \"" line[i] "\" line in a code block, which is not read")
          continue
        }
        if (open)
          store(first, i - 1, breaking)
        open = 1
        first = i + 1
        breaking = (line[i] != "Changelog:")
        continue
      }
      if (!(i in fenced))
        near_miss(i, open)
      if (!(i in fenced) && line[i] ~ /^This reverts commit [0-9a-f]+/) {
        target = line[i]
        sub(/^This reverts commit /, "", target)
        sub(/[^0-9a-f].*/, "", target)
        reverted(target)
      }
      # The whole line, so that a sentence with the word is not one.
      if (!(i in fenced) && line[i] ~ /^Reverts [0-9a-f]+\.\.[0-9a-f]+( \([^()]*\))?\.?$/) {
        target = line[i]
        sub(/^Reverts /, "", target)
        sub(/ .*/, "", target)
        sub(/\.$/, "", target)
        # Shorter runs of hex digits can be words, as in "added..faded".
        dots = index(target, "..")
        if (dots > 7 && length(target) - dots - 1 >= 7)
          reverted_range(target)
      }
      if (!(i in fenced) && line[i] ~ /^BREAKING[ -]CHANGE(:|$)/)
        footer_seen = 1
      if (open && !(i in fenced) && trailer(line[i])) {
        store(first, i - 1, breaking)
        open = 0
      }
    }
    if (open)
      store(first, lines, breaking)

    if (!has_breaking && (bang || footer_seen)) {
      # A commit that changed the changelog had to put its entry there.
      if (edited)
        print id > ENVIRON["breaking_list"]
      else
        warn("is marked as breaking but has no \"Changelog (breaking):\" entry")
    }
  }

  # Prints the entries of one group.
  function section(name, title,    i, any, above) {
    for (i = 1; i <= count; i++) {
      if (group[i] != name)
        continue
      if (!any) {
        above = ""
        if (printed++)
          print ""
        print "### " title
        print ""
        any = 1
      }
      # One comment above the bullets that follow each other from the same commits.
      if (ids && commits[i] != above)
        print "<!-- commits: " commits[i] " -->"
      else if (above != "" && spaced[i])
        print ""
      above = commits[i]
      print entry[i]
    }
  }

  /^=/ { finish(); id = substr($1, 2); full = $2; lines = 0; edited = 0; next }
  /^E$/ { edited = 1; next }
  {
    text = substr($0, 2)
    # No control characters in what reaches the terminal.
    gsub(/[\001-\010\013-\037\177]/, "", text)
    sub(/[ \t]+$/, "", text)
    line[++lines] = text
  }

  END {
    finish()
    section("breaking", "Breaking changes")
    section("feat", "Added")
    section("fix", "Fixed")
    section("perf", "Performance")
    section("other", "Changed")
    if (!count)
      print "changelog_entries: no changelog entries in this range" > "/dev/stderr"
  }
' "$work/messages"

if [ -s "$work/edited" ]; then
  {
    echo "changelog_entries: these commits changed docs/CHANGELOG.md themselves; their lines are already in the file:"
    awk 'FILENAME == ARGV[1] { breaking[$1] = 1; next }
      { print $0 ($1 in breaking ? " (breaking commit)" : "") }' "$work/breaking" "$work/edited"
  } >&2
fi
