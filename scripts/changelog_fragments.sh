#!/usr/bin/env bash
# Gather the changelog fragments of docs/changelog.d/ into docs/CHANGELOG.md.
#
# Usage: scripts/changelog_fragments.sh [--root DIR] check|preview|assemble
#
#   check     validate every fragment; print each fault as file:line: message
#   preview   print [Unreleased] as it would be after gathering; write nothing
#   assemble  check, add the entries to [Unreleased], remove the fragments
#
# DIR is the repository to work on (default: the one that holds this script).
# The format of a fragment is described in docs/changelog.d/README.md.
#
# Entries go to the end of their section, ordered by file name in byte order
# and then by their order in the file. A missing section is created at its
# place in the fixed section order. Existing lines are never changed. If
# assemble fails or is interrupted, it puts all files back as they were.
#
# Exit status: 0 success, 1 a fault or a failure, 2 wrong usage.
# Faults and errors go to standard error. Needs bash 3.1 or later.

# An older bash cannot parse "+=" below. It reads one command at a time, so
# it gets here first; use only old syntax down to this check.
if [ -z "${BASH_VERSINFO:-}" ] || [ "${BASH_VERSINFO[0]}" -lt 3 ] ||
    { [ "${BASH_VERSINFO[0]}" -eq 3 ] && [ "${BASH_VERSINFO[1]}" -lt 1 ]; }; then
    echo "error: $0 needs bash 3.1 or later, this is bash ${BASH_VERSION:-unknown}" >&2
    exit 1
fi
set -euo pipefail

# Byte order and byte-wise matching, whatever the caller's locale is.
export LC_ALL=C
unset GLOBIGNORE GLOBSORT CDPATH

usage() { sed -n '2,/^$/p' "${BASH_SOURCE[0]}" | sed -e '$d' -e 's/^# \{0,1\}//'; }
wrong_usage() {
    echo "error: $1" >&2
    echo "usage: $0 [--root DIR] check|preview|assemble" >&2
    exit 2
}

root="$(dirname "${BASH_SOURCE[0]}")/.."
command=""
while [ $# -gt 0 ]; do
    case "$1" in
        --root)
            [ $# -ge 2 ] || wrong_usage "--root needs a directory"
            root="$2"
            shift
            ;;
        --root=*) root="${1#--root=}" ;;
        -h | --help) usage; exit 0 ;;
        check | preview | assemble)
            [ -z "$command" ] || wrong_usage "more than one command"
            command="$1"
            ;;
        *) wrong_usage "unknown argument '$1'" ;;
    esac
    shift
done
[ -n "$command" ] || wrong_usage "no command"
[ -d "$root" ] || wrong_usage "no such directory: '$root'"
root="$(cd -- "$root" && pwd)"
root="${root%/}"

changelog="$root/docs/CHANGELOG.md"
fragment_dir="$root/docs/changelog.d"

# Through a linked directory, assemble would change and remove files that can
# be outside the repository.
for dir in docs docs/changelog.d; do
    if [ -L "$root/$dir" ]; then
        echo "$dir:1: is a symbolic link; make it a real directory" >&2
        exit 1
    fi
done
# A directory that cannot be listed looks like one without fragments.
for dir in docs docs/changelog.d; do
    [ -e "$root/$dir" ] || continue
    if [ ! -d "$root/$dir" ]; then
        echo "$dir:1: is not a directory" >&2
        exit 1
    fi
    if [ ! -x "$root/$dir" ] || { [ "$dir" != docs ] && [ ! -r "$root/$dir" ]; }; then
        echo "$dir:1: cannot be read; it needs read and search permission" >&2
        exit 1
    fi
done

# Files of an assemble that was killed: do not work on a half-done state.
if [ "$command" = assemble ]; then
    for left in "$root"/docs/.changelog-fragments.*/before; do
        [ -d "$left" ] || continue
        echo "error: an earlier assemble was killed and left ${left%/before}" >&2
        echo "see 'After a kill' in docs/changelog.d/README.md" >&2
        exit 1
    done
    # changelog_from_commits.sh removes this directory when it ends. While it
    # is there, only some of the fragments may have been written.
    for left in "$root"/docs/.changelog-commits.*; do
        [ -d "$left" ] || continue
        echo "error: changelog_from_commits.sh is running or was killed; it left $left" >&2
        echo "when it no longer runs, delete that directory and the fragments it wrote (see git status), then run it again" >&2
        exit 1
    done
fi

# --- Find the fragments ------------------------------------------------------
fragments=()
name_faults=0
name_fault() { # NAME MESSAGE
    echo "docs/changelog.d/$1:1: $2" >&2
    name_faults=$((name_faults + 1))
}

shopt -s nullglob dotglob
for path in "$fragment_dir"/*; do
    name="${path##*/}"
    [ "$name" != README.md ] || continue
    if [ -L "$path" ] || [ ! -f "$path" ]; then
        name_fault "$name" "not a regular file"
        continue
    fi
    case "${name%.md}" in
        "$name" | "" | -* | *[!a-z0-9-]* | readme)
            name_fault "$name" "wrong file name: use <slug>.md with lower-case letters, digits and hyphens"
            ;;
    esac
    if [ ! -r "$path" ]; then
        name_fault "$name" "cannot be read"
    elif [ "$name" != "${name%.md}" ]; then
        fragments+=("$path")
    fi
done
shopt -u nullglob dotglob

if [ "${#fragments[@]}" -eq 0 ] && [ "$command" != preview ]; then
    [ "$name_faults" -eq 0 ] || exit 1
    echo "no changelog fragments"
    exit 0
fi
# assemble renames a new file over the changelog, which would replace a link.
if [ -L "$changelog" ]; then
    echo "docs/CHANGELOG.md:1: is a symbolic link; make it a regular file" >&2
    exit 1
fi
if [ ! -f "$changelog" ] || [ ! -r "$changelog" ]; then
    echo "docs/CHANGELOG.md:1: file is missing or cannot be read" >&2
    exit 1
fi

# --- Parse, check and merge --------------------------------------------------
# gather MODE: reads the changelog and all fragments, and reports every fault.
# Without a fault it prints nothing (check), the new [Unreleased] section
# (preview) or the whole new changelog (assemble), which follows a line with
# its length in bytes. Its output must go through cat: some awks report
# success when their last write fails.
# shellcheck disable=SC2016  # the $ belong to awk
gather() {
    local final_newline=1
    # A last line without a newline keeps that form.
    local end
    if ! end="$(tail -c 1 "$changelog")"; then
        echo "error: cannot read the end of docs/CHANGELOG.md" >&2
        return 1
    fi
    [ -z "$end" ] || final_newline=0
    CF_MODE="$1" CF_ROOT="$root" CF_FINAL_NEWLINE="$final_newline" awk '
    function fault(file, at, message) {
        print file ":" at ": " message | "cat 1>&2"
        faults++
    }

    function blank(s) { return s ~ /^[ \t\r]*$/ }

    # Follows fenced code blocks. Returns 1 if the line is inside one, or
    # closes one; the line that opens one still counts as outside.
    function in_code(s,    mark, info) {
        if (fence != "") {
            if (s ~ /^[ \t]*(```+|~~~+)[ \t\r]*$/) {
                gsub(/[ \t\r]/, "", s)
                if (substr(s, 1, 1) == substr(fence, 1, 1) && length(s) >= length(fence))
                    fence = ""
            }
            return 1
        }
        sub(/^[ \t]*/, "", s)
        while (s ~ /^([-*+]|[0-9]+[.)])[ \t]+/)
            sub(/^([-*+]|[0-9]+[.)])[ \t]+/, "", s)
        if (match(s, /^(```+|~~~+)/)) {
            mark = substr(s, 1, RLENGTH)
            info = substr(s, RLENGTH + 1)
            # Backticks after backticks: code within a line, not a block.
            if (substr(mark, 1, 1) == "~" || index(info, "`") == 0) {
                fence = mark
                fence_at = FNR
            }
        }
        return 0
    }

    # The title of the entry that starts with line s: its leading bold text,
    # also after a prefix such as "perf: ", else the whole first line. A final
    # "." or ":" and the amount of white space do not count.
    # Sets titled to 1 if the title is bold text, else to 0.
    function title(s,    bold, i, code) {
        titled = 0
        sub(/^- */, "", s)
        bold = s
        sub(/^[a-z]+(\([^)]*\))?!?: +/, "", bold)
        if (substr(bold, 1, 2) == "**") {
            bold = substr(bold, 3)
            code = 0
            for (i = 1; i < length(bold); i++) {
                if (substr(bold, i, 1) == "`") code = !code
                else if (!code && substr(bold, i, 2) == "**") {
                    s = substr(bold, 1, i - 1)
                    titled = 1
                    sub(/^[a-z]+(\([^)]*\))?!?: +/, "", s)
                    break
                }
            }
        }
        gsub(/[ \t\r]+/, " ", s)
        sub(/^ /, "", s)
        sub(/ $/, "", s)
        sub(/[.:]$/, "", s)
        return s
    }

    # Follows HTML comments through line s, which starts inside one if open
    # is 1. Returns 1 if a comment is open at its end. "<!--" in a code span
    # does not open one.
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

    # The line of the changelog at which the entry text stands as a whole
    # entry in a released section, else 0. A whole entry is not followed by
    # an indented line.
    function released_at(text,    part, n, i, k) {
        n = split(text, part, "\n")
        for (i = 1; i <= lines; i++) {
            if (!(i in released)) continue
            for (k = 1; k <= n; k++)
                if (i + k - 1 > lines || line[i + k - 1] != part[k]) break
            if (k <= n) continue
            for (k = i + n; k <= lines && blank(line[k]); k++) {}
            if (k > lines || line[k] !~ /^[ \t]/) return i
        }
        return 0
    }

    # The text of an entry with its white space collapsed.
    function collapsed(s) {
        sub(/^- */, "", s)
        gsub(/[ \t\r\n]+/, " ", s)
        sub(/^ /, "", s)
        sub(/ $/, "", s)
        return s
    }

    # The text of the changelog entry that starts at line i.
    function listed_text(i,    s, k) {
        s = line[i]
        for (k = i + 1; k <= to; k++) {
            if (line[k] ~ /^[^ \t\r]/ &&
                (blank(line[k - 1]) || line[k] ~ /^(- |#)/))
                break
            s = s "\n" line[k]
        }
        return s
    }

    # Ends an entry or a section of a fragment: a comment must close first.
    function end_comment() {
        if (hidden)
            fault(file, hidden_at, "unclosed HTML comment; close it in the same entry or put \"<!--\" in a code span")
        hidden = 0
    }

    function emit(s) {
        chunk[++chunks] = s
        bytes += length(s)
    }

    function heading_section(s) {
        sub(/^### */, "", s)
        sub(/[ \t\r]+$/, "", s)
        return (s in number) ? number[s] : 0
    }

    # Ends the open section of a fragment.
    function end_section() {
        if (section != "" && !entries)
            fault(file, section_at, "section without entries")
        section = ""
        pending = ""
    }

    function end_file() {
        if (path == "") return
        if (path == ARGV[1]) {
            if (state == 1) to = lines
            if (fence != "" && state == 1)
                fault(file, fence_at, "unclosed code block in [Unreleased]")
            if (comment && state == 1)
                fault(file, comment_at, "unclosed HTML comment in [Unreleased]")
            if (!state)
                fault(file, 1, "no \"## [Unreleased]\" heading")
        } else {
            if (fence != "") fault(file, fence_at, "unclosed code block")
            end_comment()
            if (has_text) end_section()
        }
        fence = ""
    }

    # Adds a line to an entry. Blank lines wait until more text follows, so
    # those at the end of an entry are dropped.
    function add(s) {
        if (blank(s)) { pending = pending "\n" s; return }
        # The text of the entry alone, to compare it with released ones.
        if (gathered in text) text[gathered] = text[gathered] pending "\n" s
        else text[gathered] = s
        # Not with "?:": some awks create body[section] before they test it.
        if (section in body) body[section] = body[section] pending "\n" s
        else body[section] = s
        pending = ""
    }

    BEGIN {
        count = split("Breaking changes|Added|Changed|Fixed|Performance|Documentation|Security", name, "|")
        for (i = 1; i <= count; i++) number[name[i]] = i
    }

    FILENAME != path {
        end_file()
        path = FILENAME
        file = substr(path, length(ENVIRON["CF_ROOT"]) + 2)
        has_text = outside = cr = 0
        section = ""
    }

    # docs/CHANGELOG.md. state: 0 before, 1 in, 2 after [Unreleased].
    path == ARGV[1] {
        line[++lines] = $0
        # assemble would add LF lines to it.
        if (!cr && $0 ~ /\r$/) { fault(file, lines, "line ends with CR LF; use LF"); cr = 1 }
        if (state == 2) {
            if (!in_code($0) && /^##?([ \t]|$)/) heading = $0
            released[lines] = heading
            next
        }
        if (comment) {
            # Such a line is no heading, and text added there would be hidden.
            if (state == 1 && /^##?#?([ \t]|$)/)
                fault(file, lines, "heading inside an HTML comment in [Unreleased]; move it out of the comment or remove it")
            comment = comment_after($0, 1)
            if (!comment) comment_at = 0
        } else if (!in_code($0)) {
            if (state == 0 && /^## \[Unreleased\][ \t\r]*$/) {
                state = 1
                from = lines
                current = 0
            } else if (state == 1 && /^##?([ \t]|$)/) {
                state = 2
                to = lines - 1
                fence = ""
                heading = released[lines] = $0
                next
            } else if (state == 1 && /^###([ \t]|$)/) {
                # Of two sections with one name, the first one is used.
                current = heading_section($0)
                if (current in head) current = 0
                if (current) { head[current] = lines; ahead[current] = last }
            } else if (state == 1 && /^- /) {
                t = title($0)
                if (!(t in listed)) listed[t] = file ":" lines
                if (!titled) untitled[lines] = 1
            }
            # The line that opens a code block opens no comment.
            if (fence == "") comment = comment_after($0, 0)
        }
        if (comment && !comment_at) comment_at = lines
        if (state == 1 && !blank($0)) {
            last = lines
            if (current) tail[current] = lines
        }
        next
    }

    # A fragment.
    FNR == 1 && index($0, "\357\273\277") == 1 {
        fault(file, FNR, "starts with a UTF-8 byte order mark; save the file without it")
        $0 = substr($0, 4)
    }
    /\r$/ && !cr { fault(file, FNR, "line ends with CR LF; use LF"); cr = 1 }
    !blank($0) { has_text = 1; seen[path] = 1 }
    # hidden: inside an HTML comment, where no line starts a code block.
    hidden {
        if ($0 ~ /^(- |-[ \t\r]*$|#([ \t]|$)|##)/) end_comment()
        else {
            hidden = comment_after($0, 1)
            if (section != "" && entries) add($0)
            next
        }
    }
    in_code($0) { if (section != "" && entries) add($0); next }
    # Such a line is a heading in the rendered changelog.
    /^[ \t]+##([ \t\r]|$)/ {
        fault(file, FNR, "indented \"## \" heading; remove it or put it in a code block")
    }
    # The line that opens a code block opens no comment.
    fence == "" && comment_after($0, 0) { hidden = 1; hidden_at = FNR }
    /^#([ \t]|$)/ || /^##/ {
        end_section()
        section = /^### / ? heading_section($0) : 0
        section_at = FNR
        entries = outside = 0
        if (!section) {
            fault(file, FNR, "unknown section \"" $0 "\"; use \"### \" and one of: Breaking changes, Added, Changed, Fixed, Performance, Documentation, Security")
            entries = 1  # one fault is enough for this heading
        }
        next
    }
    /^- / || /^-[ \t\r]*$/ {
        pending = ""
        if (section == "") { fault(file, FNR, "entry outside a section"); outside = 1; next }
        entries++
        gathered++
        add($0)
        if (blank(substr($0, 2))) { fault(file, FNR, "empty entry"); next }
        entry_at[gathered] = FNR
        entry_file[gathered] = file
        t = title($0)
        if (!titled) plain[gathered] = 1
        if (t in listed || t in used) twice[gathered] = 1
        if (t in listed)
            fault(file, FNR, "title already present in [Unreleased] (" listed[t] "): " t "; to correct that entry, see \047Correct an entry\047 in docs/changelog.d/README.md")
        else if (t in used)
            fault(file, FNR, "title already used by another fragment entry (" used[t] "): " t)
        else
            used[t] = file ":" FNR
        next
    }
    section != "" && entries { add($0); next }
    !blank($0) && !outside {
        fault(file, FNR, section == "" ? "text outside a section" : "text before the first entry; an entry starts with \"- \"")
        outside = 1
    }

    END {
        end_file()
        if (!lines) fault("docs/CHANGELOG.md", 1, "empty file")
        for (i = 2; i < ARGC; i++)
            if (!(ARGV[i] in seen))
                fault(substr(ARGV[i], length(ENVIRON["CF_ROOT"]) + 2), 1, "empty file")
        for (i = 1; i <= gathered; i++) {
            if (!(i in entry_at) || !(at = released_at(text[i]))) continue
            heading = released[at]
            sub(/^##?[ \t]*/, "", heading)
            sub(/[ \t\r]+$/, "", heading)
            fault(entry_file[i], entry_at[i], "entry already released in " heading " (docs/CHANGELOG.md:" at "); remove it from the fragment")
        }
        # An untitled entry has only its first line as title, so compare the
        # whole text too: the same words can be wrapped in another way.
        for (i = 1; i <= lines; i++) {
            if (!(i in untitled)) continue
            t = collapsed(listed_text(i))
            if (!(t in listed_whole)) listed_whole[t] = "docs/CHANGELOG.md:" i
        }
        for (i = 1; i <= gathered; i++) {
            if (!(i in plain)) continue
            t = collapsed(text[i])
            if (!(i in twice)) {
                if (t in listed_whole)
                    fault(entry_file[i], entry_at[i], "text already present in [Unreleased] (" listed_whole[t] "); to correct that entry, see \047Correct an entry\047 in docs/changelog.d/README.md")
                else if (t in used_whole)
                    fault(entry_file[i], entry_at[i], "text already used by another fragment entry (" used_whole[t] ")")
            }
            if (!(t in used_whole)) used_whole[t] = entry_file[i] ":" entry_at[i]
        }
        close("cat 1>&2")
        if (faults) exit 1
        if (ENVIRON["CF_MODE"] == "check") {
            print "valid changelog fragments: " (ARGC - 2) ", entries: " (gathered + 0)
            exit 0
        }

        # Choose the line after which each section gets its text. A new section
        # follows the nearest earlier section, else stands before the nearest
        # later one, else ends [Unreleased].
        for (i = 1; i <= count; i++) {
            if (i in head) {
                place = tail[i]
                if (i in body) more[place] = body[i]
            } else if (i in body) {
                if (!place) {
                    place = last
                    for (j = count; j > i; j--) if (j in head) place = ahead[j]
                }
                created[place] = created[place] "\n### " name[i] "\n" body[i] "\n"
            }
        }

        if (ENVIRON["CF_MODE"] != "preview") { from = 1; to = lines }
        for (i = from; i <= to; i++) {
            if (i == lines && ENVIRON["CF_FINAL_NEWLINE"] == 0 && !(i in more) && !(i in created))
                emit(line[i])
            else
                emit(line[i] "\n")
            if (i in more) emit(more[i] "\n")
            if (i in created) {
                emit(created[i])
                if (i < lines && !blank(line[i + 1])) emit("\n")
            }
        }
        ORS = ""
        if (ENVIRON["CF_MODE"] == "assemble") print bytes "\n"
        for (i = 1; i <= chunks; i++) print chunk[i]
        exit 0
    }
    ' "$changelog" ${fragments[@]+"${fragments[@]}"}
}

if [ "$name_faults" -gt 0 ]; then
    gather check >/dev/null || true
    exit 1
fi
if [ "$command" != assemble ]; then
    gather "$command" | cat || exit 1
    exit 0
fi

# --- Assemble ----------------------------------------------------------------
# All work files are in one directory beside the changelog, so that a rename
# replaces the changelog in one step. Its directory "before" exists only while
# files may be changed, and holds complete copies of them.
work=""

put_back() { # COPY FILE: make FILE equal to COPY again, if it is not
    cmp -s "$1" "$2" || cp -p "$1" "$2"
}

# The new changelog must have the length that gather announced, and must give
# the old one when lines are taken out.
complete() { # BYTES
    local size
    size="$(wc -c < "$work/new")" && [ "$size" -eq "$1" ] && awk '
        FILENAME == ARGV[1] { old[++n] = $0; next }
        i < n && $0 "" == old[i + 1] "" { i++ }
        END { exit !(i == n) }
    ' "$changelog" "$work/new" && return 0
    echo "error: the new changelog is not complete (is the disk full?)" >&2
    return 1
}

# shellcheck disable=SC2317,SC2329  # called by the EXIT trap
finish() {
    local status=$? path ok=1
    trap '' HUP INT TERM
    trap - EXIT
    set +e
    if [ -n "$work" ] && [ -d "$work/done" ]; then
        status=0 # a signal after the last step
        echo "fragments gathered into docs/CHANGELOG.md: ${#fragments[@]}"
    else
        if [ -n "$work" ] && [ -d "$work/before" ]; then
            put_back "$work/before/CHANGELOG.md" "$changelog" || ok=0
            for path in "${fragments[@]}"; do
                put_back "$work/before/changelog.d/${path##*/}" "$path" || ok=0
            done
            if [ "$ok" -eq 0 ]; then
                echo "error: could not put all files back; the copies are in $work/before" >&2
                exit 1
            fi
            mv "$work/before" "$work/copies" 2>/dev/null
        fi
        echo "error: nothing was gathered; the changelog and the fragments are as before" >&2
        [ "$status" -ne 0 ] || status=1 # an old bash can lose it
    fi
    [ -z "$work" ] || rm -rf "$work" || echo "warning: could not remove $work" >&2
    exit "$status"
}
trap finish EXIT
trap 'exit 129' HUP
trap 'exit 130' INT
trap 'exit 143' TERM

work="$(mktemp -d "$root/docs/.changelog-fragments.XXXXXX")"
cp -p "$changelog" "$work/new" # for its permissions
gather assemble | {
    IFS= read -r bytes && cat > "$work/new" && complete "$bytes"
} || exit 1

mkdir "$work/copies" "$work/copies/changelog.d"
cp -p "$changelog" "$work/copies/CHANGELOG.md"
cp -p "${fragments[@]}" "$work/copies/changelog.d/"
mv "$work/copies" "$work/before"

mv -f "$work/new" "$changelog"
rm -f "${fragments[@]}"
mv "$work/before" "$work/done"
