#!/usr/bin/env bash
# Turn the changelog entries of commit messages into changelog fragments.
#
# Usage: scripts/changelog_from_commits.sh [--root DIR] list|missing|write <range>
#
# Needs bash 3.1 or later.
#
#   list     print the entries by section, each with its commit
#   missing  print the feat, fix and perf commits, and the commits marked as
#            breaking ("!" or "BREAKING CHANGE"), that have no entry; also the
#            breaking commits none of whose entries is a breaking one
#   write    write one fragment per commit to docs/changelog.d/
#
# DIR is the repository to work on (default: the one that holds this script).
# <range> is one range as git log takes it, for example v0.4.0..HEAD.
#
# An entry is a Markdown bullet below a line "Changelog:" or, for a breaking
# change, "Changelog (breaking):" in the body of a commit message. A message can
# have several such blocks. A block ends at a trailer such as Co-Authored-By:,
# at a "---" line, at other text after a blank line that is not indented, or at
# the end of the message. A line such as "link: https://..." or "fix: #12" that
# is followed at once by more text belongs to the entry. The commit type gives
# the section: feat Added, fix Fixed, perf Performance, docs Documentation, any
# other Changed. A section name at the end of the bold title wins:
# "- **Title (Fixed):** text". Breaking entries always go to Breaking changes. A commit that is marked as breaking but has no
# breaking entry, only a plain "Changelog:" block, is named in a warning. Its
# entries stay in their normal sections until a person moves them.
#
# No bullet below a block is left out without a word. A bullet after a trailer
# or a "---" line is a fault. A bullet after other text, or after a
# "BREAKING CHANGE:" footer, is named in a note. The subject of a squashed
# commit, "* type: ...", is not a bullet of the block. A "changelog:" line in
# other capitals or with spaces in front is not read; it is named in a warning.
#
# write commits nothing and never changes docs/CHANGELOG.md or an existing
# fragment, and it refuses a docs or docs/changelog.d that is a symbolic link.
# If it fails, docs/changelog.d is as before, or the fragments that it could not
# remove are named.
# Afterwards review the fragments, correct them, and run
# scripts/changelog_fragments.sh check and assemble.
# docs/changelog.d/README.md describes these steps.
#
# list and write warn if a commit of the range reverts another one whose entry
# is gathered. The entry stays and the exit status does not change: the change
# may have been applied again, so a person decides. A revert is a line "This
# reverts commit ID" of git, with the full id, or a whole line "Reverts
# FROM..TO", which may end in a note in parentheses and a full stop. FROM and TO
# are ids of 7 digits or more, and the reverted commits are those of
# "git log FROM..TO". A range that cannot be resolved or holds no commit is
# named in a warning. Lines in a code block are not read.
#
# A title or text that occurs twice is reported, and write still writes every
# entry. Entries are compared bullet by bullet. There are two kinds of report:
#
#   in the range     both commits are named, and whether the text is the same
#                    or other. Normally keep the text of the later commit.
#   in [Unreleased]  of docs/CHANGELOG.md: the entry is a double, or it corrects
#                    the entry there. Delete a double from its fragment. Put a
#                    correction in place of the old entry, and delete it from
#                    its fragment.
#
# docs/changelog.d/README.md says more.
#
# A faulty block, for example one without a bullet, is printed with its commit,
# and write writes nothing. Run write on each part of the range between the
# faulty commits, for one such commit <from>..<commit>^ and then <commit>..<to>,
# and write the fragment of each faulty commit by hand. A later run continues
# the numbers of the earlier ones.
#
# Exit status: 0 success (also with missing entries or repeated titles), 1 a
# fault or a failure, 2 wrong usage. Faults and notes go to standard error.

# An older bash cannot parse the whole script, and would end with status 0.
if [ -z "${BASH_VERSINFO:-}" ] || [ "${BASH_VERSINFO[0]}" -lt 3 ] ||
    { [ "${BASH_VERSINFO[0]}" -eq 3 ] && [ "${BASH_VERSINFO[1]}" -lt 1 ]; }; then
    echo "error: this script needs bash 3.1 or later, not ${BASH_VERSION:-another shell}" >&2
    exit 1
fi
set -euo pipefail

# Byte order and byte-wise matching, whatever the caller's locale is.
export LC_ALL=C
unset GLOBIGNORE GLOBSORT CDPATH
# --root names the repository, not the environment of a git hook.
unset GIT_DIR GIT_WORK_TREE GIT_INDEX_FILE

usage() { sed -n '2,/^$/p' "${BASH_SOURCE[0]}" | sed -e '$d' -e 's/^# \{0,1\}//'; }
wrong_usage() {
    echo "error: $1" >&2
    echo "usage: $0 [--root DIR] list|missing|write <range>" >&2
    exit 2
}

root="$(dirname "${BASH_SOURCE[0]}")/.."
command=""
range=""
while [ $# -gt 0 ]; do
    case "$1" in
        --root)
            [ $# -ge 2 ] || wrong_usage "--root needs a directory"
            root="$2"
            shift
            ;;
        --root=*) root="${1#--root=}" ;;
        -h | --help) usage; exit 0 ;;
        -*) wrong_usage "unknown option '$1'" ;; # never passed on to git
        *)
            if [ -z "$command" ]; then
                case "$1" in
                    list | missing | write) command="$1" ;;
                    *) wrong_usage "unknown command '$1'" ;;
                esac
            else
                [ -z "$range" ] || wrong_usage "more than one range"
                [ -n "$1" ] || wrong_usage "empty range"
                range="$1"
            fi
            ;;
    esac
    shift
done
[ -n "$command" ] || wrong_usage "no command"
[ -n "$range" ] || wrong_usage "no range; for example v0.4.0..HEAD"
[ -d "$root" ] || wrong_usage "no such directory: '$root'"
root="$(cd -- "$root" && pwd)"
root="${root%/}"

changelog="$root/docs/CHANGELOG.md"
fragment_dir="$root/docs/changelog.d"

if [ ! -f "$changelog" ] || [ ! -r "$changelog" ]; then
    echo "docs/CHANGELOG.md:1: file is missing or cannot be read" >&2
    exit 1
fi
if ! git -C "$root" rev-list --max-count=1 "$range" -- > /dev/null; then
    echo "error: git cannot read the range '$range' (are the tags fetched?)" >&2
    exit 1
fi
if [ "$(git -C "$root" rev-parse --is-shallow-repository)" = true ]; then
    echo "warning: this is a shallow clone; commits of the range can be absent" >&2
fi

# --- Read the commit messages ------------------------------------------------
# Every line of a message gets a space in front, so that no text in a message
# can look like the line with the commit id. Parents come before children.
messages() {
    git -C "$root" log --reverse --date-order --no-show-signature --no-color \
        --encoding=UTF-8 --format='%H%n%w(0,1,1)%B' "$range" --
}

# gather MODE [OUT FIRST]: reads the changelog and the messages, and reports
# every fault. For write, it writes the fragments to the directory OUT, with
# numbers from FIRST on, and prints their text in the same order.
# shellcheck disable=SC2016  # the $ belong to awk
gather() {
    messages | CC_MODE="$1" CC_OUT="${2:-}" CC_FIRST="${3:-1}" CC_RANGE="$range" CC_ROOT="$root" awk '
    function tell(message) { print message | "cat 1>&2" }
    function fault(message) { tell("commit " id ": " message); faults++ }

    function blank(s) { return s ~ /^[ \t]*$/ }

    # Text for a message: without control characters, and not too long.
    function shown(s) {
        gsub(/[\001-\037\177]/, " ", s)
        return length(s) > 200 ? substr(s, 1, 200) "..." : s
    }

    # The mark that opens a fenced code block in line s, or "".
    # The same rule as in changelog_fragments.sh.
    function fence_mark(s,    mark) {
        sub(/^[ \t]*/, "", s)
        while (s ~ /^([-*+]|[0-9]+[.)])[ \t]+/)
            sub(/^([-*+]|[0-9]+[.)])[ \t]+/, "", s)
        if (!match(s, /^(```+|~~~+)/)) return ""
        mark = substr(s, 1, RLENGTH)
        if (substr(mark, 1, 1) == "`" && index(substr(s, RLENGTH + 1), "`")) return ""
        return mark
    }

    function closes(s, mark) {
        if (s !~ /^[ \t]*(```+|~~~+)[ \t]*$/) return 0
        gsub(/[ \t]/, "", s)
        return substr(s, 1, 1) == substr(mark, 1, 1) && length(s) >= length(mark)
    }

    # Follows HTML comments through line s, which starts inside one if open
    # is 1. Returns 1 if a comment is open at its end.
    # The same rule as in changelog_fragments.sh.
    function comment_after(s, open,    found) {
        while (1) {
            if (open) {
                if (!(found = index(s, "-->"))) return 1
                s = substr(s, found + 3)
                open = 0
            }
            if (!match(s, /``[^`]*``|`[^`]*`|<!--/)) return 0
            open = substr(s, RSTART, 1) == "<"
            # Two characters of "<!--" stay, so that "<!-->" closes itself.
            s = substr(s, RSTART + (open ? 2 : RLENGTH))
        }
    }

    # Looks for bold text at the start of entry line s, also after a prefix such
    # as "perf: ". If it ends in s, returns 1 and sets bold_from and bold_to to
    # its first character and to the closing mark. If it does not, returns -1.
    function bold(s,    i, code) {
        match(s, /^- *([a-z]+(\([^)]*\))?!?: +)?/)
        if (substr(s, RLENGTH + 1, 2) != "**") return 0
        bold_from = RLENGTH + 3
        code = 0
        for (i = bold_from; i < length(s); i++) {
            if (substr(s, i, 1) == "`") code = !code
            else if (!code && substr(s, i, 2) == "**") { bold_to = i; return 1 }
        }
        return -1
    }

    # The title of an entry, by the rules of changelog_fragments.sh. A prefix
    # such as "perf: " does not count, before the bold text or at its start.
    function title(s) {
        if (bold(s) == 1) {
            s = substr(s, bold_from, bold_to - bold_from)
            sub(/^[a-z]+(\([^)]*\))?!?: +/, "", s)
        } else sub(/^- */, "", s)
        gsub(/[ \t]+/, " ", s)
        sub(/^ /, "", s)
        sub(/ $/, "", s)
        sub(/[.:]$/, "", s)
        return s
    }

    # The width of the white space at the start of s.
    function indent(s,    i, c, width) {
        width = 0
        for (i = 1; (c = substr(s, i, 1)) == " " || c == "\t"; i++)
            width = (c == " ") ? width + 1 : width + 4 - width % 4
        return width
    }

    # s without the first width columns of white space.
    function strip(s, width,    c) {
        while (width > 0 && ((c = substr(s, 1, 1)) == " " || c == "\t")) {
            width -= (c == " ") ? 1 : 4
            s = substr(s, 2)
        }
        return s
    }

    function trailer(s) {
        s = tolower(s)
        return s ~ /^[a-z][a-z-]*-by:/ || s ~ /^\(cherry picked from commit / ||
            s ~ /^breaking[ -]change:/ || s ~ /^(change-id|claude-session|cc):/ ||
            s ~ /^(fix(es)?|closes?|refs?|see|link|bug): *(#|gh-|https?:|[0-9a-f][0-9a-f][0-9a-f][0-9a-f][0-9a-f][0-9a-f][0-9a-f])/
    }

    # A line that a squash puts between two messages.
    function squash_mark(s) {
        return s ~ /^\* [A-Za-z]+(\([^)]*\))?!?: / || s ~ /^---+[ \t]*$/ || s ~ /^commit [0-9a-f]+$/
    }

    # A line that starts a bullet.
    function bullet(s) { return s ~ /^[ \t]*[-*]([ \t]|$)/ }

    # A line that looks like a trailer but can also be a wrapped line of text.
    function weak(s) {
        if (!squashed && s ~ /^commit [0-9a-f]+$/) return 1
        return trailer(s) && tolower(s) ~ /^(fix(es)?|closes?|refs?|see|link|bug):/
    }

    # Whether the text goes on right after line i, so that a weak line i is
    # part of it.
    function goes_on(i,    j) {
        for (j = i + 1; j <= n && weak(line[j]); j++);
        return j <= n && !blank(line[j]) && !trailer(line[j]) && line[j] !~ /^(---+[ \t]*|commit [0-9a-f]+)$/
    }

    # Names every bullet from line i on, where a block has ended, up to the next
    # block or squashed message. After a trailer or "---" it is a fault. It is
    # a note after other text (soft), in the footer of a breaking change, and
    # after a line that can be the subject of a squashed commit.
    function left_out(i, soft, star,    j, s) {
        for (j = i; j <= n; j++) {
            # Neither test alone: "code[j]" would create the element, and the main
            # loop has created empty ones.
            if ((j in code) && code[j]) continue
            s = line[j]
            if (s ~ /^Changelog *(\([^)]*\))?:/ || (squashed && s ~ /^commit [0-9a-f]+$/)) return
            if (s ~ /^BREAKING[ -]CHANGE:/) soft = 1
            if (!bullet(s)) continue
            if (s ~ /^\* / && (blank(line[j - 1]) || trailer(line[j - 1])) && (j == n || blank(line[j + 1]))) {
                # A squash by GitHub starts with the subject of a commit.
                if (github && !star && squash_mark(s)) return
                soft = 1
            }
            if (soft) tell("commit " id ": note: bullet after the entries is left out: " shown(s))
            else fault("bullet after the end of the Changelog block would be left out: " shown(s))
        }
    }

    # Adds a line to the open entry. Blank lines at its end are dropped.
    function add(s) {
        if (blank(s)) { empty++; return }
        for (; empty > 0; empty--) entry[++size] = ""
        entry[++size] = s
    }

    # Completes the open entry: title on one line, section, repeated title.
    function end_entry(    i, k, s, t, name, end, section, text, flat, other, how) {
        if (!size) return
        s = entry[1]
        k = 1
        if (bold(s) < 0) {
            t = s
            for (i = 2; i <= size && bold(t) < 0; i++) {
                if (blank(entry[i]) || entry[i] ~ /^[ \t]*[-*+][ \t]/ || fence_mark(entry[i]) != "") break
                sub(/[ \t]+$/, "", t)
                name = entry[i]
                sub(/^[ \t]+/, "", name)
                t = t " " name
            }
            if (bold(t) == 1) { s = t; k = i - 1 }
        }

        section = type in by_type ? by_type[type] : number["Changed"]
        if (bold(s) == 1) {
            t = substr(s, bold_from, bold_to - bold_from)
            if (match(t, /[ \t]*\([A-Z][a-z ]+\)[.:]?$/) && RSTART > 1) {
                name = substr(t, RSTART)
                end = (name ~ /[.:]$/) ? substr(name, length(name)) : ""
                sub(/^[ \t]*\(/, "", name)
                sub(/\)[.:]?$/, "", name)
                if (name in number) {
                    section = number[name]
                    s = substr(s, 1, bold_from - 1) substr(t, 1, RSTART - 1) end substr(s, bold_to)
                }
            }
        }
        if (breaking) section = number["Breaking changes"]
        if (section == number["Breaking changes"]) has_breaking = 1

        text = s "\n"
        for (i = k + 1; i <= size; i++) text = text entry[i] "\n"
        found[section] = found[section] text
        entries++
        total++
        size = empty = 0

        t = title(s)
        if (ENVIRON["CC_MODE"] == "missing") return
        if (t in listed) {
            tell("commit " id ": title already present in [Unreleased] (docs/CHANGELOG.md:" listed[t] "): " shown(t))
            present++
        }
        # The same text is found also when the lines of an entry without a
        # bold title are broken in other places, which changes its title.
        flat = text
        gsub(/[ \t\n]+/, " ", flat)
        how = ""
        if (text in same_text) { other = same_text[text]; how = "same text" }
        else if (flat in same_words) { other = same_words[flat]; how = "same text, other line breaks or spaces" }
        else if (t in used) { other = used[t]; how = "other text" }
        if (how != "") {
            tell("commit " id ": title already used by commit " other " (" how "): " shown(t))
            repeated++
        }
        used[t] = same_text[text] = same_words[flat] = id
    }

    # gathered: the commits with an entry, by their full ids.
    function reverted(target) {
        if (target in gathered)
            tell("commit " id ": warning: reverts commit " gathered[target] ", whose entry is still gathered")
    }

    # Reverts every commit of range, which is FROM..TO in hexadecimal ids only,
    # so it is safe to pass to the shell. The shell expands CC_ROOT itself.
    function reverted_range(range,    command, text, i, n, targets, resolved) {
        command = "git -C \"$CC_ROOT\" rev-list --reverse --topo-order " range " -- 2> /dev/null && echo end"
        while ((command | getline text) > 0) {
            if (text == "end") resolved = 1
            else targets[++n] = text
        }
        close(command)
        if (!resolved)
            tell("commit " id ": warning: reverts the range " shown(range) ", which cannot be resolved")
        else if (!n)
            tell("commit " id ": warning: reverts the range " shown(range) ", which holds no commit")
        else
            for (i = 1; i <= n; i++) reverted(targets[i])
    }

    # The same rules as in changelog_entries.sh.
    function revert_line(s,    dots) {
        sub(/[ \t]+$/, "", s)
        if (s ~ /^This reverts commit [0-9a-f]+/) {
            sub(/^This reverts commit /, "", s)
            sub(/[^0-9a-f].*/, "", s)
            reverted(s)
        }
        # The whole line, so that a sentence with the word is not one.
        if (s ~ /^Reverts [0-9a-f]+\.\.[0-9a-f]+( \([^()]*\))?\.?$/) {
            sub(/^Reverts /, "", s)
            sub(/ .*/, "", s)
            sub(/\.$/, "", s)
            # Shorter runs of hex digits can be words, as in "added..faded".
            dots = index(s, "..")
            if (dots > 7 && length(s) - dots - 1 >= 7) reverted_range(s)
        }
    }

    function end_message(    i, j, k, s, mark, wide, tail, known, in_block, bullets, gap, first, base, shift, file, text, prose) {
        if (id == "") return
        while (n > 0 && blank(line[n])) n--
        subject = line[1]
        s = tolower(subject)
        type = match(s, /^[a-z]+(\([^)]*\))?!?:/) ? substr(s, 1, RLENGTH) : ""
        marked = type ~ /!:$/
        sub(/[^a-z].*/, "", type)
        split("", found)
        entries = size = empty = has_breaking = 0

        # "git merge --squash" indents the messages by four spaces.
        squashed = 0
        for (i = 1; i <= n; i++) {
            if (squashed) sub(/^    /, "", line[i])
            else if (line[i] == "Squashed commit of the following:") squashed = 1
            # Also a footer, or the subject of a commit that was squashed in.
            if (line[i] ~ /^BREAKING[ -]CHANGE:/ || line[i] ~ /^\* [a-z]+(\([^)]*\))?!: /) marked = 1
        }

        github = n >= 3 && line[3] ~ /^\* [A-Za-z]+(\([^)]*\))?!?: /

        # Code blocks: 1 for the line that opens one, 2 for the lines after it.
        # A mark that is never closed does not hide the rest of the message.
        split("", code)
        for (i = 2; i <= n; i++) {
            if ((mark = fence_mark(line[i])) == "") continue
            for (j = i + 1; j <= n && !closes(line[j], mark); j++);
            if (j > n) continue
            code[i] = 1
            while (i < j) code[++i] = 2
        }

        if (ENVIRON["CC_MODE"] != "missing")
            for (i = 1; i <= n; i++)
                if (!(i in code)) revert_line(line[i])

        # The trailers at the end also include unknown names beside known ones.
        known = 0
        for (tail = n + 1; tail > 2 && (trailer(line[tail - 1]) || line[tail - 1] ~ /^[A-Za-z0-9][A-Za-z0-9-]*:[ \t]/) && line[tail - 1] !~ /^Changelog/; tail--)
            if (trailer(line[tail - 1])) known = 1
        if (!known) tail = n + 1

        in_block = 0
        for (i = 2; i <= n; i++) {
            s = line[i]
            if (!(i in code) && s ~ /^Changelog *(\([^)]*\))?:/) {
                end_entry()
                in_block = 0
                if (s !~ /^Changelog( \(breaking\))?:/)
                    fault("unknown kind of block; use \"Changelog:\" or \"Changelog (breaking):\": " shown(s))
                else if (s !~ /:[ \t]*$/ || i == n)
                    fault("no bullet below the line: " shown(s))
                else {
                    in_block = 1
                    breaking = s ~ /breaking/
                    bullets = gap = base = 0
                }
                continue
            }
            # Also inside an entry, unless the line is indented as its text.
            if (!(i in code) && s !~ /^Changelog/ && tolower(s) ~ /^[ \t]*changelog *(\([^)]*\))?:/ &&
                    !(in_block && bullets && indent(s) >= base + 2))
                tell("commit " id ": warning: not read as a block; a block starts with \"Changelog:\" or \"Changelog (breaking):\" at the start of the line: " shown(s))
            if (!in_block) continue
            if (code[i] == 2) { add(blank(s) ? "" : shift strip(s, base)); gap = 0; continue }
            if (blank(s)) { gap = 1; add(""); continue }

            wide = indent(s)
            if (s ~ /^[ \t]*[-*]([ \t]|$)/ && (!bullets || wide < base + 2)) {
                mark = substr(strip(s, wide), 1, 1)
                # After a blank line, "* " can be the next message of a squash.
                if (!(bullets && gap && mark == "*" && (first == "-" || squash_mark(s)))) {
                    end_entry()
                    if (!bullets++) first = mark
                    base = wide
                    gap = empty = 0
                    shift = ""
                    sub(/^[ \t]*[-*][ \t]?/, "- ", s)
                    if (blank(substr(s, 2))) { fault("empty bullet in a Changelog block"); in_block = 0 }
                    else add(s)
                    continue
                }
            } else if (!bullets) {
                fault("a Changelog block does not start with a bullet (\"- \"): " shown(s))
                in_block = 0
                continue
            } else if (wide >= base + 2) {
                shift = ""
                add(strip(s, base))
                gap = 0
                continue
            } else if (code[i] == 1 || (!gap && i < tail && ((!trailer(s) && !squash_mark(s)) || (weak(s) && goes_on(i))))) {
                # Text of the entry that is not indented: indent it.
                shift = "  "
                add(shift strip(s, wide))
                gap = 0
                continue
            }
            end_entry()
            in_block = 0
            prose = !trailer(s) && !squash_mark(s) && i < tail
            if (prose && !bullet(s))
                tell("commit " id ": note: text after the entries is left out: " shown(s))
            left_out(i, prose, first == "*")
        }
        end_entry()

        if (ENVIRON["CC_MODE"] == "missing") {
            if (!entries && (marked || type == "feat" || type == "fix" || type == "perf")) {
                print id " " shown(subject) (marked ? " [breaking]" : "")
                absent++
            } else if (marked && entries && !has_breaking) {
                print id " " shown(subject) " [breaking, but no breaking entry]"
                unfiled++
            }
        } else if (entries) {
            gathered[full] = id
            if (marked && !has_breaking) {
                tell("commit " id ": warning: marked as breaking, but it has no \"Changelog (breaking):\" block; no entry of it is under Breaking changes: " shown(subject))
                unfiled++
            }
            text = ""
            for (k = 1; k <= count; k++) {
                if (!(k in found)) continue
                text = text (text == "" ? "" : "\n") "### " section_name[k] "\n" found[k]
                list[k] = list[k] "commit " id " " shown(subject) "\n" found[k]
            }
            if (ENVIRON["CC_MODE"] == "write") {
                file = sprintf("%s/%04d-%s.md", ENVIRON["CC_OUT"], ENVIRON["CC_FIRST"] + files++, id)
                printf "%s", text > file
                close(file)
                printf "%s", text
            }
        }
    }

    BEGIN {
        count = split("Breaking changes|Added|Changed|Fixed|Performance|Documentation|Security", section_name, "|")
        for (i = 1; i <= count; i++) number[section_name[i]] = i
        by_type["feat"] = number["Added"]
        by_type["fix"] = number["Fixed"]
        by_type["perf"] = number["Performance"]
        by_type["docs"] = number["Documentation"]
    }

    { sub(/\r$/, "") }

    # docs/CHANGELOG.md: the titles in [Unreleased].
    !part {
        # What an HTML comment hides is no entry and no heading.
        if (comment) { comment = comment_after($0, 1); next }
        if (fence != "") { if (closes($0, fence)) fence = ""; next }
        if (/^##?([ \t]|$)/) unreleased = /^## \[Unreleased\][ \t]*$/ && !past++
        else if (unreleased && /^- / && !((t = title($0)) in listed)) listed[t] = FNR
        fence = fence_mark($0)
        # The line that opens a code block opens no comment.
        if (fence == "") comment = comment_after($0, 0)
        next
    }

    # The commit messages.
    /^[0-9a-f]/ { end_message(); full = $0; id = substr($0, 1, 12); n = 0; commits++; next }
    { line[++n] = substr($0, 2) }

    END {
        end_message()
        mode = ENVIRON["CC_MODE"]
        if (mode == "list") {
            for (k = 1; k <= count; k++) {
                if (!(k in list)) continue
                printf "%s### %s\n%s", (printed++ ? "\n" : ""), section_name[k], list[k]
            }
        }
        if (!commits) tell("no commits in " ENVIRON["CC_RANGE"])
        else if (mode == "missing") {
            tell("commits without an entry: " (absent + 0) " of " commits)
            if (unfiled) tell("breaking commits without a breaking entry: " unfiled)
        } else {
            tell("commits: " commits ", entries: " (total + 0))
            if (unfiled) tell("breaking commits without a breaking entry: " unfiled)
            if (repeated) tell("repeated in the range: " repeated "; normally keep the later text (see --help)")
            if (present) tell("already in [Unreleased]: " present "; each is a double or a correction (see --help)")
        }
        if (faults) tell("faults: " faults " (see --help)")
        close("cat 1>&2")
        exit (faults ? 1 : 0)
    }
    ' "$changelog" part=1 -
}

if [ "$command" != write ]; then
    gather "$command" || exit 1
    exit 0
fi

# --- Write -------------------------------------------------------------------
# The fragments are first written to a directory beside changelog.d, and then
# linked into it. A link never replaces a file, and after a failure the links
# tell which files are ours.

# Through a link, the fragments could land outside the repository.
for path in "$root/docs" "$fragment_dir"; do
    if [ -L "$path" ]; then
        echo "error: ${path#"$root/"} is a symbolic link; write needs a directory" >&2
        exit 1
    fi
done
if [ ! -d "$fragment_dir" ]; then
    echo "error: no directory docs/changelog.d" >&2
    exit 1
fi

work=""
complete=0

# shellcheck disable=SC2317,SC2329  # called by the EXIT trap
finish() {
    local status=$? path target left=""
    trap '' HUP INT TERM
    trap - EXIT
    set +e
    if [ "$complete" -eq 1 ]; then
        status=0 # a signal after the last step
    else
        if [ -n "$work" ]; then
            for path in "$work"/*.md; do
                target="$fragment_dir/${path##*/}"
                if [ "$path" -ef "$target" ]; then
                    rm -f "$target"
                    if [ "$path" -ef "$target" ]; then
                        left="$left docs/changelog.d/${path##*/}"
                    fi
                fi
            done
        fi
        if [ -n "$left" ]; then
            echo "error: write failed and could not remove its fragments; remove them by hand:$left" >&2
        else
            echo "error: no fragment was written; docs/changelog.d is as before" >&2
        fi
    fi
    [ -z "$work" ] || rm -rf "$work" || echo "warning: could not remove $work" >&2
    exit "$status"
}
trap finish EXIT
trap 'exit 129' HUP
trap 'exit 130' INT
trap 'exit 143' TERM

# Continue after the highest number that is in use.
first=1
for path in "$fragment_dir"/[0-9][0-9][0-9][0-9]-*.md; do
    [ -e "$path" ] || continue
    name="${path##*/}"
    first=$((10#${name%%-*} + 1))
done

work="$(mktemp -d "$root/docs/.changelog-commits.XXXXXX")"
wanted="$(gather write "$work" "$first" && echo end)" || exit 1
# A full disk can cut a fragment short without awk reporting it, so compare the
# files with what awk printed into a pipe.
stored="$(
    for path in "$work"/*.md; do
        [ ! -e "$path" ] || cat "$path" || exit 1
    done
    echo end
)"
if [ "$stored" != "$wanted" ]; then
    echo "error: a fragment was not written completely (is the disk full?)" >&2
    exit 1
fi

written=()
refused=0
for path in "$work"/*.md; do
    [ -e "$path" ] || continue
    name="${path##*/}"
    written+=("$name")
    if [ "${#name}" -ne 20 ]; then
        echo "error: no numbers left after 9999 in docs/changelog.d" >&2
        exit 1
    fi
    for old in "$fragment_dir"/*"-${name#*-}"; do
        [ -e "$old" ] || [ -L "$old" ] || continue
        id="${name#*-}"
        echo "commit ${id%.md}: already has the fragment docs/changelog.d/${old##*/}; it is not overwritten" >&2
        refused=1
    done
done
[ "$refused" -eq 0 ] || exit 1

for name in ${written[@]+"${written[@]}"}; do
    ln "$work/$name" "$fragment_dir/$name"
done
complete=1
echo "fragments written to docs/changelog.d: ${#written[@]}"
[ "${#written[@]}" -eq 0 ] || echo "review them, then run scripts/changelog_fragments.sh check"
