#!/usr/bin/env bash
# Writes the body of a GitHub release from one version's section of the
# changelog, short enough for GitHub to accept it.
#
# Usage: scripts/release_notes.sh VERSION CHANGELOG CHANGELOG_URL [OUTPUT]
#
# The notes go to OUTPUT, or to stdout. CHANGELOG_URL is the link to the full
# changelog at the tag.
#
# A section that fits is copied unchanged. A longer one is reordered so that
# the text above its first subsection (the highlights) stays on top and its
# "Breaking changes" subsection comes next, cut at a line boundary and ended
# with a link to the full changelog.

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

# Reorders and cuts the section in $1.
shorten() {
  URL=$url awk -v max="$MAX_BYTES" '
    { line[NR] = $0 }

    END {
      link = "[Read the full changelog](" ENVIRON["URL"] ")."
      short_note = "These release notes were shortened to fit the size limit of GitHub. " link
      breaking_note = "These release notes were shortened to fit the size limit of GitHub, and the list of breaking changes is incomplete. " link

      # The version heading stays on top as the title.
      n = 0
      order[++n] = 1

      # Then the text above the first subsection, if there is any.
      for (i = 2; i <= NR && line[i] !~ /^###/; i++)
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
        if (line[i] ~ /^##/ && line[i] !~ /^####/)
          inside = (tolower(line[i]) ~ /^###[ \t]+breaking changes[ \t\r]*$/)
        if (inside) {
          order[++n] = i
          moved[i] = 1
        }
      }
      # The last of those lines with content, to tell whether any was cut.
      for (i = top + 1; i <= n; i++)
        if (line[order[i]] !~ /^#+[ \t]/ && line[order[i]] !~ /^[ \t\r]*$/)
          breaking_last = i
      for (i = 2; i <= NR; i++)
        if (!(i in moved))
          order[++n] = i

      # Room for the blank line and the longer of the two final sentences.
      room = max - length(breaking_note) - 2

      # Keep whole lines while they fit. "safe" is the last line that can end
      # the notes: not blank, not a heading and not inside a code block.
      used = 0
      safe = 0
      fence = 0
      for (kept = 0; kept < n; kept++) {
        text = line[order[kept + 1]]
        used += length(text) + 1
        if (used > room)
          break
        if (text ~ /^[ \t]*```/)
          fence = !fence
        if (!fence && text !~ /^#+[ \t]/ && text !~ /^[ \t\r]*$/)
          safe = kept + 1
      }

      for (i = 1; i <= safe; i++)
        print line[order[i]]
      if (safe > 0)
        print ""
      print (safe < breaking_last) ? breaking_note : short_note
    }
  ' "$1"
}

if [ -f "$changelog" ]; then
  # From this version heading up to (not including) the next version heading.
  V=$version awk 'index($0, "## [" ENVIRON["V"] "]") == 1 { p = 1; print; next } p && /^## \[?[0-9]/ { exit } p' \
    "$changelog" > "$work/section.md"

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
