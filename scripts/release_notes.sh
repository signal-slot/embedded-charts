#!/usr/bin/env bash
# Writes the body of a GitHub release from one version's section of the
# changelog, short enough for GitHub to accept it.
#
# Usage: scripts/release_notes.sh VERSION CHANGELOG CHANGELOG_URL [OUTPUT]
#
# The notes go to OUTPUT, or to stdout. CHANGELOG_URL is the link to the full
# changelog at the tag.
#
# Relative link targets are written for the changelog's folder, but GitHub reads
# them from the repository root in a release body. Outside code and comments
# they are turned into links to the same file at the tag.
#
# A section that fits is otherwise copied unchanged. A longer one is reordered so that
# the text above its first subsection (the highlights) stays on top and its
# "Breaking changes" subsection comes next, cut at a line boundary and ended
# with a link to the full changelog.
#
# A "##" line inside a code block or an HTML comment is not a heading, and the
# cut is never made inside one. Both are recognised only at the start of a line
# or of a list item.

set -euo pipefail

# Count and cut bytes, whatever the caller's locale is.
export LC_ALL=C

# GitHub rejects a longer body with "body is too long (maximum is 125000
# characters)". Its documentation does not state the limit or the unit, so the
# notes are measured in bytes, which are never fewer than the characters, and
# kept 1000 below it.
MAX_BYTES=124000

if [ "$#" -lt 3 ] || [ "$#" -gt 4 ]; then
  echo "usage: $0 VERSION CHANGELOG CHANGELOG_URL [OUTPUT]" >&2
  exit 2
fi
version=$1
changelog=$2
url=$3
output=${4:-}

work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
notes=$work/notes.md

# A workflow command; kept out of the notes when they go to stdout.
warn() {
  if [ -n "$output" ]; then
    echo "::warning::$1"
  else
    echo "::warning::$1" >&2
  fi
}

# awk functions that find code blocks and HTML comments. blocks(text, count)
# looks at text[1..count] and sets hidden[i] for the lines inside a block that is
# closed, and open[i] for the lines after which a block is still open.
# shellcheck disable=SC2016 # an awk program; the backticks are Markdown fences
blocks_awk='
  # Whether text opens a fence or comment; sets mark and col.
  function opens(text,   rest) {
    rest = text
    sub(/^[ \t]*/, "", rest)
    sub(/^([-*+]|[0-9]+[.)])[ \t]+/, "", rest)
    col = length(text) - length(rest)
    if (rest ~ /^<!--/) {
      mark = "-->"
      return index(substr(rest, 5), mark) == 0
    }
    if (!match(rest, /^(```+|~~~+)/))
      return 0
    mark = substr(rest, 1, RLENGTH)
    # Backticks after a backtick fence make it inline code.
    return !(mark ~ /^`/ && index(substr(rest, RLENGTH + 1), "`"))
  }

  # A fence is closed by at least as many of its own characters and no text.
  function closes(text,   rest) {
    if (mark == "-->")
      return index(text, mark) > 0
    rest = text
    sub(/^[ \t]*/, "", rest)
    if (length(text) - length(rest) > col + 3 || index(rest, mark) != 1)
      return 0
    sub(/[ \t\r]+$/, "", rest)
    gsub(substr(mark, 1, 1), "", rest)
    return rest == ""
  }

  function blocks(text, count,   i, j, k) {
    for (i = 1; i <= count; i++) {
      if (!opens(text[i]))
        continue
      for (j = i + 1; j <= count && !closes(text[j]); j++)
        ;
      if (j > count) {
        # Never closed: open to the end, but headings still count.
        for (k = i; k <= count; k++)
          open[k] = 1
        continue
      }
      for (k = i; k < j; k++) {
        open[k] = 1
        hidden[k + 1] = 1
      }
      i = j
    }
  }

  # Whether line[i] is a heading of a version or of a subsection.
  function heading(i) {
    return !(i in hidden) && line[i] ~ /^###?([ \t\r]|$)/
  }
'

# Makes the relative links of the section in $1 absolute. A target that is a
# full URL or only an anchor, or that leaves the repository, stays as it is.
absolute_links() {
  URL=$url awk "$blocks_awk"'
    BEGIN {
      # folder is where the changelog lies below root, the repository at the tag.
      root = ENVIRON["URL"]
      sub(/[^\/]*$/, "", root)
      if (match(root, /\/blob\/[^\/]+\//)) {
        folder = substr(root, RSTART + RLENGTH)
        root = substr(root, 1, RSTART + RLENGTH - 1)
      }
    }

    function resolve(target, image,   path, tail, count, part, i, n, kept, out) {
      if (target == "" || target ~ /^([#?]|\/\/|[A-Za-z][A-Za-z0-9+.-]*:)/)
        return target
      path = target
      tail = ""
      if (match(path, /[?#]/)) {
        tail = substr(path, RSTART)
        path = substr(path, 1, RSTART - 1)
      }
      path = (path ~ /^\//) ? substr(path, 2) : folder path
      count = split(path, part, "/")
      n = 0
      for (i = 1; i <= count; i++) {
        if (part[i] == "..") {
          if (!n)
            return target
          n--
        } else if (part[i] != "." && part[i] != "")
          kept[++n] = part[i]
      }
      for (i = 1; i <= n; i++)
        out = out (i > 1 ? "/" : "") kept[i]
      if (n && path ~ /(\/|\/\.\.?)$/)
        out = out "/"
      # The page about an image file does not show as an image.
      if (image && tail == "")
        tail = "?raw=true"
      return root out tail
    }

    function spaces(text, i) {
      while (substr(text, i, 1) ~ /^[ \t\r\n]$/)
        i++
      return i
    }

    # Reads "target "title")" from position i; sets from, size and last.
    function destination(text, i,   n, c, j, depth, quote) {
      n = length(text)
      i = spaces(text, i)
      if (substr(text, i, 1) == "<") {
        from = ++i
        while (i <= n && substr(text, i, 1) !~ /^[>\n]$/)
          i++
        if (substr(text, i, 1) != ">")
          return 0
        size = i - from
        i++
      } else {
        from = i
        depth = 0
        for (; i <= n; i++) {
          c = substr(text, i, 1)
          if (c ~ /^[ \t\r\n]$/)
            break
          if (c == "\\")
            i++
          else if (c == "(")
            depth++
          else if (c == ")" && !depth--)
            break
        }
        size = i - from
      }
      j = spaces(text, i)
      c = substr(text, j, 1)
      if (j > i && (c == "\"" || c == "\047" || c == "(")) {
        quote = (c == "(") ? ")" : c
        for (j++; j <= n && substr(text, j, 1) != quote; j++)
          if (substr(text, j, 1) == "\\")
            j++
        j = spaces(text, j + 1)
      }
      last = j
      return substr(text, j, 1) == ")"
    }

    # The inline links of one paragraph, list item, heading or table row.
    function relink(text,   n, i, j, c, run, k, depth, image, out, done) {
      n = length(text)
      done = 1
      for (i = 1; i <= n; i++) {
        c = substr(text, i, 1)
        if (c == "\\")
          i++
        else if (c == "`") {
          # A code span ends at the next run of as many backticks.
          for (run = 1; substr(text, i + run, 1) == "`"; run++)
            ;
          k = 0
          for (j = i + run; j <= n && k != run; j++)
            if (substr(text, j, 1) == "`") {
              for (k = 1; substr(text, j + k, 1) == "`"; k++)
                ;
              j += k - 1
            }
          i = (k == run) ? j - 1 : i + run - 1
        } else if (c == "<" && substr(text, i, 4) == "<!--") {
          k = index(substr(text, i + 4), "-->")
          if (k)
            i += k + 5
        } else if (c == "[")
          image[++depth] = (i > 1 && substr(text, i - 1, 1) == "!")
        else if (c == "]" && depth) {
          if (substr(text, i + 1, 1) == "(" && destination(text, i + 2)) {
            out = out substr(text, done, from - done) resolve(substr(text, from, size), image[depth])
            done = from + size
            i = last
          }
          depth--
        }
      }
      return out substr(text, done)
    }

    function flush() {
      if (held)
        print (index(text, "](") ? relink(text) : text)
      held = 0
    }

    {
      # Look at the line without its quotation marks.
      body = $0
      quotes = 0
      while (match(body, /^ ? ? ?>[ \t]?/)) {
        body = substr(body, RLENGTH + 1)
        quotes++
      }
      prefix = substr($0, 1, length($0) - length(body))

      # A fence also ends with the quotation it is in.
      if (fenced && quotes >= fence_quotes) {
        if (quotes == fence_quotes && closes(body))
          fenced = 0
        print
        next
      }
      fenced = 0

      if (opens(body)) {
        flush()
        fenced = 1
        fence_quotes = quotes
        print
      } else if (body ~ /^[ \t\r]*$/) {
        flush()
        print
      } else if (!held && match(body, /^ ? ? ?\[[^]]+\]:/) && body !~ /^ *\[\^/ &&
                 destination(substr(body, RLENGTH + 1) ")", 1) &&
                 last > length(body) - RLENGTH && size) {
        # A reference definition; it cannot interrupt a paragraph.
        rest = substr(body, RLENGTH + 1)
        print prefix substr(body, 1, RLENGTH) substr(rest, 1, from - 1) \
          resolve(substr(rest, from, size), 0) substr(rest, from + size)
      } else {
        alone = (body ~ /^[ \t]*(#+[ \t]|\|)/)
        if (alone || quotes > text_quotes || body ~ /^[ \t]*([-*+]|[0-9]+[.)])[ \t]/)
          flush()
        text = held ? text "\n" $0 : $0
        held = 1
        text_quotes = quotes
        if (alone)
          flush()
      }
    }

    END { flush() }
  ' "$1"
}

# Reorders and cuts the section in $1.
shorten() {
  URL=$url awk -v max="$MAX_BYTES" "$blocks_awk"'
    { line[NR] = $0 }

    END {
      blocks(line, NR)
      link = "[Read the full changelog](" ENVIRON["URL"] ")."
      short_note = "These release notes were shortened to fit the size limit of GitHub. " link
      breaking_note = "These release notes were shortened to fit the size limit of GitHub, and the list of breaking changes is incomplete. " link

      # The version heading stays on top as the title.
      n = 0
      order[++n] = 1

      # Then the text above the first subsection, if there is any.
      for (i = 2; i <= NR && !heading(i); i++)
        if (line[i] !~ /^[ \t\r]*$/)
          intro = 1
      if (intro)
        for (j = 2; j < i; j++) {
          order[++n] = j
          moved[j] = 1
        }
      top = n

      # Then every "Breaking changes" subsection, then the rest.
      for (i = 2; i <= NR; i++) {
        if (heading(i))
          inside = (tolower(line[i]) ~ /^###[ \t]+breaking changes[ \t\r]*$/)
        if (inside) {
          order[++n] = i
          moved[i] = 1
        }
      }
      # The last of those lines with content, to tell whether any was cut.
      for (i = top + 1; i <= n; i++)
        if (line[order[i]] !~ /^[ \t\r]*$/ && ((order[i] in hidden) || line[order[i]] !~ /^#+[ \t]/))
          breaking_last = i
      for (i = 2; i <= NR; i++)
        if (!(i in moved))
          order[++n] = i

      # Room for the blank line and the longer of the two final sentences.
      room = max - length(breaking_note) - 2

      # Find the blocks again in the order the lines are printed, which decides
      # what a block that is never closed swallows.
      for (i = 1; i <= n; i++)
        printed[i] = line[order[i]]
      split("", hidden)
      split("", open)
      blocks(printed, n)

      # Keep whole lines while they fit. "safe" is the last line that can end
      # the notes: not blank, not a heading and not inside a block.
      used = 0
      safe = 0
      for (kept = 0; kept < n; kept++) {
        text = printed[kept + 1]
        used += length(text) + 1
        if (used > room)
          break
        if (!((kept + 1) in open) && text !~ /^#+[ \t]/ && text !~ /^[ \t\r]*$/)
          safe = kept + 1
      }

      for (i = 1; i <= safe; i++)
        print printed[i]
      if (safe > 0)
        print ""
      print (safe < breaking_last) ? breaking_note : short_note
    }
  ' "$1"
}

if [ -f "$changelog" ]; then
  # From this version heading up to (not including) the next version heading.
  # A heading inside a code block or comment does not start or end a section.
  V=$version awk "$blocks_awk"'
    { line[NR] = $0 }

    END {
      blocks(line, NR)
      for (i = 1; i <= NR; i++) {
        if (!(i in hidden)) {
          if (index(line[i], "## [" ENVIRON["V"] "]") == 1)
            p = 1
          else if (p && line[i] ~ /^## \[?[0-9]/)
            break
        }
        if (p)
          print line[i]
      }
    }
  ' "$changelog" > "$work/section.md"

  # Before the length is measured, as the links get longer.
  absolute_links "$work/section.md" > "$work/linked.md"
  mv "$work/linked.md" "$work/section.md"

  if [ ! -s "$work/section.md" ]; then
    warn "$changelog has no section for $version; using generic release notes"
    printf 'Release %s\n\nSee [CHANGELOG.md](%s) for details.\n' "$version" "$url" > "$notes"
  elif [ "$(wc -c < "$work/section.md")" -le "$MAX_BYTES" ]; then
    cp "$work/section.md" "$notes"
  else
    warn "the $version section of $changelog is too long for a release; shortening the release notes"
    shorten "$work/section.md" > "$notes"
  fi
else
  printf '%s\n' \
    "Release $version" \
    "" \
    "## Changes" \
    "" \
    "This release includes various improvements and bug fixes." \
    "" \
    "For detailed information, see the commit history." > "$notes"
fi

if [ -n "$output" ]; then
  cp "$notes" "$output"
else
  cat "$notes"
fi
