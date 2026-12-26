#!/usr/bin/env bash
# Prints the changelog entries of the commit messages in a range, as the
# subsections of one version's section of docs/CHANGELOG.md.
#
# Usage: scripts/changelog_entries.sh [FROM [TO]]
#
# The entries are those of the commits in FROM..TO. TO is HEAD by default, and
# FROM is the last release tag (v*) that TO contains.
#
# An entry is the Markdown bullets that follow a line "Changelog:" or
# "Changelog (breaking):" at the end of a commit message. Breaking entries come
# first, under "### Breaking changes", then the others, under "### Changes",
# each oldest first. Trailers are dropped, merge commits are skipped and a
# bullet that is repeated word for word is printed once.

set -euo pipefail

if [ "$#" -gt 2 ]; then
  echo "usage: $0 [FROM [TO]]" >&2
  exit 2
fi
to=${2:-HEAD}
from=${1:-}
if [ -z "$from" ]; then
  from=$(git describe --tags --abbrev=0 --match 'v[0-9]*' "$to") || {
    echo "$0: no release tag found; fetch the tags or give FROM" >&2
    exit 1
  }
fi

# Each message starts with a line made of byte 1 and the commit's short hash.
git log --no-merges --no-show-signature --date-order --reverse \
  --format='%x01%h%n%B' "$from..$to" -- |
  awk '
    # Stores the bullet being read, unless it was seen before.
    function end_bullet() {
      sub(/\n+$/, "", bullet)
      if (bullet != "" && !seen[kind, bullet]++)
        list[kind] = list[kind] bullet "\n"
      bullet = ""
    }

    function end_entry() {
      end_bullet()
      if (kind != "" && !found)
        printf "warning: commit %s has a Changelog line without bullets\n", hash | "cat >&2"
      kind = ""
    }

    function end_message(    i) {
      # Drop the blank lines and trailers at the end.
      while (n > 0 && (line[n] ~ /^[ \t]*$/ ||
             line[n] ~ /^\(cherry picked from commit [0-9a-f]+\)$/ ||
             (line[n] ~ /^[A-Za-z][A-Za-z0-9-]*: / && line[n] !~ /^Changelog:/)))
        n--

      for (i = 1; i <= n; i++) {
        if (line[i] ~ /^Changelog( \(breaking\))?:/) {
          end_entry()
          kind = (line[i] ~ /^Changelog \(breaking\)/) ? "breaking" : "other"
          found = blank = 0
          if (line[i] !~ /:[ \t]*$/)
            end_entry()
        } else if (kind == "") {
          continue
        } else if (line[i] ~ /^[ \t]*$/) {
          blank = 1
          if (bullet != "")
            bullet = bullet "\n"
        } else if (line[i] ~ /^- / || (line[i] ~ /^\* / && !(found && blank))) {
          # After a blank line, "* " starts the next commit of a squash merge.
          end_bullet()
          bullet = line[i]
          found = 1
          blank = 0
        } else if (found && (line[i] ~ /^[ \t]/ || !blank)) {
          bullet = bullet "\n" line[i]
          blank = 0
        } else {
          end_entry()
        }
      }
      end_entry()
      n = 0
    }

    /^\001/ { end_message(); hash = substr($0, 2); next }
    { sub(/\r$/, ""); line[++n] = $0 }

    END {
      end_message()
      if (list["breaking"] != "")
        printf "### Breaking changes\n%s", list["breaking"]
      if (list["breaking"] != "" && list["other"] != "")
        print ""
      if (list["other"] != "")
        printf "### Changes\n%s", list["other"]
    }
  '
